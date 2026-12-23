//! Unified `ChronicleEngine` runtime orchestrating all 5 layers of the World-Graph,
//! plus time-slot NPC schedules, multi-hop rumor cascades, and branching dialogue graphs.

use std::collections::{BTreeMap, BTreeSet};

use crate::dialogue::{ActiveDialogue, DialogueNode, DialogueOption, DialogueTree};
use crate::lore::LoreGraph;
use crate::manifest::{VarValue, WorldManifest};
use crate::silent_triggers::{
    match_silent_triggers, ActionEvent, DiscoveryMode, FiredSilentTrigger, SilentLoreTrigger,
};
use crate::social::{MemorySource, SocialGraph};
use crate::storylet::{Condition, Effect, PlotTwist, QuestState, Storylet};
use crate::world_state::{FactionSocialDelta, WorldMutation, WorldStateGraph};

/// Complete data bundle loaded from a World Cartridge (`world.json`).
#[derive(Debug, Clone)]
pub struct WorldCartridge {
    pub manifest: WorldManifest,
    pub lore: LoreGraph,
    pub world_state: WorldStateGraph,
    pub social: SocialGraph,
    pub silent_triggers: Vec<SilentLoreTrigger>,
    pub storylets: Vec<Storylet>,
    pub plot_twists: Vec<PlotTwist>,
    pub dialogues: BTreeMap<String, DialogueTree>,
}

/// Structured output returned after any action, dialogue step, choice, or day tick.
/// Ready for direct rendering in a 3D Godot 4.7 UI or inspection in CLI/tests.
#[derive(Debug, Clone, Default)]
pub struct StepReport {
    pub logs: Vec<String>,
    pub fired_silent_triggers: Vec<FiredSilentTrigger>,
    pub revealed_twists: Vec<String>,
    pub newly_available_storylets: Vec<String>,
}

/// Live runtime instance of a world.
#[derive(Debug, Clone)]
pub struct ChronicleEngine {
    pub manifest: WorldManifest,
    pub lore: LoreGraph,
    pub world_state: WorldStateGraph,
    pub social: SocialGraph,
    pub silent_triggers: Vec<SilentLoreTrigger>,
    pub storylets: Vec<Storylet>,
    pub plot_twists: Vec<PlotTwist>,
    pub dialogues: BTreeMap<String, DialogueTree>,

    // Live player & progression state
    pub day: u32,
    pub time_slot_index: usize,
    pub current_location: String,
    pub inventory: BTreeSet<String>,
    pub quests: BTreeMap<String, QuestState>,
    pub completed_storylets: BTreeSet<String>,
    pub fired_silent_triggers: BTreeSet<String>,
    pub triggered_twists: BTreeSet<String>,
    pub action_history: Vec<ActionEvent>,
    pub journal: Vec<String>,
    pub active_dialogue: Option<ActiveDialogue>,
}

impl ChronicleEngine {
    pub fn from_cartridge(cartridge: WorldCartridge) -> Self {
        let starting_location = cartridge.manifest.starting_location.clone();
        let inventory: BTreeSet<String> = cartridge.manifest.starting_items.iter().cloned().collect();

        // Initialize all world_state vars from manifest defaults if missing
        let mut world_state = cartridge.world_state;
        for (id, def) in &cartridge.manifest.world_vars {
            world_state.vars.entry(id.clone()).or_insert_with(|| def.initial.clone());
        }

        // Ensure every NPC has every manifest social axis initialized
        let mut social = cartridge.social;
        for npc in social.npcs.values_mut() {
            for (axis_id, axis_def) in &cartridge.manifest.social_axes {
                let val = npc.stats.get(axis_id).copied().unwrap_or(axis_def.default);
                npc.stats.insert(axis_id.clone(), axis_def.clamp(val));
            }
        }

        Self {
            manifest: cartridge.manifest,
            lore: cartridge.lore,
            world_state,
            social,
            silent_triggers: cartridge.silent_triggers,
            storylets: cartridge.storylets,
            plot_twists: cartridge.plot_twists,
            dialogues: cartridge.dialogues,
            day: 1,
            time_slot_index: 0,
            current_location: starting_location,
            inventory,
            quests: BTreeMap::new(),
            completed_storylets: BTreeSet::new(),
            fired_silent_triggers: BTreeSet::new(),
            triggered_twists: BTreeSet::new(),
            action_history: Vec::new(),
            journal: Vec::new(),
            active_dialogue: None,
        }
    }

