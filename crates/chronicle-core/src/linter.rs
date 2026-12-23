//! Build-time Lore Consistency, Schema Integrity & Foreshadowing Linter.
//!
//! Guarantees that across every World Cartridge, lore never contradicts itself,
//! every NPC stat/world variable matches the World Manifest, every Plot Twist
//! maps to a real hidden edge, and every Silent Lore Quest is properly
//! foreshadowed by discoverable lore.

use crate::engine::WorldCartridge;
use crate::storylet::{Condition, Effect};
use crate::world_state::{WorldMutation, WorldThreshold};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone)]
pub struct LintDiagnostic {
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct LintReport {
    pub diagnostics: Vec<LintDiagnostic>,
}

impl LintReport {
    pub fn errors(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count()
    }

    pub fn warnings(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .count()
    }

    pub fn is_clean(&self) -> bool {
        self.errors() == 0
    }

    fn error(&mut self, code: &'static str, msg: impl Into<String>) {
        self.diagnostics.push(LintDiagnostic {
            severity: Severity::Error,
            code,
            message: msg.into(),
        });
    }

    fn warn(&mut self, code: &'static str, msg: impl Into<String>) {
        self.diagnostics.push(LintDiagnostic {
            severity: Severity::Warning,
            code,
            message: msg.into(),
        });
    }
}

pub fn lint_cartridge(cartridge: &WorldCartridge) -> LintReport {
    let mut report = LintReport::default();
    let m = &cartridge.manifest;

    // 1. Manifest sanity
    if !m.has_location(&m.starting_location) {
        report.error(
            "E001",
            format!("starting_location '{}' does not exist", m.starting_location),
        );
    }
    if m.social_axes.len() < 2 {
        report.warn(
            "W001",
            "World declares fewer than 2 social axes; multi-axis progression works best with 3-6 axes.",
        );
    }
    for (loc_id, loc) in &m.locations {
        for next in &loc.connected_to {
            if !m.has_location(next) {
                report.error(
                    "E002",
                    format!("Location '{}' connects to unknown location '{}'", loc_id, next),
                );
            }
        }
        for clue in &loc.lore_clues {
            if !cartridge.lore.contains_node(clue) {
                report.error(
                    "E003",
                    format!("Location '{}' references unknown lore clue '{}'", loc_id, clue),
                );
            }
        }
    }

    // 2. Layer 1: Lore Graph referential integrity
    for edge in &cartridge.lore.edges {
        if !cartridge.lore.contains_node(&edge.from) {
            report.error(
                "E101",
                format!("Lore edge origin '{}' does not exist", edge.from),
            );
        }
        if !cartridge.lore.contains_node(&edge.to) {
            report.error(
                "E102",
                format!("Lore edge target '{}' does not exist", edge.to),
            );
        }
    }

    // 3. Layer 2: World-State ripple rules
    for rule in &cartridge.world_state.ripple_rules {
        let var = match &rule.when {
            WorldThreshold::IntAtLeast { var, .. }
            | WorldThreshold::IntAtMost { var, .. }
            | WorldThreshold::Equals { var, .. } => var,
        };
        if !m.has_world_var(var) {
            report.error(
                "E201",
                format!("Ripple rule '{}' checks undeclared world_var '{}'", rule.id, var),
            );
        }
        for mut_op in &rule.mutations {
            let target_var = match mut_op {
                WorldMutation::Set { var, .. } | WorldMutation::AddInt { var, .. } => var,
            };
            if !m.has_world_var(target_var) {
                report.error(
                    "E202",
                    format!(
                        "Ripple rule '{}' mutates undeclared world_var '{}'",
                        rule.id, target_var
                    ),
                );
            }
        }
        for fd in &rule.faction_social_effects {
            if !m.has_faction(&fd.faction_id) {
                report.error(
                    "E203",
                    format!(
                        "Ripple rule '{}' targets unknown faction '{}'",
                        rule.id, fd.faction_id
                    ),
                );
            }
            if !m.has_axis(&fd.axis) {
                report.error(
                    "E204",
                    format!(
                        "Ripple rule '{}' references unknown social axis '{}'",
                        rule.id, fd.axis
                    ),
                );
            }
        }
    }

    // 4. Layer 3: NPC Social Graph
    for (npc_id, npc) in &cartridge.social.npcs {
        if !m.has_faction(&npc.faction_id) {
            report.error(
                "E301",
                format!("NPC '{}' belongs to unknown faction '{}'", npc_id, npc.faction_id),
            );
        }
        if !m.has_location(&npc.location_id) {
            report.error(
                "E302",
                format!("NPC '{}' starts in unknown location '{}'", npc_id, npc.location_id),
            );
        }
        for (slot, loc) in &npc.schedule {
            if !m.time_slots.iter().any(|s| s == slot) {
                report.error(
                    "E308",
                    format!(
                        "NPC '{}' schedule references unknown time_slot '{}'",
                        npc_id, slot
                    ),
                );
            }
            if !m.has_location(loc) {
                report.error(
                    "E309",
                    format!(
                        "NPC '{}' schedule at '{}' references unknown location '{}'",
                        npc_id, slot, loc
                    ),
                );
            }
        }
        for axis in npc.stats.keys() {
            if !m.has_axis(axis) {
                report.error(
                    "E303",
                    format!("NPC '{}' initializes undeclared social axis '{}'", npc_id, axis),
                );
            }
        }
        if let Some(ref belief_id) = npc.belief_lore_id {
            if !cartridge.lore.contains_node(belief_id) {
                report.error(
                    "E304",
                    format!("NPC '{}' holds unknown lore belief '{}'", npc_id, belief_id),
                );
            }
        }
        for rx in &npc.action_reactions {
            if !m.has_verb(&rx.verb) {
                report.warn(
                    "W301",
                    format!("NPC '{}' reacts to verb '{}' not listed in manifest.action_verbs", npc_id, rx.verb),
                );
            }
            if !m.has_axis(&rx.axis) {
                report.error(
                    "E305",
                    format!("NPC '{}' action reaction uses unknown axis '{}'", npc_id, rx.axis),
                );
            }
        }
    }
    for rel in &cartridge.social.relations {
        if !cartridge.social.npcs.contains_key(&rel.from_npc) {
            report.error(
                "E306",
                format!("NPC relation origin '{}' does not exist", rel.from_npc),
            );
        }
        if !cartridge.social.npcs.contains_key(&rel.to_npc) {
            report.error(
                "E307",
                format!("NPC relation target '{}' does not exist", rel.to_npc),
            );
        }
    }

    // 5. Layer 4: Silent Lore Triggers must point to valid Lore + be foreshadowed
    for trig in &cartridge.silent_triggers {
        if !cartridge.lore.contains_node(&trig.lore_node_id) {
            report.error(
                "E401",
                format!(
                    "Silent trigger '{}' references missing lore node '{}'",
                    trig.id, trig.lore_node_id
                ),
            );
        } else if cartridge.lore.foreshadowing_sources(&trig.lore_node_id).is_empty() {
            report.warn(
                "W401",
                format!(
                    "Silent trigger '{}' (lore '{}') has no `foreshadows` lore clue edge — players can only stumble on it accidentally.",
                    trig.id, trig.lore_node_id
                ),
            );
        }
        for step in &trig.steps {
            if !m.has_verb(&step.verb) {
                report.warn(
                    "W402",
                    format!(
                        "Silent trigger '{}' uses verb '{}' not declared in manifest.action_verbs",
                        trig.id, step.verb
                    ),
                );
            }
            if let Some(ref loc) = step.location {
                if !m.has_location(loc) {
                    report.error(
                        "E402",
                        format!(
                            "Silent trigger '{}' step references unknown location '{}'",
                            trig.id, loc
                        ),
                    );
                }
            }
        }
        if let Some(ref cond) = trig.extra_condition {
            lint_condition(cartridge, cond, &format!("silent_trigger:{}", trig.id), &mut report);
        }
        for eff in &trig.effects {
            lint_effect(cartridge, eff, &format!("silent_trigger:{}", trig.id), &mut report);
        }
    }

    // 6. Layer 5: Storylets & Dormant Plot Twists
    for st in &cartridge.storylets {
        if let Some(ref npc_id) = st.npc_id {
            if !cartridge.social.npcs.contains_key(npc_id) {
                report.error(
                    "E501",
                    format!("Storylet '{}' references unknown NPC '{}'", st.id, npc_id),
                );
            }
        }
        lint_condition(cartridge, &st.condition, &format!("storylet:{}", st.id), &mut report);
        for choice in &st.choices {
            if let Some(ref cond) = choice.condition {
                lint_condition(
                    cartridge,
                    cond,
                    &format!("storylet:{}:choice:{}", st.id, choice.id),
                    &mut report,
                );
            }
            for eff in &choice.effects {
                lint_effect(
                    cartridge,
                    eff,
                    &format!("storylet:{}:choice:{}", st.id, choice.id),
                    &mut report,
                );
            }
        }
    }

    for tw in &cartridge.plot_twists {
        let has_hidden_edge = cartridge.social.relations.iter().any(|r| {
            r.from_npc == tw.secret_from_npc && r.to_npc == tw.secret_to_npc && r.hidden
        });
        if !has_hidden_edge {
            report.error(
                "E502",
                format!(
                    "PlotTwist '{}' expects a hidden NPC relation {} -> {}, but none exists",
                    tw.id, tw.secret_from_npc, tw.secret_to_npc
                ),
            );
        }
        lint_condition(cartridge, &tw.condition, &format!("twist:{}", tw.id), &mut report);
        for eff in &tw.effects {
            lint_effect(cartridge, eff, &format!("twist:{}", tw.id), &mut report);
        }
    }

    // 7. Branching Dialogue Graphs
    for (tree_id, tree) in &cartridge.dialogues {
        if !cartridge.social.npcs.contains_key(&tree.npc_id) {
            report.error(
                "E801",
                format!("Dialogue '{}' references unknown NPC '{}'", tree_id, tree.npc_id),
            );
        }
        if !tree.nodes.contains_key(&tree.entry_node) {
            report.error(
                "E802",
                format!(
                    "Dialogue '{}' entry_node '{}' does not exist",
                    tree_id, tree.entry_node
                ),
            );
        }
        if let Some(ref cond) = tree.condition {
            lint_condition(cartridge, cond, &format!("dialogue:{}", tree_id), &mut report);
        }
        for (node_id, node) in &tree.nodes {
            if !cartridge.social.npcs.contains_key(&node.speaker_npc) {
                report.error(
                    "E803",
                    format!(
                        "Dialogue '{}' node '{}' references unknown speaker '{}'",
                        tree_id, node_id, node.speaker_npc
                    ),
                );
            }
            for opt in &node.options {
                if let Some(ref next_id) = opt.next_node {
                    if !tree.nodes.contains_key(next_id) {
                        report.error(
                            "E804",
                            format!(
                                "Dialogue '{}' option '{}' links to missing next_node '{}'",
                                tree_id, opt.id, next_id
                            ),
                        );
                    }
                }
                if let Some(ref cond) = opt.condition {
                    lint_condition(
                        cartridge,
                        cond,
                        &format!("dialogue:{}:opt:{}", tree_id, opt.id),
                        &mut report,
                    );
                }
                for eff in &opt.effects {
                    lint_effect(
                        cartridge,
                        eff,
                        &format!("dialogue:{}:opt:{}", tree_id, opt.id),
                        &mut report,
                    );
                }
            }
        }
    }

    report
}

fn lint_condition(cartridge: &WorldCartridge, cond: &Condition, ctx: &str, report: &mut LintReport) {
    match cond {
        Condition::All(list) | Condition::Any(list) => {
            for c in list {
                lint_condition(cartridge, c, ctx, report);
            }
        }
        Condition::Not(inner) => lint_condition(cartridge, inner, ctx, report),
        Condition::NpcStatAtLeast { npc, axis, .. } | Condition::NpcStatAtMost { npc, axis, .. } => {
            if !cartridge.social.npcs.contains_key(npc) {
                report.error("E601", format!("{} checks unknown NPC '{}'", ctx, npc));
            }
            if !cartridge.manifest.has_axis(axis) {
                report.error("E602", format!("{} checks unknown social axis '{}'", ctx, axis));
            }
        }
        Condition::WorldVarGte { var, .. }
        | Condition::WorldVarLte { var, .. }
        | Condition::WorldVarEq { var, .. } => {
            if !cartridge.manifest.has_world_var(var) {
                report.error("E603", format!("{} checks unknown world_var '{}'", ctx, var));
            }
        }
        Condition::LoreDiscovered(id) => {
            if !cartridge.lore.contains_node(id) {
                report.error("E604", format!("{} checks unknown lore_id '{}'", ctx, id));
            }
        }
        Condition::AtLocation(loc) => {
            if !cartridge.manifest.has_location(loc) {
                report.error("E605", format!("{} checks unknown location '{}'", ctx, loc));
            }
        }
        Condition::SecretRevealed { from_npc, to_npc } => {
            if !cartridge.social.npcs.contains_key(from_npc)
                || !cartridge.social.npcs.contains_key(to_npc)
            {
                report.error(
                    "E606",
                    format!("{} checks secret between unknown NPCs {} -> {}", ctx, from_npc, to_npc),
                );
            }
        }
        Condition::QuestIs { .. } | Condition::HasItem(_) | Condition::DayAtLeast(_) => {}
    }
}

fn lint_effect(cartridge: &WorldCartridge, eff: &Effect, ctx: &str, report: &mut LintReport) {
    match eff {
        Effect::SetWorldVar { var, .. } | Effect::AddWorldVarInt { var, .. } => {
            if !cartridge.manifest.has_world_var(var) {
                report.error("E701", format!("{} mutates unknown world_var '{}'", ctx, var));
            }
        }
        Effect::ChangeNpcStat { npc, axis, .. } => {
            if !cartridge.social.npcs.contains_key(npc) {
                report.error("E702", format!("{} mutates unknown NPC '{}'", ctx, npc));
            }
            if !cartridge.manifest.has_axis(axis) {
                report.error("E703", format!("{} mutates unknown social axis '{}'", ctx, axis));
            }
        }
        Effect::DiscoverLore(id) => {
            if !cartridge.lore.contains_node(id) {
                report.error("E704", format!("{} discovers unknown lore_id '{}'", ctx, id));
            }
        }
        Effect::RevealSecret { from_npc, to_npc } => {
            if !cartridge.social.npcs.contains_key(from_npc)
                || !cartridge.social.npcs.contains_key(to_npc)
            {
                report.error(
                    "E705",
                    format!("{} reveals secret between unknown NPCs {} -> {}", ctx, from_npc, to_npc),
                );
            }
        }
        Effect::SetQuestState { .. }
        | Effect::GiveItem(_)
        | Effect::RemoveItem(_)
        | Effect::AddJournalEntry(_) => {}
    }
}
