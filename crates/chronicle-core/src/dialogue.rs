//! Branching Dialogue Graph system integrated with all 5 layers of `chronicle-core`.
//!
//! Dialogue nodes and responses can inspect multi-axis NPC stats, discovered lore,
//! world-state variables, and revealed secrets — and choices can emit graph
//! mutations and multi-hop social ripples directly from conversation.

use std::collections::BTreeMap;

use crate::storylet::{Condition, Effect};

#[derive(Debug, Clone)]
pub struct DialogueOption {
    pub id: String,
    pub label: String,
    pub condition: Option<Condition>,
    /// Target node ID within the same `DialogueTree`, or `None` to close dialogue.
    pub next_node: Option<String>,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone)]
pub struct DialogueNode {
    pub id: String,
    pub speaker_npc: String,
    pub text: String,
    pub options: Vec<DialogueOption>,
}

#[derive(Debug, Clone)]
pub struct DialogueTree {
    pub id: String,
    pub title: String,
    pub npc_id: String,
    pub entry_node: String,
    pub condition: Option<Condition>,
    pub nodes: BTreeMap<String, DialogueNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveDialogue {
    pub tree_id: String,
    pub current_node_id: String,
}