    pub fn current_time_slot(&self) -> &str {
        self.manifest
            .time_slots
            .get(self.time_slot_index)
            .map(String::as_str)
            .unwrap_or("day")
    }

    pub fn set_time_slot(&mut self, slot: &str) -> bool {
        if let Some(idx) = self.manifest.time_slots.iter().position(|s| s == slot) {
            self.time_slot_index = idx;
            true
        } else {
            false
        }
    }

    /// Advances to the next time slot (e.g., dawn -> high_sun), updating scheduled NPC
    /// locations and rolling over into `advance_day()` when the last slot ends.
    pub fn advance_time_slot(&mut self) -> StepReport {
        if self.manifest.time_slots.is_empty() {
            return self.advance_day();
        }
        if self.time_slot_index + 1 >= self.manifest.time_slots.len() {
            return self.advance_day();
        }
        self.time_slot_index += 1;
        let mut report = StepReport::default();
        report.logs.push(format!(
            "[Clock] Day {} — Time shifted to '{}'",
            self.day,
            self.current_time_slot()
        ));
        report
    }

    /// Returns NPCs currently scheduled to be at `location_id` during the active `time_slot`.
    pub fn npcs_at_current_location(&self) -> Vec<&crate::social::Npc> {
        self.social
            .npcs_at(&self.current_location, self.current_time_slot())
    }

    pub fn move_to(&mut self, location_id: &str) -> Result<StepReport, String> {
        if !self.manifest.has_location(location_id) {
            return Err(format!("Unknown location '{}'", location_id));
        }
        self.current_location = location_id.to_string();
        self.active_dialogue = None;
        let loc_name = self.manifest.locations[location_id].name.clone();
        let mut report = StepReport::default();
        report.logs.push(format!(
            "[Travel] Moved to {} ({}) at {}",
            loc_name,
            location_id,
            self.current_time_slot()
        ));

        // Emit an implicit ENTER_LOCATION action so location-based silent triggers/taboos work!
        let enter_report = self.perform_action(
            "ENTER_LOCATION",
            Some(location_id.to_string()),
            self.inventory.iter().next().cloned(),
        );
        report.logs.extend(enter_report.logs);
        report.fired_silent_triggers.extend(enter_report.fired_silent_triggers);
        report.revealed_twists.extend(enter_report.revealed_twists);
        report.newly_available_storylets.extend(enter_report.newly_available_storylets);
        Ok(report)
    }

    /// Discovers a lore node (e.g., reading a tablet, inspecting a carving, playing a cassette).
    pub fn discover_lore(&mut self, lore_id: &str) -> Result<StepReport, String> {
        if !self.lore.contains_node(lore_id) {
            return Err(format!("Unknown lore node '{}'", lore_id));
        }
        let mut report = StepReport::default();
        if self.lore.discover(lore_id) {
            let node = &self.lore.nodes[lore_id];
            report.logs.push(format!(
                "[Lore Discovered] {} ({:?}): \"{}\"",
                node.title, node.kind, node.excerpt
            ));
            self.journal.push(format!("Day {}: Discovered lore '{}'", self.day, node.title));
        } else {
            report.logs.push(format!("[Lore] Already knew '{}'", lore_id));
        }
        self.evaluate_reactive_layers(&mut report);
        Ok(report)
    }

    /// Starts a branching dialogue tree if its precondition holds and the speaker is present.
    pub fn start_dialogue(&mut self, tree_id: &str) -> Result<&DialogueNode, String> {
        let tree = self
            .dialogues
            .get(tree_id)
            .ok_or_else(|| format!("Unknown dialogue tree '{}'", tree_id))?;

        if let Some(ref cond) = tree.condition {
            if !self.eval_condition(cond) {
                return Err(format!("Dialogue '{}' preconditions are not met", tree_id));
            }
        }
        if let Some(npc) = self.social.npcs.get(&tree.npc_id) {
            let npc_loc = npc.location_at(self.current_time_slot());
            if npc_loc != self.current_location {
                return Err(format!(
                    "{} is currently at '{}' during '{}' (not '{}')",
                    npc.name,
                    npc_loc,
                    self.current_time_slot(),
                    self.current_location
                ));
            }
        }

        let entry = tree.entry_node.clone();
        if !tree.nodes.contains_key(&entry) {
            return Err(format!("Dialogue '{}' missing entry node '{}'", tree_id, entry));
        }
        self.active_dialogue = Some(ActiveDialogue {
            tree_id: tree_id.to_string(),
            current_node_id: entry,
        });
        self.current_dialogue_node()
            .ok_or_else(|| "Failed to resolve active dialogue node".to_string())
    }

