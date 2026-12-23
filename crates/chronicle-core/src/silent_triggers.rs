//! Layer 4: Semantic Action Bus & Silent Lore-Triggered Quest Matcher.
//!
//! Enables quests, world awakenings, and ancient taboos that activate *purely*
//! when the player performs physical/systemic actions grounded in the world's
//! lore — with zero NPC dialogue and zero UI quest markers beforehand.

use std::collections::BTreeSet;

use crate::lore::LoreGraph;
use crate::storylet::{Condition, Effect};

/// Structured semantic triple emitted by any 3D gameplay module or CLI action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionEvent {
    pub verb: String,
    pub target: Option<String>,
    pub item: Option<String>,
    pub location: String,
    pub time_slot: String,
    pub day: u32,
}

/// Single step in a silent lore action pattern.
#[derive(Debug, Clone)]
pub struct PatternStep {
    pub verb: String,
    pub target: Option<String>,
    pub item: Option<String>,
    pub location: Option<String>,
    pub time_slot: Option<String>,
}

impl PatternStep {
    pub fn matches(&self, event: &ActionEvent) -> bool {
        if self.verb != event.verb {
            return false;
        }
        if let Some(ref req_target) = self.target {
            if event.target.as_deref() != Some(req_target.as_str()) {
                return false;
            }
        }
        if let Some(ref req_item) = self.item {
            if event.item.as_deref() != Some(req_item.as_str()) {
                return false;
            }
        }
        if let Some(ref req_loc) = self.location {
            if event.location != *req_loc {
                return false;
            }
        }
        if let Some(ref req_time) = self.time_slot {
            if event.time_slot != *req_time {
                return false;
            }
        }
        true
    }
}

/// Whether the player discovered the silent quest intentionally (having read lore clues)
/// or accidentally (stumbled into a ritual or broke a taboo without knowing why!).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryMode {
    Intentional,
    Accidental,
}

/// A dialogue-free quest/event trigger defined purely by lore & physical actions.
#[derive(Debug, Clone)]
pub struct SilentLoreTrigger {
    pub id: String,
    pub title: String,
    /// Lore node representing the ritual, ancient protocol, or taboo behind this trigger.
    pub lore_node_id: String,
    /// If true, steps must occur in exact order; if false, any order across history matches.
    pub ordered: bool,
    pub steps: Vec<PatternStep>,
    /// Optional additional world/graph condition (e.g., `geomagnetic_storm >= 3`).
    pub extra_condition: Option<Condition>,
    /// Narrative message shown when the player already read the foreshadowing lore.
    pub intentional_narration: String,
    /// Eerie/mysterious narration shown if the player triggered it *accidentally* without reading the lore!
    pub accidental_narration: String,
    /// Graph mutations, quest unlocks, and world effects fired upon awakening.
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone)]
pub struct FiredSilentTrigger {
    pub trigger_id: String,
    pub title: String,
    pub lore_node_id: String,
    pub mode: DiscoveryMode,
    pub narration: String,
    pub effects: Vec<Effect>,
}

/// Matches accumulated player action history against all armed SilentLoreTriggers.
pub fn match_silent_triggers<F>(
    triggers: &[SilentLoreTrigger],
    already_fired: &BTreeSet<String>,
    history: &[ActionEvent],
    lore: &LoreGraph,
    eval_condition: F,
) -> Vec<FiredSilentTrigger>
where
    F: Fn(&Condition) -> bool,
{
    let mut newly_fired = Vec::new();

    for trigger in triggers {
        if already_fired.contains(&trigger.id) || trigger.steps.is_empty() {
            continue;
        }
        if let Some(ref cond) = trigger.extra_condition {
            if !eval_condition(cond) {
                continue;
            }
        }

        let matched = if trigger.ordered {
            matches_ordered(&trigger.steps, history)
        } else {
            matches_unordered(&trigger.steps, history)
        };

        if matched {
            let mode = if lore.player_has_clue_for(&trigger.lore_node_id) {
                DiscoveryMode::Intentional
            } else {
                DiscoveryMode::Accidental
            };
            let narration = match mode {
                DiscoveryMode::Intentional => trigger.intentional_narration.clone(),
                DiscoveryMode::Accidental => trigger.accidental_narration.clone(),
            };
            newly_fired.push(FiredSilentTrigger {
                trigger_id: trigger.id.clone(),
                title: trigger.title.clone(),
                lore_node_id: trigger.lore_node_id.clone(),
                mode,
                narration,
                effects: trigger.effects.clone(),
            });
        }
    }

    newly_fired
}

fn matches_ordered(steps: &[PatternStep], history: &[ActionEvent]) -> bool {
    let mut step_idx = 0;
    for event in history {
        if steps[step_idx].matches(event) {
            step_idx += 1;
            if step_idx == steps.len() {
                return true;
            }
        }
    }
    false
}

fn matches_unordered(steps: &[PatternStep], history: &[ActionEvent]) -> bool {
    steps
        .iter()
        .all(|step| history.iter().any(|event| step.matches(event)))
}
