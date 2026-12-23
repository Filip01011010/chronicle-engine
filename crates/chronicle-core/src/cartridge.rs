//! JSON World Cartridge Loader & Deterministic Save/Load Serializer.

use std::collections::{BTreeMap, BTreeSet};

use chronicle_json::{parse, JsonValue};

use crate::dialogue::{DialogueNode, DialogueOption, DialogueTree};
use crate::engine::{ChronicleEngine, WorldCartridge};
use crate::lore::{LoreEdge, LoreEdgeKind, LoreGraph, LoreNode, LoreNodeKind};
use crate::manifest::{FactionDef, LocationDef, SocialAxisDef, VarValue, WorldManifest, WorldVarDef};
use crate::silent_triggers::{ActionEvent, PatternStep, SilentLoreTrigger};
use crate::social::{Npc, NpcActionReaction, NpcRelation, NpcRelationKind, SocialGraph};
use crate::storylet::{
    Condition, Effect, PlotTwist, QuestState, Storylet, StoryletChoice, StoryletKind,
};
use crate::world_state::{
    FactionSocialDelta, WorldMutation, WorldRippleRule, WorldStateGraph, WorldThreshold,
};

pub fn load_cartridge_from_json(json_str: &str) -> Result<WorldCartridge, String> {
    let root = parse(json_str).map_err(|e| format!("Failed to parse cartridge JSON: {}", e))?;

    let manifest = parse_manifest(req_obj(&root, "manifest")?)?;
    let lore = parse_lore(req_obj(&root, "lore")?)?;
    let world_state = parse_world_state(req_obj(&root, "world_state")?, &manifest)?;
    let social = parse_social(req_obj(&root, "social")?)?;

    let silent_triggers = match root.get("silent_triggers") {
        Some(v) => parse_array(v, "silent_triggers")?
            .iter()
            .map(parse_silent_trigger)
            .collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };

    let storylets = match root.get("storylets") {
        Some(v) => parse_array(v, "storylets")?
            .iter()
            .map(parse_storylet)
            .collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };

    let plot_twists = match root.get("plot_twists") {
        Some(v) => parse_array(v, "plot_twists")?
            .iter()
            .map(parse_plot_twist)
            .collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };

    let mut dialogues = BTreeMap::new();
    if let Some(v) = root.get("dialogues") {
        for item in parse_array(v, "dialogues")? {
            let tree = parse_dialogue_tree(item)?;
            dialogues.insert(tree.id.clone(), tree);
        }
    }

    Ok(WorldCartridge {
        manifest,
        lore,
        world_state,
        social,
        silent_triggers,
        storylets,
        plot_twists,
        dialogues,
    })
}