    /// Returns the currently active `DialogueNode`, if in conversation.
    pub fn current_dialogue_node(&self) -> Option<&DialogueNode> {
        let active = self.active_dialogue.as_ref()?;
        self.dialogues
            .get(&active.tree_id)?
            .nodes
            .get(&active.current_node_id)
    }

    /// Returns the currently selectable options in the active dialogue node.
    pub fn available_dialogue_options(&self) -> Vec<&DialogueOption> {
        let Some(node) = self.current_dialogue_node() else {
            return Vec::new();
        };
        node.options
            .iter()
            .filter(|opt| opt.condition.as_ref().is_none_or(|c| self.eval_condition(c)))
            .collect()
    }

    /// Selects a response in the active dialogue graph, firing its effects, ripples, and advancing nodes.
    pub fn choose_dialogue_option(&mut self, option_id: &str) -> Result<StepReport, String> {
        let active = self
            .active_dialogue
            .clone()
            .ok_or_else(|| "No active dialogue".to_string())?;
        let option = {
            let tree = self
                .dialogues
                .get(&active.tree_id)
                .ok_or_else(|| format!("Unknown dialogue '{}'", active.tree_id))?;
            let node = tree
                .nodes
                .get(&active.current_node_id)
                .ok_or_else(|| format!("Unknown node '{}'", active.current_node_id))?;
            node.options
                .iter()
                .find(|o| o.id == option_id)
                .cloned()
                .ok_or_else(|| format!("Unknown dialogue option '{}'", option_id))?
        };

        if let Some(ref cond) = option.condition {
            if !self.eval_condition(cond) {
                return Err(format!("Dialogue option '{}' preconditions are not met", option_id));
            }
        }

        let before_storylets: BTreeSet<String> = self
            .available_storylets()
            .into_iter()
            .map(|s| s.id.clone())
            .collect();

        let mut report = StepReport::default();
        report.logs.push(format!("[Dialogue] You: \"{}\"", option.label));

        for eff in &option.effects {
            self.apply_effect(eff, &mut report);
        }

        match option.next_node {
            Some(next_id) => {
                self.active_dialogue = Some(ActiveDialogue {
                    tree_id: active.tree_id,
                    current_node_id: next_id,
                });
                if let Some(next_node) = self.current_dialogue_node() {
                    report.logs.push(format!(
                        "[Dialogue] {}: \"{}\"",
                        next_node.speaker_npc, next_node.text
                    ));
                }
            }
            None => {
                self.active_dialogue = None;
                report.logs.push("[Dialogue] Conversation ended.".to_string());
            }
        }

        self.evaluate_reactive_layers(&mut report);
        for s in self.available_storylets() {
            if !before_storylets.contains(&s.id) {
                report.newly_available_storylets.push(s.id.clone());
            }
        }
        Ok(report)
    }

