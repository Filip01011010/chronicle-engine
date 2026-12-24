//! Native Godot 4.7.2 GDExtension Bridge (`ChronicleWorldNode`) wrapping `chronicle-core`.
//!
//! Exposes both:
//! 1. Pure Rust `ChronicleBridge` (unit-testable without launching Godot), and
//! 2. Official Godot 4.7.2 C-ABI entry symbol `gdext_rust_init` (`gdext_ffi.rs`),
//!    registering `ChronicleWorldNode` directly in Godot's `ClassDB` with zero external crates.

pub mod gdext_ffi;

use std::collections::BTreeMap;

use chronicle_core::{
    load_cartridge_from_json, load_engine_state_json, save_engine_state_json, ChronicleEngine,
    StepReport,
};
use chronicle_json::JsonValue;

/// Stateful handle owned by Godot 4.7's `ChronicleWorldNode`.
pub struct ChronicleBridge {
    engine: ChronicleEngine,
}

impl ChronicleBridge {
    pub fn load_world_json(world_json: &str) -> Result<Self, String> {
        let cartridge = load_cartridge_from_json(world_json)?;
        Ok(Self {
            engine: ChronicleEngine::from_cartridge(cartridge),
        })
    }

    pub fn world_id(&self) -> &str {
        &self.engine.manifest.world_id
    }

    pub fn enabled_modules(&self) -> &[String] {
        &self.engine.manifest.enabled_modules
    }

    pub fn current_time_slot(&self) -> &str {
        self.engine.current_time_slot()
    }

    pub fn current_day(&self) -> u32 {
        self.engine.day
    }

    pub fn set_time_slot(&mut self, slot: &str) -> bool {
        self.engine.set_time_slot(slot)
    }

    pub fn move_to_json(&mut self, location_id: &str) -> Result<String, String> {
        let report = self.engine.move_to(location_id)?;
        Ok(step_report_to_json(&report))
    }

    pub fn discover_lore_json(&mut self, lore_id: &str) -> Result<String, String> {
        let report = self.engine.discover_lore(lore_id)?;
        Ok(step_report_to_json(&report))
    }

    pub fn advance_time_slot_json(&mut self) -> String {
        let report = self.engine.advance_time_slot();
        step_report_to_json(&report)
    }

    /// Returns JSON array of NPCs currently present at `location_id` for the active time slot
    /// so Godot 4.7 can spawn/move 3D character rigs according to their daily schedule.
    pub fn npcs_at_current_location_json(&self) -> String {
        let arr: Vec<JsonValue> = self
            .engine
            .npcs_at_current_location()
            .into_iter()
            .map(|npc| {
                let mut m = BTreeMap::new();
                m.insert("id".into(), JsonValue::String(npc.id.clone()));
                m.insert("name".into(), JsonValue::String(npc.name.clone()));
                m.insert("role".into(), JsonValue::String(npc.role.clone()));
                let mut stats = BTreeMap::new();
                for (k, v) in &npc.stats {
                    stats.insert(k.clone(), JsonValue::Number(*v as f64));
                }
                m.insert("stats".into(), JsonValue::Object(stats));
                JsonValue::Object(m)
            })
            .collect();
        JsonValue::Array(arr).to_json_string()
    }

    /// Returns JSON array of currently unlocked Storylets and their available choices.
    pub fn available_storylets_json(&self) -> String {
        let arr: Vec<JsonValue> = self
            .engine
            .available_storylets()
            .into_iter()
            .map(|st| {
                let mut m = BTreeMap::new();
                m.insert("id".into(), JsonValue::String(st.id.clone()));
                m.insert("title".into(), JsonValue::String(st.title.clone()));
                m.insert("prompt".into(), JsonValue::String(st.prompt.clone()));
                let choices: Vec<JsonValue> = st
                    .choices
                    .iter()
                    .filter(|c| {
                        c.condition
                            .as_ref()
                            .is_none_or(|cond| self.engine.eval_condition(cond))
                    })
                    .map(|c| {
                        let mut cm = BTreeMap::new();
                        cm.insert("id".into(), JsonValue::String(c.id.clone()));
                        cm.insert("label".into(), JsonValue::String(c.label.clone()));
                        JsonValue::Object(cm)
                    })
                    .collect();
                m.insert("choices".into(), JsonValue::Array(choices));
                JsonValue::Object(m)
            })
            .collect();
        JsonValue::Array(arr).to_json_string()
    }

    /// Called by any Godot 4.7 3D module (e.g., `ModShortwaveRadio`, `ModRitualOffering`)
    /// when the player performs a physical/systemic action. Returns JSON for UI/VFX reactions.
    pub fn emit_action_json(
        &mut self,
        verb: &str,
        target: Option<&str>,
        item: Option<&str>,
    ) -> String {
        let report = self.engine.perform_action(
            verb,
            target.map(String::from),
            item.map(String::from),
        );
        step_report_to_json(&report)
    }

    /// Starts a branching dialogue tree and returns the active node + filtered options as JSON.
    pub fn start_dialogue_json(&mut self, tree_id: &str) -> Result<String, String> {
        self.engine.start_dialogue(tree_id)?;
        Ok(self.active_dialogue_json())
    }

    /// Chooses a branching dialogue option, returning both the StepReport and next dialogue node.
    pub fn choose_dialogue_option_json(&mut self, option_id: &str) -> Result<String, String> {
        let report = self.engine.choose_dialogue_option(option_id)?;
        let mut root = BTreeMap::new();
        root.insert(
            "report".into(),
            chronicle_json::parse(&step_report_to_json(&report)).unwrap_or(JsonValue::Null),
        );
        root.insert(
            "dialogue".into(),
            chronicle_json::parse(&self.active_dialogue_json()).unwrap_or(JsonValue::Null),
        );
        Ok(JsonValue::Object(root).to_json_string())
    }

