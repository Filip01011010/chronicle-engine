//! Layer 5: Storylet & Narrative Director (Compound Conditions, Quests & Plot Twists).
//!
//! Replaces brittle linear quest scripts with graph-evaluated Storylets and
//! Dormant Plot Twists whose secret edges exist in the graph from Day 1.

use crate::manifest::VarValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestState {
    Locked,
    Active,
    Completed,
    Failed,
}

impl QuestState {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "locked" => Some(Self::Locked),
            "active" => Some(Self::Active),
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Locked => "locked",
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }
}

/// Composable graph predicate evaluated against ALL layers (Lore, World, Multi-Axis Social, Quests, Secrets).
#[derive(Debug, Clone)]
pub enum Condition {
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Not(Box<Condition>),
    NpcStatAtLeast { npc: String, axis: String, value: i32 },
    NpcStatAtMost { npc: String, axis: String, value: i32 },
    WorldVarGte { var: String, value: i32 },
    WorldVarLte { var: String, value: i32 },
    WorldVarEq { var: String, value: VarValue },
    LoreDiscovered(String),
    QuestIs { quest: String, state: QuestState },
    SecretRevealed { from_npc: String, to_npc: String },
    HasItem(String),
    AtLocation(String),
    DayAtLeast(u32),
}

/// Graph mutation emitted by a storylet choice, silent lore trigger, or plot twist.
#[derive(Debug, Clone)]
pub enum Effect {
    SetWorldVar { var: String, value: VarValue },
    AddWorldVarInt { var: String, delta: i32 },
    ChangeNpcStat {
        npc: String,
        axis: String,
        delta: i32,
        reason: String,
        propagate_ripples: bool,
    },
    DiscoverLore(String),
    SetQuestState { quest: String, state: QuestState },
    RevealSecret { from_npc: String, to_npc: String },
    GiveItem(String),
    RemoveItem(String),
    AddJournalEntry(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoryletKind {
    MainQuest,
    NpcSideQuest,
    WorldEvent,
    SilentQuestFollowup,
}

impl StoryletKind {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "main_quest" => Some(Self::MainQuest),
            "npc_side_quest" => Some(Self::NpcSideQuest),
            "world_event" => Some(Self::WorldEvent),
            "silent_quest_followup" => Some(Self::SilentQuestFollowup),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StoryletChoice {
    pub id: String,
    pub label: String,
    pub condition: Option<Condition>,
    pub outcome_text: String,
    pub effects: Vec<Effect>,
}

/// A dynamic quest, NPC side-arc, or world event unlocked by compound graph predicates.
#[derive(Debug, Clone)]
pub struct Storylet {
    pub id: String,
    pub title: String,
    pub kind: StoryletKind,
    pub npc_id: Option<String>,
    pub location_id: Option<String>,
    pub priority: i32,
    pub repeatable: bool,
    pub prompt: String,
    pub condition: Condition,
    pub choices: Vec<StoryletChoice>,
}

/// A dormant plot twist seeded in the world graph from Day 1.
/// When its compound condition converges, it exposes a secret edge and reshapes the world.
#[derive(Debug, Clone)]
pub struct PlotTwist {
    pub id: String,
    pub title: String,
    pub secret_from_npc: String,
    pub secret_to_npc: String,
    pub condition: Condition,
    pub reveal_narration: String,
    pub effects: Vec<Effect>,
}