    /// Emits a raw physical/systemic player action onto the Layer 4 Semantic Action Bus.
    /// No dialogue required: scheduled witnessing NPCs react, silent lore triggers match, world ripples & twists fire!
    pub fn perform_action(
        &mut self,
        verb: &str,
        target: Option<String>,
        item: Option<String>,
    ) -> StepReport {
        let mut report = StepReport::default();
        let before_storylets: BTreeSet<String> = self
            .available_storylets()
            .into_iter()
            .map(|s| s.id.clone())
            .collect();

        let event = ActionEvent {
            verb: verb.to_string(),
            target: target.clone(),
            item: item.clone(),
            location: self.current_location.clone(),
            time_slot: self.current_time_slot().to_string(),
            day: self.day,
        };

        report.logs.push(format!(
            "[Action] {} target={:?} item={:?} @ {} ({}, Day {})",
            event.verb, event.target, event.item, event.location, event.time_slot, event.day
        ));
        self.action_history.push(event.clone());

        // 1. Check non-dialogue NPC action reactions using each NPC's scheduled location at `event.time_slot`!
        let mut reactions_to_apply: Vec<(String, String, i32, String, MemorySource)> = Vec::new();
        for npc in self.social.npcs.values() {
            let present = npc.location_at(&event.time_slot) == event.location;
            for rx in &npc.action_reactions {
                if rx.verb != event.verb {
                    continue;
                }
                if rx.must_be_present && !present {
                    continue;
                }
                if let Some(ref req_item) = rx.item_filter {
                    let carried_or_used = event.item.as_deref() == Some(req_item.as_str())
                        || self.inventory.contains(req_item);
                    if !carried_or_used {
                        continue;
                    }
                }
                if let Some(ref req_loc) = rx.location_filter {
                    if event.location != *req_loc {
                        continue;
                    }
                }
                let src = if present {
                    MemorySource::WitnessedAction
                } else {
                    MemorySource::WorldEvent
                };
                reactions_to_apply.push((
                    npc.id.clone(),
                    rx.axis.clone(),
                    rx.delta,
                    rx.memory_note.clone(),
                    src,
                ));
            }
        }

        for (npc_id, axis, delta, note, src) in reactions_to_apply {
            let logs = self.social.apply_stat_delta(
                &npc_id,
                &axis,
                delta,
                &note,
                src,
                self.day,
                true,
                self.manifest.max_rumor_hops,
                self.manifest.rumor_hop_decay,
                &self.manifest.social_axes,
            );
            report.logs.extend(logs);
        }

        // 2. Match Silent Lore Triggers (dialogue-free quests & taboos!)
        let fired = match_silent_triggers(
            &self.silent_triggers,
            &self.fired_silent_triggers,
            &self.action_history,
            &self.lore,
            |cond| self.eval_condition(cond),
        );

        for trig in fired {
            self.fired_silent_triggers.insert(trig.trigger_id.clone());
            let mode_tag = match trig.mode {
                DiscoveryMode::Intentional => "SILENT LORE QUEST AWAKENED (Intentional)",
                DiscoveryMode::Accidental => "MYSTERIOUS SILENT AWAKENING (Accidental Discovery!)",
            };
            report.logs.push(format!("[{}] {} — {}", mode_tag, trig.title, trig.narration));
            self.journal.push(format!(
                "Day {}: [{}] {}",
                self.day,
                match trig.mode {
                    DiscoveryMode::Intentional => "Lore Awakened",
                    DiscoveryMode::Accidental => "Unexplained Phenomenon",
                },
                trig.title
            ));
            for eff in &trig.effects {
                self.apply_effect(eff, &mut report);
            }
            report.fired_silent_triggers.push(trig);
        }

        // 3. Evaluate ripples, twists, and newly unlocked storylets
        self.evaluate_reactive_layers(&mut report);
        let after_storylets = self.available_storylets();
        for s in after_storylets {
            if !before_storylets.contains(&s.id) {
                report.newly_available_storylets.push(s.id.clone());
            }
        }
        report
    }

    /// Executes a player choice inside an available Storylet (NPC side quest, main quest, or world event).
    pub fn choose_storylet(
        &mut self,
        storylet_id: &str,
        choice_id: &str,
    ) -> Result<StepReport, String> {
        let storylet = self
            .storylets
            .iter()
            .find(|s| s.id == storylet_id)
            .cloned()
            .ok_or_else(|| format!("Unknown storylet '{}'", storylet_id))?;

        if !storylet.repeatable && self.completed_storylets.contains(&storylet.id) {
            return Err(format!("Storylet '{}' is already completed", storylet_id));
        }
        if !self.eval_condition(&storylet.condition) {
            return Err(format!(
                "Storylet '{}' preconditions are not met",
                storylet_id
            ));
        }

        let choice = storylet
            .choices
            .iter()
            .find(|c| c.id == choice_id)
            .cloned()
            .ok_or_else(|| format!("Unknown choice '{}' in '{}'", choice_id, storylet_id))?;

        if let Some(ref cond) = choice.condition {
            if !self.eval_condition(cond) {
                return Err(format!("Choice '{}' preconditions are not met", choice_id));
            }
        }

        let before_storylets: BTreeSet<String> = self
            .available_storylets()
            .into_iter()
            .map(|s| s.id.clone())
            .collect();

        let mut report = StepReport::default();
        report.logs.push(format!(
            "[Storylet: {}] Chose '{}' -> {}",
            storylet.title, choice.label, choice.outcome_text
        ));
        self.journal.push(format!(
            "Day {}: {} — {}",
            self.day, storylet.title, choice.label
        ));

        if !storylet.repeatable {
            self.completed_storylets.insert(storylet.id.clone());
        }

        for eff in &choice.effects {
            self.apply_effect(eff, &mut report);
        }

        self.evaluate_reactive_layers(&mut report);
        for s in self.available_storylets() {
            if !before_storylets.contains(&s.id) {
                report.newly_available_storylets.push(s.id.clone());
            }
        }
        Ok(report)
    }