/// Serializes the mutable runtime state of `ChronicleEngine` to compact JSON for Android auto-saves.
pub fn save_engine_state_json(engine: &ChronicleEngine) -> String {
    let mut root = BTreeMap::new();
    root.insert("world_id".into(), JsonValue::String(engine.manifest.world_id.clone()));
    root.insert("day".into(), JsonValue::Number(engine.day as f64));
    root.insert(
        "time_slot_index".into(),
        JsonValue::Number(engine.time_slot_index as f64),
    );
    root.insert(
        "current_location".into(),
        JsonValue::String(engine.current_location.clone()),
    );
    root.insert(
        "inventory".into(),
        JsonValue::Array(
            engine
                .inventory
                .iter()
                .map(|s| JsonValue::String(s.clone()))
                .collect(),
        ),
    );
    root.insert(
        "discovered_lore".into(),
        JsonValue::Array(
            engine
                .lore
                .discovered
                .iter()
                .map(|s| JsonValue::String(s.clone()))
                .collect(),
        ),
    );
    root.insert(
        "completed_storylets".into(),
        JsonValue::Array(
            engine
                .completed_storylets
                .iter()
                .map(|s| JsonValue::String(s.clone()))
                .collect(),
        ),
    );
    root.insert(
        "fired_silent_triggers".into(),
        JsonValue::Array(
            engine
                .fired_silent_triggers
                .iter()
                .map(|s| JsonValue::String(s.clone()))
                .collect(),
        ),
    );
    root.insert(
        "triggered_twists".into(),
        JsonValue::Array(
            engine
                .triggered_twists
                .iter()
                .map(|s| JsonValue::String(s.clone()))
                .collect(),
        ),
    );

    let mut vars_obj = BTreeMap::new();
    for (k, v) in &engine.world_state.vars {
        vars_obj.insert(k.clone(), var_to_json(v));
    }
    root.insert("world_vars".into(), JsonValue::Object(vars_obj));

    let mut quests_obj = BTreeMap::new();
    for (k, v) in &engine.quests {
        quests_obj.insert(k.clone(), JsonValue::String(v.as_str().to_string()));
    }
    root.insert("quests".into(), JsonValue::Object(quests_obj));

    let mut npc_stats_obj = BTreeMap::new();
    for (npc_id, npc) in &engine.social.npcs {
        let mut st = BTreeMap::new();
        for (axis, val) in &npc.stats {
            st.insert(axis.clone(), JsonValue::Number(*val as f64));
        }
        npc_stats_obj.insert(npc_id.clone(), JsonValue::Object(st));
    }
    root.insert("npc_stats".into(), JsonValue::Object(npc_stats_obj));

    let history_arr: Vec<JsonValue> = engine
        .action_history
        .iter()
        .map(|ev| {
            let mut m = BTreeMap::new();
            m.insert("verb".into(), JsonValue::String(ev.verb.clone()));
            if let Some(ref t) = ev.target {
                m.insert("target".into(), JsonValue::String(t.clone()));
            }
            if let Some(ref i) = ev.item {
                m.insert("item".into(), JsonValue::String(i.clone()));
            }
            m.insert("location".into(), JsonValue::String(ev.location.clone()));
            m.insert("time_slot".into(), JsonValue::String(ev.time_slot.clone()));
            m.insert("day".into(), JsonValue::Number(ev.day as f64));
            JsonValue::Object(m)
        })
        .collect();
    root.insert("action_history".into(), JsonValue::Array(history_arr));

    root.insert(
        "journal".into(),
        JsonValue::Array(
            engine
                .journal
                .iter()
                .map(|j| JsonValue::String(j.clone()))
                .collect(),
        ),
    );

    JsonValue::Object(root).to_json_pretty()
}

/// Restores mutable runtime state into an already-loaded `ChronicleEngine`.
pub fn load_engine_state_json(engine: &mut ChronicleEngine, save_json: &str) -> Result<(), String> {
    let root = parse(save_json).map_err(|e| format!("Failed to parse save JSON: {}", e))?;
    let saved_world = req_str(&root, "world_id")?;
    if saved_world != engine.manifest.world_id {
        return Err(format!(
            "Save world '{}' does not match loaded world '{}'",
            saved_world, engine.manifest.world_id
        ));
    }

    engine.day = req_u32(&root, "day")?;
    engine.time_slot_index = req_u32(&root, "time_slot_index")? as usize;
    engine.current_location = req_str(&root, "current_location")?.to_string();
    engine.inventory = opt_str_set(&root, "inventory")?;
    engine.lore.discovered = opt_str_set(&root, "discovered_lore")?;
    engine.completed_storylets = opt_str_set(&root, "completed_storylets")?;
    engine.fired_silent_triggers = opt_str_set(&root, "fired_silent_triggers")?;
    engine.triggered_twists = opt_str_set(&root, "triggered_twists")?;

    if let Some(vars) = root.get("world_vars").and_then(JsonValue::as_object) {
        for (k, v) in vars {
            engine.world_state.vars.insert(k.clone(), json_to_var(v)?);
        }
    }

    if let Some(quests) = root.get("quests").and_then(JsonValue::as_object) {
        engine.quests.clear();
        for (k, v) in quests {
            let s = v.as_str().ok_or("quest state must be string")?;
            let state = QuestState::from_str(s)
                .ok_or_else(|| format!("invalid quest state '{}'", s))?;
            engine.quests.insert(k.clone(), state);
        }
    }

    if let Some(npc_stats) = root.get("npc_stats").and_then(JsonValue::as_object) {
        for (npc_id, stats_val) in npc_stats {
            if let Some(npc) = engine.social.npcs.get_mut(npc_id) {
                if let Some(map) = stats_val.as_object() {
                    for (axis, val) in map {
                        if let Some(num) = val.as_i32() {
                            npc.stats.insert(axis.clone(), num);
                        }
                    }
                }
            }
        }
    }

    if let Some(hist) = root.get("action_history").and_then(JsonValue::as_array) {
        engine.action_history.clear();
        for ev in hist {
            engine.action_history.push(ActionEvent {
                verb: req_str(ev, "verb")?.to_string(),
                target: opt_str(ev, "target").map(String::from),
                item: opt_str(ev, "item").map(String::from),
                location: req_str(ev, "location")?.to_string(),
                time_slot: req_str(ev, "time_slot")?.to_string(),
                day: req_u32(ev, "day")?,
            });
        }
    }

    if let Some(j) = root.get("journal").and_then(JsonValue::as_array) {
        engine.journal = j
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();
    }

    Ok(())
}

