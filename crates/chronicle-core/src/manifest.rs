//! World Schema Manifest: defines a game world's theme-specific axes,
//! world variables, locations, factions, verbs, and enabled mechanics modules.
//!
//! Because all of these are data-driven rather than hardcoded in `chronicle-core`,
//! wildly different games (e.g., 1180 BCE Bronze Age diplomacy vs. 1998 Arctic
//! shortwave radio mystery) run on the exact same compiled engine.

use std::collections::BTreeMap;

/// Typed scalar value used for Live World-State variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarValue {
    Int(i32),
    Bool(bool),
    Text(String),
}

impl VarValue {
    pub fn as_int(&self) -> Option<i32> {
        match self {
            VarValue::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            VarValue::Bool(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            VarValue::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Custom social relationship axis declared by a World Cartridge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocialAxisDef {
    pub id: String,
    pub label: String,
    pub min: i32,
    pub max: i32,
    pub default: i32,
}

impl SocialAxisDef {
    pub fn clamp(&self, value: i32) -> i32 {
        value.clamp(self.min, self.max)
    }
}

/// World-level variable declaration (e.g., `grain_supply`, `geomagnetic_storm`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldVarDef {
    pub id: String,
    pub label: String,
    pub initial: VarValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocationDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub connected_to: Vec<String>,
    pub lore_clues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactionDef {
    pub id: String,
    pub name: String,
    pub ethos: String,
}

/// Top-level World Schema Manifest loaded from each cartridge.
#[derive(Debug, Clone)]
pub struct WorldManifest {
    pub world_id: String,
    pub title: String,
    pub subtitle: String,
    pub era: String,
    pub enabled_modules: Vec<String>,
    pub starting_location: String,
    pub starting_items: Vec<String>,
    pub time_slots: Vec<String>,
    pub social_axes: BTreeMap<String, SocialAxisDef>,
    pub world_vars: BTreeMap<String, WorldVarDef>,
    pub locations: BTreeMap<String, LocationDef>,
    pub factions: BTreeMap<String, FactionDef>,
    pub action_verbs: Vec<String>,
    /// Maximum multi-hop depth for NPC-to-NPC rumor cascades (default: 2).
    pub max_rumor_hops: u8,
    /// Attenuation multiplier applied at each additional rumor hop (default: 0.65).
    pub rumor_hop_decay: f32,
}

impl WorldManifest {
    pub fn has_axis(&self, axis_id: &str) -> bool {
        self.social_axes.contains_key(axis_id)
    }

    pub fn has_world_var(&self, var_id: &str) -> bool {
        self.world_vars.contains_key(var_id)
    }

    pub fn has_location(&self, loc_id: &str) -> bool {
        self.locations.contains_key(loc_id)
    }

    pub fn has_faction(&self, faction_id: &str) -> bool {
        self.factions.contains_key(faction_id)
    }

    pub fn has_verb(&self, verb: &str) -> bool {
        self.action_verbs.iter().any(|v| v == verb)
    }
}