    /// Advances the world clock by 1 full day, delivering delayed NPC rumors (multi-hop!) and world ripples.
    pub fn advance_day(&mut self) -> StepReport {
        let before_storylets: BTreeSet<String> = self
            .available_storylets()
            .into_iter()
            .map(|s| s.id.clone())
            .collect();

        self.day += 1;
        self.time_slot_index = 0;
        self.active_dialogue = None;

        let mut report = StepReport::default();
        report.logs.push(format!(
            "=== Day {} ({}) ===",
            self.day,
            self.current_time_slot()
        ));

        // Deliver delayed World-State ripples
        let (ripple_logs, faction_deltas) = self.world_state.deliver_due_ripples(self.day);
        report.logs.extend(ripple_logs);
        self.apply_faction_deltas(&faction_deltas, &mut report);

        // Deliver delayed multi-hop NPC-to-NPC rumors
        let rumor_logs = self.social.deliver_due_rumors(
            self.day,
            self.manifest.max_rumor_hops,
            self.manifest.rumor_hop_decay,
            &self.manifest.social_axes,
        );
        report.logs.extend(rumor_logs);

        // Re-evaluate cascades & dormant plot twists
        self.evaluate_reactive_layers(&mut report);

        for s in self.available_storylets() {
            if !before_storylets.contains(&s.id) {
                report.newly_available_storylets.push(s.id.clone());
            }
        }
        report
    }

    /// Returns all currently unlocked, uncompleted (or repeatable) Storylets sorted by priority descending.
    pub fn available_storylets(&self) -> Vec<&Storylet> {
        let mut list: Vec<&Storylet> = self
            .storylets
            .iter()
            .filter(|s| {
                (s.repeatable || !self.completed_storylets.contains(&s.id))
                    && self.eval_condition(&s.condition)
            })
            .collect();
        list.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
        list
    }

    /// Evaluates a compound Condition AST across all 5 layers.
    pub fn eval_condition(&self, cond: &Condition) -> bool {
        match cond {
            Condition::All(list) => list.iter().all(|c| self.eval_condition(c)),
            Condition::Any(list) => list.iter().any(|c| self.eval_condition(c)),
            Condition::Not(inner) => !self.eval_condition(inner),
            Condition::NpcStatAtLeast { npc, axis, value } => self
                .social
                .get_stat(npc, axis)
                .is_some_and(|cur| cur >= *value),
            Condition::NpcStatAtMost { npc, axis, value } => self
                .social
                .get_stat(npc, axis)
                .is_some_and(|cur| cur <= *value),
            Condition::WorldVarGte { var, value } => self
                .world_state
                .get_int(var)
                .is_some_and(|cur| cur >= *value),
            Condition::WorldVarLte { var, value } => self
                .world_state
                .get_int(var)
                .is_some_and(|cur| cur <= *value),
            Condition::WorldVarEq { var, value } => self.world_state.get(var) == Some(value),
            Condition::LoreDiscovered(lore_id) => self.lore.is_discovered(lore_id),
            Condition::QuestIs { quest, state } => {
                let current = self.quests.get(quest).copied().unwrap_or(QuestState::Locked);
                current == *state
            }
            Condition::SecretRevealed { from_npc, to_npc } => {
                self.social.is_secret_revealed(from_npc, to_npc)
            }
            Condition::HasItem(item) => self.inventory.contains(item),
            Condition::AtLocation(loc) => self.current_location == *loc,
            Condition::DayAtLeast(d) => self.day >= *d,
        }
    }

