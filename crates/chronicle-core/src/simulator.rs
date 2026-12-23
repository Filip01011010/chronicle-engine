//! Headless Multi-Persona Playtest Simulator.
//!
//! Runs distinct automated player archetypes (`LoreHunter`, `Diplomat`,
//! `Disruptor`, `AccidentalWanderer`) through ANY loaded WorldCartridge to verify
//! emergent NPC social ripples, compound-stat quest unlocks, silent lore quests
//! (both intentional & accidental), and dormant plot twists — in milliseconds!

use crate::engine::{ChronicleEngine, WorldCartridge};
use crate::silent_triggers::DiscoveryMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonaKind {
    /// Explores locations, reads lore clues first, then intentionally performs lore rituals.
    LoreHunter,
    /// Focuses on NPC storylets, chooses cooperative/diplomatic paths, builds multi-axis trust.
    Diplomat,
    /// Picks disruptive/defiant choices, provokes rumors, breaks taboos, triggers alternate arcs.
    Disruptor,
    /// Ignores reading lore books and experiments physically -> proves Accidental Silent Discovery!
    AccidentalWanderer,
}

impl PersonaKind {
    pub fn name(&self) -> &'static str {
        match self {
            Self::LoreHunter => "Lore Hunter (Reads clues -> Intentional Silent Quests)",
            Self::Diplomat => "Diplomat (Multi-axis NPC bonds & compound side quests)",
            Self::Disruptor => "Disruptor (Provokes ripples, taboos & Plot Twists)",
            Self::AccidentalWanderer => "Accidental Wanderer (Zero lore read -> Mysterious Awakenings)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SimulationSummary {
    pub persona: PersonaKind,
    pub days_simulated: u32,
    pub lore_discovered: usize,
    pub storylets_completed: Vec<String>,
    pub silent_triggers_intentional: Vec<String>,
    pub silent_triggers_accidental: Vec<String>,
    pub twists_revealed: Vec<String>,
    pub total_npc_memories: usize,
    pub highlight_log: Vec<String>,
}

/// Runs all 4 personas deterministically against `cartridge`.
pub fn simulate_all_personas(cartridge: &WorldCartridge, max_days: u32) -> Vec<SimulationSummary> {
    [
        PersonaKind::LoreHunter,
        PersonaKind::Diplomat,
        PersonaKind::Disruptor,
        PersonaKind::AccidentalWanderer,
    ]
    .into_iter()
    .map(|p| simulate_persona(cartridge, p, max_days))
    .collect()
}

pub fn simulate_persona(
    cartridge: &WorldCartridge,
    persona: PersonaKind,
    max_days: u32,
) -> SimulationSummary {
    let mut engine = ChronicleEngine::from_cartridge(cartridge.clone());
    let mut intentional = Vec::new();
    let mut accidental = Vec::new();
    let mut twists = Vec::new();
    let mut highlights = Vec::new();

    for day_step in 0..max_days {
        match persona {
            PersonaKind::LoreHunter => {
                // 1. Explore locations and inspect lore clues first
                let locs: Vec<String> = engine.manifest.locations.keys().cloned().collect();
                if let Some(loc_id) = locs.get(day_step as usize % locs.len().max(1)) {
                    let _ = engine.move_to(loc_id);
                    let clues = engine.manifest.locations[loc_id].lore_clues.clone();
                    for clue in clues {
                        if !engine.lore.is_discovered(&clue) {
                            if let Ok(rep) = engine.discover_lore(&clue) {
                                collect_highlights(&rep.logs, &mut highlights);
                            }
                        }
                    }
                }
                // 2. If player has foreshadowing clues for a silent trigger, deliberately perform its steps!
                let triggers = engine.silent_triggers.clone();
                for trig in triggers {
                    if !engine.fired_silent_triggers.contains(&trig.id)
                        && engine.lore.player_has_clue_for(&trig.lore_node_id)
                    {
                        for step in &trig.steps {
                            if let Some(ref loc) = step.location {
                                let _ = engine.move_to(loc);
                            }
                            if let Some(ref ts) = step.time_slot {
                                engine.set_time_slot(ts);
                            }
                            let rep = engine.perform_action(
                                &step.verb,
                                step.target.clone(),
                                step.item.clone(),
                            );
                            record_report(&rep, &mut intentional, &mut accidental, &mut twists, &mut highlights);
                        }
                    }
                }
                // 3. Also engage available storylets (first choice)
                play_first_storylet(&mut engine, 0, &mut intentional, &mut accidental, &mut twists, &mut highlights);
            }
            PersonaKind::Diplomat => {
                // Discover one clue per day and always take the first (cooperative/trust-building) choice
                discover_next_location_clue(&mut engine, &mut highlights);
                play_first_storylet(&mut engine, 0, &mut intentional, &mut accidental, &mut twists, &mut highlights);
            }
            PersonaKind::Disruptor => {
                // Take the last (bold/defiant/disruptive) choice in available storylets + trigger all location entries
                let locs: Vec<String> = engine.manifest.locations.keys().cloned().collect();
                if let Some(loc_id) = locs.get(day_step as usize % locs.len().max(1)) {
                    if let Ok(rep) = engine.move_to(loc_id) {
                        record_report(&rep, &mut intentional, &mut accidental, &mut twists, &mut highlights);
                    }
                }
                play_last_storylet(&mut engine, &mut intentional, &mut accidental, &mut twists, &mut highlights);
            }
            PersonaKind::AccidentalWanderer => {
                // NEVER reads lore clues! Experiments physically with the first trigger's actions anyway.
                if day_step == 0 {
                    if let Some(trig) = engine.silent_triggers.first().cloned() {
                        for step in &trig.steps {
                            if let Some(ref loc) = step.location {
                                let _ = engine.move_to(loc);
                            }
                            if let Some(ref ts) = step.time_slot {
                                engine.set_time_slot(ts);
                            }
                            let rep = engine.perform_action(
                                &step.verb,
                                step.target.clone(),
                                step.item.clone(),
                            );
                            record_report(&rep, &mut intentional, &mut accidental, &mut twists, &mut highlights);
                        }
                    }
                }
                play_first_storylet(&mut engine, 0, &mut intentional, &mut accidental, &mut twists, &mut highlights);
            }
        }

        let day_rep = engine.advance_day();
        record_report(&day_rep, &mut intentional, &mut accidental, &mut twists, &mut highlights);
    }

    let total_npc_memories = engine.social.npcs.values().map(|n| n.memories.len()).sum();

    SimulationSummary {
        persona,
        days_simulated: max_days,
        lore_discovered: engine.lore.discovered.len(),
        storylets_completed: engine.completed_storylets.into_iter().collect(),
        silent_triggers_intentional: intentional,
        silent_triggers_accidental: accidental,
        twists_revealed: twists,
        total_npc_memories,
        highlight_log: highlights,
    }
}

fn discover_next_location_clue(engine: &mut ChronicleEngine, highlights: &mut Vec<String>) {
    let clues: Vec<String> = engine
        .manifest
        .locations
        .values()
        .flat_map(|l| l.lore_clues.iter().cloned())
        .collect();
    for clue in clues {
        if !engine.lore.is_discovered(&clue) {
            if let Ok(rep) = engine.discover_lore(&clue) {
                collect_highlights(&rep.logs, highlights);
            }
            break;
        }
    }
}

fn play_first_storylet(
    engine: &mut ChronicleEngine,
    choice_idx: usize,
    intentional: &mut Vec<String>,
    accidental: &mut Vec<String>,
    twists: &mut Vec<String>,
    highlights: &mut Vec<String>,
) {
    let avail: Vec<(String, Vec<String>)> = engine
        .available_storylets()
        .into_iter()
        .map(|s| {
            let choices = s
                .choices
                .iter()
                .filter(|c| c.condition.as_ref().is_none_or(|cond| engine.eval_condition(cond)))
                .map(|c| c.id.clone())
                .collect();
            (s.id.clone(), choices)
        })
        .collect();

    if let Some((st_id, choices)) = avail.first() {
        if let Some(ch_id) = choices.get(choice_idx).or_else(|| choices.first()) {
            if let Ok(rep) = engine.choose_storylet(st_id, ch_id) {
                record_report(&rep, intentional, accidental, twists, highlights);
            }
        }
    }
}

fn play_last_storylet(
    engine: &mut ChronicleEngine,
    intentional: &mut Vec<String>,
    accidental: &mut Vec<String>,
    twists: &mut Vec<String>,
    highlights: &mut Vec<String>,
) {
    let avail: Vec<(String, Vec<String>)> = engine
        .available_storylets()
        .into_iter()
        .map(|s| {
            let choices = s
                .choices
                .iter()
                .filter(|c| c.condition.as_ref().is_none_or(|cond| engine.eval_condition(cond)))
                .map(|c| c.id.clone())
                .collect();
            (s.id.clone(), choices)
        })
        .collect();

    if let Some((st_id, choices)) = avail.first() {
        if let Some(ch_id) = choices.last() {
            if let Ok(rep) = engine.choose_storylet(st_id, ch_id) {
                record_report(&rep, intentional, accidental, twists, highlights);
            }
        }
    }
}

fn record_report(
    rep: &crate::engine::StepReport,
    intentional: &mut Vec<String>,
    accidental: &mut Vec<String>,
    twists: &mut Vec<String>,
    highlights: &mut Vec<String>,
) {
    for trig in &rep.fired_silent_triggers {
        match trig.mode {
            DiscoveryMode::Intentional => intentional.push(trig.title.clone()),
            DiscoveryMode::Accidental => accidental.push(trig.title.clone()),
        }
    }
    for tw in &rep.revealed_twists {
        twists.push(tw.clone());
    }
    collect_highlights(&rep.logs, highlights);
}

fn collect_highlights(logs: &[String], highlights: &mut Vec<String>) {
    for line in logs {
        if line.contains("SILENT LORE")
            || line.contains("MYSTERIOUS SILENT")
            || line.contains("PLOT TWIST")
            || line.contains("Delayed World Ripple")
            || line.contains("Rumor queued")
            || line.contains("[Storylet:")
        {
            highlights.push(line.clone());
        }
    }
}