    pub fn active_dialogue_json(&self) -> String {
        let Some(node) = self.engine.current_dialogue_node() else {
            return "null".to_string();
        };
        let mut map = BTreeMap::new();
        map.insert("node_id".into(), JsonValue::String(node.id.clone()));
        map.insert("speaker_npc".into(), JsonValue::String(node.speaker_npc.clone()));
        map.insert("text".into(), JsonValue::String(node.text.clone()));
        let opts: Vec<JsonValue> = self
            .engine
            .available_dialogue_options()
            .into_iter()
            .map(|o| {
                let mut om = BTreeMap::new();
                om.insert("id".into(), JsonValue::String(o.id.clone()));
                om.insert("label".into(), JsonValue::String(o.label.clone()));
                JsonValue::Object(om)
            })
            .collect();
        map.insert("options".into(), JsonValue::Array(opts));
        JsonValue::Object(map).to_json_string()
    }

    /// Called by the Godot UI when a player picks a Storylet dialogue/choice option.
    pub fn choose_storylet_json(
        &mut self,
        storylet_id: &str,
        choice_id: &str,
    ) -> Result<String, String> {
        let report = self.engine.choose_storylet(storylet_id, choice_id)?;
        Ok(step_report_to_json(&report))
    }

    pub fn advance_day_json(&mut self) -> String {
        let report = self.engine.advance_day();
        step_report_to_json(&report)
    }

    /// Android lifecycle hook: call on `NOTIFICATION_APPLICATION_PAUSED` for instant zero-loss auto-save.
    pub fn export_save_json(&self) -> String {
        save_engine_state_json(&self.engine)
    }

    pub fn import_save_json(&mut self, save_json: &str) -> Result<(), String> {
        load_engine_state_json(&mut self.engine, save_json)
    }
}

fn step_report_to_json(report: &StepReport) -> String {
    let mut map = BTreeMap::new();
    map.insert(
        "logs".into(),
        JsonValue::Array(
            report
                .logs
                .iter()
                .map(|s| JsonValue::String(s.clone()))
                .collect(),
        ),
    );
    map.insert(
        "revealed_twists".into(),
        JsonValue::Array(
            report
                .revealed_twists
                .iter()
                .map(|s| JsonValue::String(s.clone()))
                .collect(),
        ),
    );
    map.insert(
        "newly_available_storylets".into(),
        JsonValue::Array(
            report
                .newly_available_storylets
                .iter()
                .map(|s| JsonValue::String(s.clone()))
                .collect(),
        ),
    );
    map.insert(
        "silent_triggers".into(),
        JsonValue::Array(
            report
                .fired_silent_triggers
                .iter()
                .map(|t| {
                    let mut tm = BTreeMap::new();
                    tm.insert("id".into(), JsonValue::String(t.trigger_id.clone()));
                    tm.insert("title".into(), JsonValue::String(t.title.clone()));
                    tm.insert("mode".into(), JsonValue::String(format!("{:?}", t.mode)));
                    tm.insert("narration".into(), JsonValue::String(t.narration.clone()));
                    JsonValue::Object(tm)
                })
                .collect(),
        ),
    );
    JsonValue::Object(map).to_json_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn load_bridge(world_rel: &str) -> ChronicleBridge {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.pop(); // crates/
        path.pop(); // workspace root
        path.push(world_rel);
        let data = fs::read_to_string(&path).expect("world file should exist");
        ChronicleBridge::load_world_json(&data).expect("bridge should load world")
    }

    #[test]
    fn bridge_handles_dialogue_schedule_and_save_roundtrip() {
        let mut bridge = load_bridge("worlds/canopy_of_salt_and_glass/world.json");
        assert_eq!(bridge.world_id(), "canopy_of_salt_and_glass");
        assert_eq!(bridge.current_time_slot(), "sun_rise");
        assert_eq!(bridge.current_day(), 1);

        // At sun_rise, both Sable and Lin are scheduled at mangrove_terrace
        let npcs_json = bridge.npcs_at_current_location_json();
        let npcs = chronicle_json::parse(&npcs_json).unwrap();
        assert_eq!(npcs.as_array().unwrap().len(), 2);

        // Start branching dialogue through the bridge JSON API
        let dlg_json = bridge.start_dialogue_json("sable_terrace_chat").unwrap();
        let dlg = chronicle_json::parse(&dlg_json).unwrap();
        assert_eq!(dlg.get("node_id").and_then(JsonValue::as_str), Some("greet"));

        let step_json = bridge.choose_dialogue_option_json("ask_coral").unwrap();
        let step = chronicle_json::parse(&step_json).unwrap();
        assert_eq!(
            step.get("dialogue")
                .and_then(|d| d.get("node_id"))
                .and_then(JsonValue::as_str),
            Some("evasive")
        );

        // Advance time slot -> Lin moves to glass_spire_rooftops, Sable to luminous_kelp_reef
        bridge.advance_time_slot_json();
        assert_eq!(bridge.current_time_slot(), "zenith_tide");
        let after_npcs = chronicle_json::parse(&bridge.npcs_at_current_location_json()).unwrap();
        assert_eq!(after_npcs.as_array().unwrap().len(), 0);

        // Export & re-import save JSON
        let save_blob = bridge.export_save_json();
        let mut reloaded = load_bridge("worlds/canopy_of_salt_and_glass/world.json");
        reloaded.import_save_json(&save_blob).unwrap();
        assert_eq!(reloaded.current_time_slot(), "zenith_tide");
    }
}