// --- Parsing helpers ---

fn parse_manifest(obj: &JsonValue) -> Result<WorldManifest, String> {
    let mut social_axes = BTreeMap::new();
    for item in parse_array(req_field(obj, "social_axes")?, "social_axes")? {
        let def = SocialAxisDef {
            id: req_str(item, "id")?.to_string(),
            label: req_str(item, "label")?.to_string(),
            min: req_i32(item, "min")?,
            max: req_i32(item, "max")?,
            default: req_i32(item, "default")?,
        };
        social_axes.insert(def.id.clone(), def);
    }

    let mut world_vars = BTreeMap::new();
    for item in parse_array(req_field(obj, "world_vars")?, "world_vars")? {
        let def = WorldVarDef {
            id: req_str(item, "id")?.to_string(),
            label: req_str(item, "label")?.to_string(),
            initial: json_to_var(req_field(item, "initial")?)?,
        };
        world_vars.insert(def.id.clone(), def);
    }

    let mut locations = BTreeMap::new();
    for item in parse_array(req_field(obj, "locations")?, "locations")? {
        let def = LocationDef {
            id: req_str(item, "id")?.to_string(),
            name: req_str(item, "name")?.to_string(),
            description: req_str(item, "description")?.to_string(),
            connected_to: opt_str_vec(item, "connected_to")?,
            lore_clues: opt_str_vec(item, "lore_clues")?,
        };
        locations.insert(def.id.clone(), def);
    }

    let mut factions = BTreeMap::new();
    for item in parse_array(req_field(obj, "factions")?, "factions")? {
        let def = FactionDef {
            id: req_str(item, "id")?.to_string(),
            name: req_str(item, "name")?.to_string(),
            ethos: req_str(item, "ethos")?.to_string(),
        };
        factions.insert(def.id.clone(), def);
    }

    Ok(WorldManifest {
        world_id: req_str(obj, "world_id")?.to_string(),
        title: req_str(obj, "title")?.to_string(),
        subtitle: req_str(obj, "subtitle")?.to_string(),
        era: req_str(obj, "era")?.to_string(),
        enabled_modules: opt_str_vec(obj, "enabled_modules")?,
        starting_location: req_str(obj, "starting_location")?.to_string(),
        starting_items: opt_str_vec(obj, "starting_items")?,
        time_slots: opt_str_vec(obj, "time_slots")?,
        social_axes,
        world_vars,
        locations,
        factions,
        action_verbs: opt_str_vec(obj, "action_verbs")?,
        max_rumor_hops: opt_u32(obj, "max_rumor_hops").unwrap_or(2) as u8,
        rumor_hop_decay: obj
            .get("rumor_hop_decay")
            .and_then(JsonValue::as_f64)
            .unwrap_or(0.65) as f32,
    })
}

