//! Layer 3: Multi-Axis NPC Social & Memory Graph with Daily Schedules & Multi-Hop Rumor Decay.
//!
//! Each `(Player -> NPC)` relationship carries a world-defined vector of social
//! stats, NPCs move dynamically across locations by `time_slot`, and `NPC -> NPC`
//! edges propagate cycle-safe, decaying multi-hop rumors across days.

use std::collections::{BTreeMap, BTreeSet};

use crate::manifest::SocialAxisDef;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NpcRelationKind {
    Sibling,
    Rival,
    Mentor,
    OwesDebt,
    SecretAlly,
    FactionPeer,
    Spouse,
    Distrusts,
}

impl NpcRelationKind {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "sibling" => Some(Self::Sibling),
            "rival" => Some(Self::Rival),
            "mentor" => Some(Self::Mentor),
            "owes_debt" => Some(Self::OwesDebt),
            "secret_ally" => Some(Self::SecretAlly),
            "faction_peer" => Some(Self::FactionPeer),
            "spouse" => Some(Self::Spouse),
            "distrusts" => Some(Self::Distrusts),
            _ => None,
        }
    }
}

/// Directed edge between two NPCs controlling how reputation and rumors ripple.
#[derive(Debug, Clone)]
pub struct NpcRelation {
    pub from_npc: String,
    pub to_npc: String,
    pub kind: NpcRelationKind,
    /// Signed ripple multiplier (-1.0 to 1.0). Negative for rivals: helping A lowers B's warmth/trust.
    pub ripple_weight: f32,
    /// Days it takes for gossip/news to reach `to_npc`.
    pub delay_days: u32,
    /// If true, hidden from the player UI until revealed by a Plot Twist or investigation!
    pub hidden: bool,
    pub revealed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemorySource {
    DirectInteraction,
    WitnessedAction,
    RumorFromNpc { npc_id: String, hop: u8 },
    WorldEvent,
}

#[derive(Debug, Clone)]
pub struct MemoryEntry {
    pub day: u32,
    pub summary: String,
    pub source: MemorySource,
    pub axis: String,
    pub delta: i32,
}

#[derive(Debug, Clone)]
pub struct Npc {
    pub id: String,
    pub name: String,
    pub role: String,
    pub faction_id: String,
    /// Default / home location ID.
    pub location_id: String,
    /// Optional daily schedule mapping `time_slot -> location_id`.
    pub schedule: BTreeMap<String, String>,
    pub bio: String,
    /// Multi-axis stats toward the player, keyed by WorldManifest `SocialAxisDef.id`.
    pub stats: BTreeMap<String, i32>,
    /// Optional lore belief node this NPC holds (may be a distortion of canonical truth).
    pub belief_lore_id: Option<String>,
    /// Player action verbs this NPC notices and cares about if present (or via world broadcast).
    pub action_reactions: Vec<NpcActionReaction>,
    pub memories: Vec<MemoryEntry>,
}

impl Npc {
    /// Returns the NPC's active location at the given `time_slot`, falling back to `location_id`.
    pub fn location_at<'a>(&'a self, time_slot: &str) -> &'a str {
        self.schedule
            .get(time_slot)
            .map(String::as_str)
            .unwrap_or(self.location_id.as_str())
    }
}

/// Defines how an NPC reacts to a *non-dialogue* player action (witnessed or location-wide).
#[derive(Debug, Clone)]
pub struct NpcActionReaction {
    pub verb: String,
    pub item_filter: Option<String>,
    pub location_filter: Option<String>,
    /// If true, NPC only reacts if physically at the same location during that `time_slot`.
    pub must_be_present: bool,
    pub axis: String,
    pub delta: i32,
    pub memory_note: String,
}

#[derive(Debug, Clone)]
pub struct PendingRumor {
    pub target_npc: String,
    pub source_npc: String,
    pub fire_on_day: u32,
    pub axis: String,
    pub delta: i32,
    pub reason: String,
    pub hop: u8,
    pub visited: BTreeSet<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SocialGraph {
    pub npcs: BTreeMap<String, Npc>,
    pub relations: Vec<NpcRelation>,
    pub pending_rumors: Vec<PendingRumor>,
}

impl SocialGraph {
    pub fn get_stat(&self, npc_id: &str, axis: &str) -> Option<i32> {
        self.npcs.get(npc_id)?.stats.get(axis).copied()
    }

