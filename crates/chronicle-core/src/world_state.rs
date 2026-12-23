//! Layer 2: Live World-State Graph & Causal Ripple Engine.
//!
//! Tracks mutable world variables (economy, weather, faction pressures, clocks)
//! and executes multi-hop delayed causal ripple rules when thresholds cross.

use std::collections::{BTreeMap, BTreeSet};

use crate::manifest::VarValue;

/// Single mutation applied to a world variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldMutation {
    Set { var: String, value: VarValue },
    AddInt { var: String, delta: i32 },
}

/// Trigger threshold on a single world variable for causal ripple rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldThreshold {
    IntAtLeast { var: String, value: i32 },
    IntAtMost { var: String, value: i32 },
    Equals { var: String, value: VarValue },
}

/// Multi-hop causal ripple rule: when `when` holds, schedules `mutations`
/// after `delay_days` (Hop 1 = 0 days, Hop 2/3 = 1+ days).
#[derive(Debug, Clone)]
pub struct WorldRippleRule {
    pub id: String,
    pub description: String,
    pub when: WorldThreshold,
    pub delay_days: u32,
    pub one_shot: bool,
    pub mutations: Vec<WorldMutation>,
    /// Optional social ripple broadcast to an entire faction when this world event lands.
    pub faction_social_effects: Vec<FactionSocialDelta>,
}

#[derive(Debug, Clone)]
pub struct FactionSocialDelta {
    pub faction_id: String,
    pub axis: String,
    pub delta: i32,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct ScheduledWorldRipple {
    pub rule_id: String,
    pub description: String,
    pub fire_on_day: u32,
    pub mutations: Vec<WorldMutation>,
    pub faction_social_effects: Vec<FactionSocialDelta>,
}

#[derive(Debug, Clone, Default)]
pub struct WorldStateGraph {
    pub vars: BTreeMap<String, VarValue>,
    pub ripple_rules: Vec<WorldRippleRule>,
    pub fired_rules: BTreeSet<String>,
    pub pending_ripples: Vec<ScheduledWorldRipple>,
}

impl WorldStateGraph {
    pub fn get(&self, var: &str) -> Option<&VarValue> {
        self.vars.get(var)
    }

    pub fn get_int(&self, var: &str) -> Option<i32> {
        self.vars.get(var).and_then(VarValue::as_int)
    }

    pub fn get_bool(&self, var: &str) -> Option<bool> {
        self.vars.get(var).and_then(VarValue::as_bool)
    }

    pub fn apply_mutation(&mut self, mutation: &WorldMutation) -> Option<String> {
        match mutation {
            WorldMutation::Set { var, value } => {
                self.vars.insert(var.clone(), value.clone());
                Some(format!("world.{} = {:?}", var, value))
            }
            WorldMutation::AddInt { var, delta } => {
                let current = self.vars.get(var).and_then(VarValue::as_int).unwrap_or(0);
                let next = current.saturating_add(*delta);
                self.vars.insert(var.clone(), VarValue::Int(next));
                Some(format!("world.{} ({:+} -> {})", var, delta, next))
            }
        }
    }

    pub fn check_threshold(&self, threshold: &WorldThreshold) -> bool {
        match threshold {
            WorldThreshold::IntAtLeast { var, value } => {
                self.get_int(var).is_some_and(|cur| cur >= *value)
            }
            WorldThreshold::IntAtMost { var, value } => {
                self.get_int(var).is_some_and(|cur| cur <= *value)
            }
            WorldThreshold::Equals { var, value } => self.get(var) == Some(value),
        }
    }

    /// Evaluates all ripple rules against the current state; immediate ripples
    /// (`delay_days == 0`) apply right away, while delayed ripples enqueue.
    pub fn evaluate_ripples(
        &mut self,
        current_day: u32,
    ) -> (Vec<String>, Vec<FactionSocialDelta>) {
        let mut logs = Vec::new();
        let mut faction_deltas = Vec::new();

        let triggered: Vec<WorldRippleRule> = self
            .ripple_rules
            .iter()
            .filter(|rule| {
                if rule.one_shot && self.fired_rules.contains(&rule.id) {
                    return false;
                }
                let already_queued = self.pending_ripples.iter().any(|p| p.rule_id == rule.id);
                !already_queued && self.check_threshold(&rule.when)
            })
            .cloned()
            .collect();

        for rule in triggered {
            if rule.one_shot {
                self.fired_rules.insert(rule.id.clone());
            }
            if rule.delay_days == 0 {
                logs.push(format!("[World Ripple] {}", rule.description));
                for m in &rule.mutations {
                    if let Some(note) = self.apply_mutation(m) {
                        logs.push(format!("  -> {}", note));
                    }
                }
                faction_deltas.extend(rule.faction_social_effects.clone());
            } else {
                let fire_on_day = current_day + rule.delay_days;
                logs.push(format!(
                    "[World Ripple Scheduled for Day {}] {}",
                    fire_on_day, rule.description
                ));
                self.pending_ripples.push(ScheduledWorldRipple {
                    rule_id: rule.id,
                    description: rule.description,
                    fire_on_day,
                    mutations: rule.mutations,
                    faction_social_effects: rule.faction_social_effects,
                });
            }
        }

        (logs, faction_deltas)
    }

    /// Delivers all scheduled world ripples due on or before `current_day`.
    pub fn deliver_due_ripples(
        &mut self,
        current_day: u32,
    ) -> (Vec<String>, Vec<FactionSocialDelta>) {
        let mut logs = Vec::new();
        let mut faction_deltas = Vec::new();
        let mut remaining = Vec::new();
        let due = std::mem::take(&mut self.pending_ripples);

        for item in due {
            if item.fire_on_day <= current_day {
                logs.push(format!("[Delayed World Ripple] {}", item.description));
                for m in &item.mutations {
                    if let Some(note) = self.apply_mutation(m) {
                        logs.push(format!("  -> {}", note));
                    }
                }
                faction_deltas.extend(item.faction_social_effects);
            } else {
                remaining.push(item);
            }
        }
        self.pending_ripples = remaining;
        (logs, faction_deltas)
    }
}