fn parse_lore(obj: &JsonValue) -> Result<LoreGraph, String> {
    let mut nodes = BTreeMap::new();
    for item in parse_array(req_field(obj, "nodes")?, "lore.nodes")? {
        let kind_str = req_str(item, "kind")?;
        let kind = LoreNodeKind::from_str(kind_str)
            .ok_or_else(|| format!("Invalid lore node kind '{}'", kind_str))?;
        let node = LoreNode {
            id: req_str(item, "id")?.to_string(),
            title: req_str(item, "title")?.to_string(),
            kind,
            summary: req_str(item, "summary")?.to_string(),
            excerpt: opt_str(item, "excerpt").unwrap_or("").to_string(),
            tags: opt_str_vec(item, "tags")?,
        };
        nodes.insert(node.id.clone(), node);
    }

    let mut edges = Vec::new();
    for item in parse_array(req_field(obj, "edges")?, "lore.edges")? {
        let kind_str = req_str(item, "kind")?;
        let kind = LoreEdgeKind::from_str(kind_str)
            .ok_or_else(|| format!("Invalid lore edge kind '{}'", kind_str))?;
        edges.push(LoreEdge {
            from: req_str(item, "from")?.to_string(),
            to: req_str(item, "to")?.to_string(),
            kind,
            note: opt_str(item, "note").unwrap_or("").to_string(),
        });
    }

    let discovered = opt_str_set(obj, "initially_discovered")?;
    Ok(LoreGraph {
        nodes,
        edges,
        discovered,
    })
}