    /// Modifies `(Player -> npc_id)[axis]` by `delta`, logs the NPC memory, and
    /// schedules cycle-safe, decaying multi-hop social ripples along `NPC -> NPC` edges.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_stat_delta(
        &mut self,
        npc_id: &str,
        axis: &str,
        delta: i32,
        reason: &str,
        source: MemorySource,
        current_day: u32,
        propagate_ripples: bool,
        max_hops: u8,
        hop_decay: f32,
        axis_defs: &BTreeMap<String, SocialAxisDef>,
    ) -> Vec<String> {
        let mut visited = BTreeSet::new();
        visited.insert(npc_id.to_string());
        self.apply_stat_delta_hop(
            npc_id,
            axis,
            delta,
            reason,
            source,
            current_day,
            if propagate_ripples { 0 } else { max_hops },
            max_hops,
            hop_decay,
            visited,
            axis_defs,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_stat_delta_hop(
        &mut self,
        npc_id: &str,
        axis: &str,
        delta: i32,
        reason: &str,
        source: MemorySource,
        current_day: u32,
        current_hop: u8,
        max_hops: u8,
        hop_decay: f32,
        visited: BTreeSet<String>,
        axis_defs: &BTreeMap<String, SocialAxisDef>,
    ) -> Vec<String> {
        let mut logs = Vec::new();
        if delta == 0 {
            return logs;
        }
        let Some(axis_def) = axis_defs.get(axis) else {
            return logs;
        };

        let npc_name = {
            let Some(npc) = self.npcs.get_mut(npc_id) else {
                return logs;
            };
            let prev = npc.stats.get(axis).copied().unwrap_or(axis_def.default);
            let next = axis_def.clamp(prev.saturating_add(delta));
            npc.stats.insert(axis.to_string(), next);
            npc.memories.push(MemoryEntry {
                day: current_day,
                summary: reason.to_string(),
                source: source.clone(),
                axis: axis.to_string(),
                delta,
            });
            let hop_tag = match source {
                MemorySource::RumorFromNpc { hop, .. } => format!(" [hop {}]", hop),
                _ => String::new(),
            };
            logs.push(format!(
                "[Social{}] {} ({}): {} {:+} -> {} ({})",
                hop_tag, npc.name, npc.id, axis, delta, next, reason
            ));
            npc.name.clone()
        };

        let next_hop = current_hop.saturating_add(1);
        if next_hop <= max_hops {
            let decay_factor = if current_hop == 0 { 1.0 } else { hop_decay };
            let outgoing: Vec<NpcRelation> = self
                .relations
                .iter()
                .filter(|r| r.from_npc == npc_id && !visited.contains(&r.to_npc))
                .cloned()
                .collect();

            for rel in outgoing {
                let rippled = ((delta as f32) * rel.ripple_weight * decay_factor).round() as i32;
                if rippled == 0 {
                    continue;
                }
                let mut next_visited = visited.clone();
                next_visited.insert(rel.to_npc.clone());

                let fire_on_day = current_day + rel.delay_days;
                let rumor_reason = format!("Heard via {} ({})", npc_name, reason);
                if rel.delay_days == 0 {
                    let sub_logs = self.apply_stat_delta_hop(
                        &rel.to_npc,
                        axis,
                        rippled,
                        &rumor_reason,
                        MemorySource::RumorFromNpc {
                            npc_id: npc_id.to_string(),
                            hop: next_hop,
                        },
                        current_day,
                        next_hop,
                        max_hops,
                        hop_decay,
                        next_visited,
                        axis_defs,
                    );
                    logs.extend(sub_logs);
                } else {
                    self.pending_rumors.push(PendingRumor {
                        target_npc: rel.to_npc.clone(),
                        source_npc: npc_id.to_string(),
                        fire_on_day,
                        axis: axis.to_string(),
                        delta: rippled,
                        reason: rumor_reason,
                        hop: next_hop,
                        visited: next_visited,
                    });
                    if !rel.hidden || rel.revealed {
                        logs.push(format!(
                            "  -> [Rumor hop {} queued for Day {}] Ripple toward {} ({} {:+})",
                            next_hop, fire_on_day, rel.to_npc, axis, rippled
                        ));
                    }
                }
            }
        }

        logs
    }

    /// Delivers all pending NPC rumors due on or before `current_day`, continuing
    /// multi-hop cascades up to `max_hops` with `hop_decay`.
    pub fn deliver_due_rumors(
        &mut self,
        current_day: u32,
        max_hops: u8,
        hop_decay: f32,
        axis_defs: &BTreeMap<String, SocialAxisDef>,
    ) -> Vec<String> {
        let mut logs = Vec::new();
        let mut remaining = Vec::new();
        let due = std::mem::take(&mut self.pending_rumors);

        for rumor in due {
            if rumor.fire_on_day <= current_day {
                let mut sub = self.apply_stat_delta_hop(
                    &rumor.target_npc,
                    &rumor.axis,
                    rumor.delta,
                    &rumor.reason,
                    MemorySource::RumorFromNpc {
                        npc_id: rumor.source_npc,
                        hop: rumor.hop,
                    },
                    current_day,
                    rumor.hop,
                    max_hops,
                    hop_decay,
                    rumor.visited,
                    axis_defs,
                );
                logs.append(&mut sub);
            } else {
                remaining.push(rumor);
            }
        }
        // Any newly scheduled hop+1 rumors were appended to `self.pending_rumors` during delivery;
        // combine them cleanly with still-waiting rumors.
        let newly_scheduled = std::mem::take(&mut self.pending_rumors);
        remaining.extend(newly_scheduled);
        self.pending_rumors = remaining;
        logs
    }

    /// Reveals a hidden secret edge between `from_npc` and `to_npc`, returning true if newly revealed.
    pub fn reveal_secret_relation(&mut self, from_npc: &str, to_npc: &str) -> bool {
        let mut changed = false;
        for rel in &mut self.relations {
            if rel.from_npc == from_npc && rel.to_npc == to_npc && rel.hidden && !rel.revealed {
                rel.revealed = true;
                changed = true;
            }
        }
        changed
    }

    pub fn is_secret_revealed(&self, from_npc: &str, to_npc: &str) -> bool {
        self.relations
            .iter()
            .any(|r| r.from_npc == from_npc && r.to_npc == to_npc && r.revealed)
    }

    pub fn npcs_in_faction(&self, faction_id: &str) -> Vec<String> {
        self.npcs
            .values()
            .filter(|n| n.faction_id == faction_id)
            .map(|n| n.id.clone())
            .collect()
    }

    /// Lists all NPC IDs physically present at `location_id` during `time_slot`.
    pub fn npcs_at(&self, location_id: &str, time_slot: &str) -> Vec<&Npc> {
        self.npcs
            .values()
            .filter(|n| n.location_at(time_slot) == location_id)
            .collect()
    }
}