    fn apply_effect(&mut self, effect: &Effect, report: &mut StepReport) {
        match effect {
            Effect::SetWorldVar { var, value } => {
                if let Some(note) = self.world_state.apply_mutation(&WorldMutation::Set {
                    var: var.clone(),
                    value: value.clone(),
                }) {
                    report.logs.push(format!("  -> {}", note));
                }
            }
            Effect::AddWorldVarInt { var, delta } => {
                if let Some(note) = self.world_state.apply_mutation(&WorldMutation::AddInt {
                    var: var.clone(),
                    delta: *delta,
                }) {
                    report.logs.push(format!("  -> {}", note));
                }
            }
            Effect::ChangeNpcStat {
                npc,
                axis,
                delta,
                reason,
                propagate_ripples,
            } => {
                let logs = self.social.apply_stat_delta(
                    npc,
                    axis,
                    *delta,
                    reason,
                    MemorySource::DirectInteraction,
                    self.day,
                    *propagate_ripples,
                    self.manifest.max_rumor_hops,
                    self.manifest.rumor_hop_decay,
                    &self.manifest.social_axes,
                );
                report.logs.extend(logs);
            }
            Effect::DiscoverLore(lore_id) => {
                if self.lore.discover(lore_id) {
                    if let Some(node) = self.lore.nodes.get(lore_id) {
                        report.logs.push(format!(
                            "  -> [Lore Unlocked] {}: \"{}\"",
                            node.title, node.excerpt
                        ));
                    }
                }
            }
            Effect::SetQuestState { quest, state } => {
                self.quests.insert(quest.clone(), *state);
                report
                    .logs
                    .push(format!("  -> [Quest] {} -> {}", quest, state.as_str()));
            }
            Effect::RevealSecret { from_npc, to_npc } => {
                if self.social.reveal_secret_relation(from_npc, to_npc) {
                    report.logs.push(format!(
                        "  -> [Secret Edge Revealed] {} <--> {}",
                        from_npc, to_npc
                    ));
                }
            }
            Effect::GiveItem(item) => {
                if self.inventory.insert(item.clone()) {
                    report.logs.push(format!("  -> [Item Acquired] {}", item));
                }
            }
            Effect::RemoveItem(item) => {
                if self.inventory.remove(item) {
                    report.logs.push(format!("  -> [Item Used] {}", item));
                }
            }
            Effect::AddJournalEntry(entry) => {
                self.journal.push(format!("Day {}: {}", self.day, entry));
                report.logs.push(format!("  -> [Journal] {}", entry));
            }
        }
    }

    fn apply_faction_deltas(&mut self, deltas: &[FactionSocialDelta], report: &mut StepReport) {
        for fd in deltas {
            let members = self.social.npcs_in_faction(&fd.faction_id);
            for npc_id in members {
                let logs = self.social.apply_stat_delta(
                    &npc_id,
                    &fd.axis,
                    fd.delta,
                    &fd.reason,
                    MemorySource::WorldEvent,
                    self.day,
                    false,
                    self.manifest.max_rumor_hops,
                    self.manifest.rumor_hop_decay,
                    &self.manifest.social_axes,
                );
                report.logs.extend(logs);
            }
        }
    }

    /// Evaluates immediate world ripples and checks dormant plot twists.
    fn evaluate_reactive_layers(&mut self, report: &mut StepReport) {
        // 1. Evaluate world ripples
        let (ripple_logs, faction_deltas) = self.world_state.evaluate_ripples(self.day);
        report.logs.extend(ripple_logs);
        self.apply_faction_deltas(&faction_deltas, report);

        // 2. Check dormant Plot Twists
        let triggered_twists: Vec<PlotTwist> = self
            .plot_twists
            .iter()
            .filter(|tw| {
                !self.triggered_twists.contains(&tw.id) && self.eval_condition(&tw.condition)
            })
            .cloned()
            .collect();

        for twist in triggered_twists {
            self.triggered_twists.insert(twist.id.clone());
            self.social
                .reveal_secret_relation(&twist.secret_from_npc, &twist.secret_to_npc);
            report.logs.push(format!(
                "[*** PLOT TWIST ***] {} — {}",
                twist.title, twist.reveal_narration
            ));
            self.journal
                .push(format!("Day {}: PLOT TWIST — {}", self.day, twist.title));
            report.revealed_twists.push(twist.id.clone());
            for eff in &twist.effects {
                self.apply_effect(eff, report);
            }
        }
    }

    /// Helper to get a human-readable snapshot of a world variable.
    pub fn format_var(val: &VarValue) -> String {
        match val {
            VarValue::Int(n) => n.to_string(),
            VarValue::Bool(b) => b.to_string(),
            VarValue::Text(s) => s.clone(),
        }
    }
}
