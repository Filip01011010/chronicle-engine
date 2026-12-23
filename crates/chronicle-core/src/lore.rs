//! Layer 1: Canonical Lore Graph.
//!
//! Encodes world history, myths, rituals, taboos, chronicles, and distorted
//! NPC/faction beliefs as a queryable typed graph so lore stays internally
//! consistent across quests, NPCs, and silent world triggers.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoreNodeKind {
    Era,
    HistoricalEvent,
    Myth,
    Faction,
    Location,
    Artifact,
    Ritual,
    Taboo,
    Chronicle,
    Culture,
    Belief,
}

impl LoreNodeKind {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "era" => Some(Self::Era),
            "historical_event" => Some(Self::HistoricalEvent),
            "myth" => Some(Self::Myth),
            "faction" => Some(Self::Faction),
            "location" => Some(Self::Location),
            "artifact" => Some(Self::Artifact),
            "ritual" => Some(Self::Ritual),
            "taboo" => Some(Self::Taboo),
            "chronicle" => Some(Self::Chronicle),
            "culture" => Some(Self::Culture),
            "belief" => Some(Self::Belief),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoreEdgeKind {
    Caused,
    Opposes,
    DerivedFrom,
    Forbids,
    RequiresItem,
    LocatedIn,
    OccurredDuring,
    /// Models unreliable narrators: a faction/NPC belief points to the true canonical node it distorts.
    BelievesDistortionOf,
    /// Connects a readable chronicle/carving/song to a silent lore trigger or ritual it hints at.
    Foreshadows,
}

impl LoreEdgeKind {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "caused" => Some(Self::Caused),
            "opposes" => Some(Self::Opposes),
            "derived_from" => Some(Self::DerivedFrom),
            "forbids" => Some(Self::Forbids),
            "requires_item" => Some(Self::RequiresItem),
            "located_in" => Some(Self::LocatedIn),
            "occurred_during" => Some(Self::OccurredDuring),
            "believes_distortion_of" => Some(Self::BelievesDistortionOf),
            "foreshadows" => Some(Self::Foreshadows),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoreNode {
    pub id: String,
    pub title: String,
    pub kind: LoreNodeKind,
    pub summary: String,
    /// Optional diegetic text fragment the player reads when discovering this lore.
    pub excerpt: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct LoreEdge {
    pub from: String,
    pub to: String,
    pub kind: LoreEdgeKind,
    pub note: String,
}

#[derive(Debug, Clone, Default)]
pub struct LoreGraph {
    pub nodes: BTreeMap<String, LoreNode>,
    pub edges: Vec<LoreEdge>,
    pub discovered: BTreeSet<String>,
}

impl LoreGraph {
    pub fn contains_node(&self, id: &str) -> bool {
        self.nodes.contains_key(id)
    }

    pub fn is_discovered(&self, id: &str) -> bool {
        self.discovered.contains(id)
    }

    /// Marks a lore node discovered; returns `true` if newly discovered.
    pub fn discover(&mut self, id: &str) -> bool {
        if self.nodes.contains_key(id) {
            self.discovered.insert(id.to_string())
        } else {
            false
        }
    }

    /// Returns all outgoing edges from `node_id`.
    pub fn outgoing<'a>(&'a self, node_id: &str) -> Vec<&'a LoreEdge> {
        self.edges.iter().filter(|e| e.from == node_id).collect()
    }

    /// Returns all lore node IDs that foreshadow a given target lore/ritual/taboo node.
    pub fn foreshadowing_sources(&self, target_id: &str) -> Vec<&str> {
        self.edges
            .iter()
            .filter(|e| e.to == target_id && e.kind == LoreEdgeKind::Foreshadows)
            .map(|e| e.from.as_str())
            .collect()
    }

    /// Returns true if the player has discovered at least one lore node directly
    /// foreshadowing `target_lore_id` (or `target_lore_id` itself).
    pub fn player_has_clue_for(&self, target_lore_id: &str) -> bool {
        if self.discovered.contains(target_lore_id) {
            return true;
        }
        self.foreshadowing_sources(target_lore_id)
            .into_iter()
            .any(|src| self.discovered.contains(src))
    }

    /// If `belief_id` is an unreliable narrator belief, returns the canonical node it distorts.
    pub fn distorted_truth_of(&self, belief_id: &str) -> Option<&LoreNode> {
        let target_id = self.edges.iter().find_map(|e| {
            if e.from == belief_id && e.kind == LoreEdgeKind::BelievesDistortionOf {
                Some(e.to.as_str())
            } else {
                None
            }
        })?;
        self.nodes.get(target_id)
    }
}