fn parse_world_state(obj: &JsonValue, manifest: &WorldManifest) -> Result<WorldStateGraph, String> {
    let mut vars = BTreeMap::new();
    for (id, def) in &manifest.world_vars {
        vars.insert(id.clone(), def.initial.clone());
    }

    let mut ripple_rules = Vec::new();
    if let Some(rules) = obj.get("ripple_rules") {
        for item in parse_array(rules, "world_state.ripple_rules")? {
            let when = parse_threshold(req_obj(item, "when")?)?;
            let mutations = match item.get("mutations") {
                Some(m) => parse_array(m, "mutations")?
                    .iter()
                    .map(parse_world_mutation)
                    .collect::<Result<Vec<_>, _>>()?,
                None => Vec::new(),
            };
            let faction_social_effects = match item.get("faction_social_effects") {
                Some(f) => parse_array(f, "faction_social_effects")?
                    .iter()
                    .map(|e| {
                        Ok(FactionSocialDelta {
                            faction_id: req_str(e, "faction_id")?.to_string(),
                            axis: req_str(e, "axis")?.to_string(),
                            delta: req_i32(e, "delta")?,
                            reason: req_str(e, "reason")?.to_string(),
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?,
                None => Vec::new(),
            };

            ripple_rules.push(WorldRippleRule {
                id: req_str(item, "id")?.to_string(),
                description: req_str(item, "description")?.to_string(),
                when,
                delay_days: opt_u32(item, "delay_days").unwrap_or(0),
                one_shot: opt_bool(item, "one_shot").unwrap_or(true),
                mutations,
                faction_social_effects,
            });
        }
    }

    Ok(WorldStateGraph {
        vars,
        ripple_rules,
        fired_rules: BTreeSet::new(),
        pending_ripples: Vec::new(),
    })
}

fn parse_social(obj: &JsonValue) -> Result<SocialGraph, String> {
    let mut npcs = BTreeMap::new();
    for item in parse_array(req_field(obj, "npcs")?, "social.npcs")? {
        let mut stats = BTreeMap::new();
        if let Some(st_obj) = item.get("initial_stats").and_then(JsonValue::as_object) {
            for (k, v) in st_obj {
                let n = v
                    .as_i32()
                    .ok_or_else(|| format!("NPC stat '{}' must be integer", k))?;
                stats.insert(k.clone(), n);
            }
        }
        let action_reactions = match item.get("action_reactions") {
            Some(arr) => parse_array(arr, "action_reactions")?
                .iter()
                .map(|r| {
                    Ok(NpcActionReaction {
                        verb: req_str(r, "verb")?.to_string(),
                        item_filter: opt_str(r, "item_filter").map(String::from),
                        location_filter: opt_str(r, "location_filter").map(String::from),
                        must_be_present: opt_bool(r, "must_be_present").unwrap_or(true),
                        axis: req_str(r, "axis")?.to_string(),
                        delta: req_i32(r, "delta")?,
                        memory_note: req_str(r, "memory_note")?.to_string(),
                    })
                })
                .collect::<Result<Vec<_>, String>>()?,
            None => Vec::new(),
        };

        let mut schedule = BTreeMap::new();
        if let Some(sched_obj) = item.get("schedule").and_then(JsonValue::as_object) {
            for (slot, loc_val) in sched_obj {
                let loc = loc_val
                    .as_str()
                    .ok_or_else(|| format!("NPC schedule slot '{}' must be location string", slot))?;
                schedule.insert(slot.clone(), loc.to_string());
            }
        }

        let npc = Npc {
            id: req_str(item, "id")?.to_string(),
            name: req_str(item, "name")?.to_string(),
            role: req_str(item, "role")?.to_string(),
            faction_id: req_str(item, "faction_id")?.to_string(),
            location_id: req_str(item, "location_id")?.to_string(),
            schedule,
            bio: req_str(item, "bio")?.to_string(),
            stats,
            belief_lore_id: opt_str(item, "belief_lore_id").map(String::from),
            action_reactions,
            memories: Vec::new(),
        };
        npcs.insert(npc.id.clone(), npc);
    }

    let mut relations = Vec::new();
    if let Some(rels) = obj.get("relations") {
        for item in parse_array(rels, "social.relations")? {
            let kind_str = req_str(item, "kind")?;
            let kind = NpcRelationKind::from_str(kind_str)
                .ok_or_else(|| format!("Invalid NPC relation kind '{}'", kind_str))?;
            let hidden = opt_bool(item, "hidden").unwrap_or(false);
            relations.push(NpcRelation {
                from_npc: req_str(item, "from_npc")?.to_string(),
                to_npc: req_str(item, "to_npc")?.to_string(),
                kind,
                ripple_weight: item
                    .get("ripple_weight")
                    .and_then(JsonValue::as_f64)
                    .unwrap_or(0.5) as f32,
                delay_days: opt_u32(item, "delay_days").unwrap_or(1),
                hidden,
                revealed: !hidden,
            });
        }
    }

    Ok(SocialGraph {
        npcs,
        relations,
        pending_rumors: Vec::new(),
    })
}

fn parse_silent_trigger(item: &JsonValue) -> Result<SilentLoreTrigger, String> {
    let steps = parse_array(req_field(item, "steps")?, "silent_trigger.steps")?
        .iter()
        .map(|s| {
            Ok(PatternStep {
                verb: req_str(s, "verb")?.to_string(),
                target: opt_str(s, "target").map(String::from),
                item: opt_str(s, "item").map(String::from),
                location: opt_str(s, "location").map(String::from),
                time_slot: opt_str(s, "time_slot").map(String::from),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let extra_condition = match item.get("extra_condition") {
        Some(c) if !matches!(c, JsonValue::Null) => Some(parse_condition(c)?),
        _ => None,
    };

    let effects = parse_array(req_field(item, "effects")?, "silent_trigger.effects")?
        .iter()
        .map(parse_effect)
        .collect::<Result<Vec<_>, _>>()?;

    Ok(SilentLoreTrigger {
        id: req_str(item, "id")?.to_string(),
        title: req_str(item, "title")?.to_string(),
        lore_node_id: req_str(item, "lore_node_id")?.to_string(),
        ordered: opt_bool(item, "ordered").unwrap_or(false),
        steps,
        extra_condition,
        intentional_narration: req_str(item, "intentional_narration")?.to_string(),
        accidental_narration: req_str(item, "accidental_narration")?.to_string(),
        effects,
    })
}

fn parse_storylet(item: &JsonValue) -> Result<Storylet, String> {
    let kind_str = req_str(item, "kind")?;
    let kind = StoryletKind::from_str(kind_str)
        .ok_or_else(|| format!("Invalid storylet kind '{}'", kind_str))?;

    let choices = parse_array(req_field(item, "choices")?, "storylet.choices")?
        .iter()
        .map(|c| {
            let condition = match c.get("condition") {
                Some(cond) if !matches!(cond, JsonValue::Null) => Some(parse_condition(cond)?),
                _ => None,
            };
            let effects = parse_array(req_field(c, "effects")?, "choice.effects")?
                .iter()
                .map(parse_effect)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(StoryletChoice {
                id: req_str(c, "id")?.to_string(),
                label: req_str(c, "label")?.to_string(),
                condition,
                outcome_text: req_str(c, "outcome_text")?.to_string(),
                effects,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    Ok(Storylet {
        id: req_str(item, "id")?.to_string(),
        title: req_str(item, "title")?.to_string(),
        kind,
        npc_id: opt_str(item, "npc_id").map(String::from),
        location_id: opt_str(item, "location_id").map(String::from),
        priority: opt_i32(item, "priority").unwrap_or(0),
        repeatable: opt_bool(item, "repeatable").unwrap_or(false),
        prompt: req_str(item, "prompt")?.to_string(),
        condition: parse_condition(req_obj(item, "condition")?)?,
        choices,
    })
}

fn parse_plot_twist(item: &JsonValue) -> Result<PlotTwist, String> {
    let effects = parse_array(req_field(item, "effects")?, "plot_twist.effects")?
        .iter()
        .map(parse_effect)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PlotTwist {
        id: req_str(item, "id")?.to_string(),
        title: req_str(item, "title")?.to_string(),
        secret_from_npc: req_str(item, "secret_from_npc")?.to_string(),
        secret_to_npc: req_str(item, "secret_to_npc")?.to_string(),
        condition: parse_condition(req_obj(item, "condition")?)?,
        reveal_narration: req_str(item, "reveal_narration")?.to_string(),
        effects,
    })
}

fn parse_dialogue_tree(item: &JsonValue) -> Result<DialogueTree, String> {
    let condition = match item.get("condition") {
        Some(c) if !matches!(c, JsonValue::Null) => Some(parse_condition(c)?),
        _ => None,
    };
    let mut nodes = BTreeMap::new();
    for n in parse_array(req_field(item, "nodes")?, "dialogue.nodes")? {
        let mut options = Vec::new();
        for o in parse_array(req_field(n, "options")?, "dialogue.node.options")? {
            let opt_cond = match o.get("condition") {
                Some(c) if !matches!(c, JsonValue::Null) => Some(parse_condition(c)?),
                _ => None,
            };
            let effects = match o.get("effects") {
                Some(e) => parse_array(e, "dialogue.option.effects")?
                    .iter()
                    .map(parse_effect)
                    .collect::<Result<Vec<_>, _>>()?,
                None => Vec::new(),
            };
            options.push(DialogueOption {
                id: req_str(o, "id")?.to_string(),
                label: req_str(o, "label")?.to_string(),
                condition: opt_cond,
                next_node: opt_str(o, "next_node").map(String::from),
                effects,
            });
        }
        let node = DialogueNode {
            id: req_str(n, "id")?.to_string(),
            speaker_npc: req_str(n, "speaker_npc")?.to_string(),
            text: req_str(n, "text")?.to_string(),
            options,
        };
        nodes.insert(node.id.clone(), node);
    }

    Ok(DialogueTree {
        id: req_str(item, "id")?.to_string(),
        title: req_str(item, "title")?.to_string(),
        npc_id: req_str(item, "npc_id")?.to_string(),
        entry_node: req_str(item, "entry_node")?.to_string(),
        condition,
        nodes,
    })
}

fn parse_condition(obj: &JsonValue) -> Result<Condition, String> {
    let ty = req_str(obj, "type")?;
    match ty {
        "all" => Ok(Condition::All(
            parse_array(req_field(obj, "conditions")?, "all.conditions")?
                .iter()
                .map(parse_condition)
                .collect::<Result<Vec<_>, _>>()?,
        )),
        "any" => Ok(Condition::Any(
            parse_array(req_field(obj, "conditions")?, "any.conditions")?
                .iter()
                .map(parse_condition)
                .collect::<Result<Vec<_>, _>>()?,
        )),
        "not" => Ok(Condition::Not(Box::new(parse_condition(req_obj(
            obj,
            "condition",
        )?)?))),
        "npc_stat_gte" => Ok(Condition::NpcStatAtLeast {
            npc: req_str(obj, "npc")?.to_string(),
            axis: req_str(obj, "axis")?.to_string(),
            value: req_i32(obj, "value")?,
        }),
        "npc_stat_lte" => Ok(Condition::NpcStatAtMost {
            npc: req_str(obj, "npc")?.to_string(),
            axis: req_str(obj, "axis")?.to_string(),
            value: req_i32(obj, "value")?,
        }),
        "world_var_gte" => Ok(Condition::WorldVarGte {
            var: req_str(obj, "var")?.to_string(),
            value: req_i32(obj, "value")?,
        }),
        "world_var_lte" => Ok(Condition::WorldVarLte {
            var: req_str(obj, "var")?.to_string(),
            value: req_i32(obj, "value")?,
        }),
        "world_var_eq" => Ok(Condition::WorldVarEq {
            var: req_str(obj, "var")?.to_string(),
            value: json_to_var(req_field(obj, "value")?)?,
        }),
        "lore_discovered" => Ok(Condition::LoreDiscovered(req_str(obj, "lore_id")?.to_string())),
        "quest_is" => {
            let st = req_str(obj, "state")?;
            let state = QuestState::from_str(st)
                .ok_or_else(|| format!("Invalid quest state '{}'", st))?;
            Ok(Condition::QuestIs {
                quest: req_str(obj, "quest")?.to_string(),
                state,
            })
        }
        "secret_revealed" => Ok(Condition::SecretRevealed {
            from_npc: req_str(obj, "from_npc")?.to_string(),
            to_npc: req_str(obj, "to_npc")?.to_string(),
        }),
        "has_item" => Ok(Condition::HasItem(req_str(obj, "item")?.to_string())),
        "at_location" => Ok(Condition::AtLocation(req_str(obj, "location")?.to_string())),
        "day_gte" => Ok(Condition::DayAtLeast(req_u32(obj, "day")?)),
        other => Err(format!("Unknown condition type '{}'", other)),
    }
}

fn parse_effect(obj: &JsonValue) -> Result<Effect, String> {
    let ty = req_str(obj, "type")?;
    match ty {
        "set_world_var" => Ok(Effect::SetWorldVar {
            var: req_str(obj, "var")?.to_string(),
            value: json_to_var(req_field(obj, "value")?)?,
        }),
        "add_world_var_int" => Ok(Effect::AddWorldVarInt {
            var: req_str(obj, "var")?.to_string(),
            delta: req_i32(obj, "delta")?,
        }),
        "change_npc_stat" => Ok(Effect::ChangeNpcStat {
            npc: req_str(obj, "npc")?.to_string(),
            axis: req_str(obj, "axis")?.to_string(),
            delta: req_i32(obj, "delta")?,
            reason: req_str(obj, "reason")?.to_string(),
            propagate_ripples: opt_bool(obj, "propagate_ripples").unwrap_or(true),
        }),
        "discover_lore" => Ok(Effect::DiscoverLore(req_str(obj, "lore_id")?.to_string())),
        "set_quest_state" => {
            let st = req_str(obj, "state")?;
            let state = QuestState::from_str(st)
                .ok_or_else(|| format!("Invalid quest state '{}'", st))?;
            Ok(Effect::SetQuestState {
                quest: req_str(obj, "quest")?.to_string(),
                state,
            })
        }
        "reveal_secret" => Ok(Effect::RevealSecret {
            from_npc: req_str(obj, "from_npc")?.to_string(),
            to_npc: req_str(obj, "to_npc")?.to_string(),
        }),
        "give_item" => Ok(Effect::GiveItem(req_str(obj, "item")?.to_string())),
        "remove_item" => Ok(Effect::RemoveItem(req_str(obj, "item")?.to_string())),
        "add_journal_entry" => Ok(Effect::AddJournalEntry(req_str(obj, "entry")?.to_string())),
        other => Err(format!("Unknown effect type '{}'", other)),
    }
}

fn parse_threshold(obj: &JsonValue) -> Result<WorldThreshold, String> {
    let ty = req_str(obj, "type")?;
    match ty {
        "int_gte" => Ok(WorldThreshold::IntAtLeast {
            var: req_str(obj, "var")?.to_string(),
            value: req_i32(obj, "value")?,
        }),
        "int_lte" => Ok(WorldThreshold::IntAtMost {
            var: req_str(obj, "var")?.to_string(),
            value: req_i32(obj, "value")?,
        }),
        "eq" => Ok(WorldThreshold::Equals {
            var: req_str(obj, "var")?.to_string(),
            value: json_to_var(req_field(obj, "value")?)?,
        }),
        other => Err(format!("Unknown threshold type '{}'", other)),
    }
}

fn parse_world_mutation(obj: &JsonValue) -> Result<WorldMutation, String> {
    let ty = req_str(obj, "type")?;
    match ty {
        "set" => Ok(WorldMutation::Set {
            var: req_str(obj, "var")?.to_string(),
            value: json_to_var(req_field(obj, "value")?)?,
        }),
        "add_int" => Ok(WorldMutation::AddInt {
            var: req_str(obj, "var")?.to_string(),
            delta: req_i32(obj, "delta")?,
        }),
        other => Err(format!("Unknown world mutation type '{}'", other)),
    }
}

fn json_to_var(v: &JsonValue) -> Result<VarValue, String> {
    match v {
        JsonValue::Bool(b) => Ok(VarValue::Bool(*b)),
        JsonValue::Number(n) => Ok(VarValue::Int(*n as i32)),
        JsonValue::String(s) => Ok(VarValue::Text(s.clone())),
        _ => Err("World variable must be bool, int, or string".to_string()),
    }
}

fn var_to_json(v: &VarValue) -> JsonValue {
    match v {
        VarValue::Bool(b) => JsonValue::Bool(*b),
        VarValue::Int(n) => JsonValue::Number(*n as f64),
        VarValue::Text(s) => JsonValue::String(s.clone()),
    }
}

fn req_field<'a>(obj: &'a JsonValue, key: &str) -> Result<&'a JsonValue, String> {
    obj.get(key)
        .ok_or_else(|| format!("Missing required field '{}'", key))
}

fn req_obj<'a>(obj: &'a JsonValue, key: &str) -> Result<&'a JsonValue, String> {
    let v = req_field(obj, key)?;
    if v.as_object().is_some() {
        Ok(v)
    } else {
        Err(format!("Field '{}' must be an object", key))
    }
}

fn req_str<'a>(obj: &'a JsonValue, key: &str) -> Result<&'a str, String> {
    req_field(obj, key)?
        .as_str()
        .ok_or_else(|| format!("Field '{}' must be a string", key))
}

fn opt_str<'a>(obj: &'a JsonValue, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(JsonValue::as_str)
}

fn req_i32(obj: &JsonValue, key: &str) -> Result<i32, String> {
    req_field(obj, key)?
        .as_i32()
        .ok_or_else(|| format!("Field '{}' must be an integer", key))
}

fn opt_i32(obj: &JsonValue, key: &str) -> Option<i32> {
    obj.get(key).and_then(JsonValue::as_i32)
}

fn req_u32(obj: &JsonValue, key: &str) -> Result<u32, String> {
    let n = req_i32(obj, key)?;
    u32::try_from(n).map_err(|_| format!("Field '{}' must be non-negative", key))
}

fn opt_u32(obj: &JsonValue, key: &str) -> Option<u32> {
    opt_i32(obj, key).and_then(|n| u32::try_from(n).ok())
}

fn opt_bool(obj: &JsonValue, key: &str) -> Option<bool> {
    obj.get(key).and_then(JsonValue::as_bool)
}

fn parse_array<'a>(v: &'a JsonValue, name: &str) -> Result<&'a [JsonValue], String> {
    v.as_array()
        .ok_or_else(|| format!("Field '{}' must be an array", name))
}

fn opt_str_vec(obj: &JsonValue, key: &str) -> Result<Vec<String>, String> {
    let Some(v) = obj.get(key) else {
        return Ok(Vec::new());
    };
    let arr = parse_array(v, key)?;
    arr.iter()
        .map(|item| {
            item.as_str()
                .map(String::from)
                .ok_or_else(|| format!("Elements of '{}' must be strings", key))
        })
        .collect()
}

fn opt_str_set(obj: &JsonValue, key: &str) -> Result<BTreeSet<String>, String> {
    Ok(opt_str_vec(obj, key)?.into_iter().collect())
}
