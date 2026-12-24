extends Node
## Autoload singleton: `ChronicleRuntime`
##
## Bridges Godot 4.7.2 scenes and pluggable 3D modules directly into the native
## Rust `ChronicleWorldNode` GDExtension (`libchronicle_gdext_bridge.so`),
## executing the full 5-layer World-Graph Engine at native speed with zero GC pauses.

signal world_loaded(world_id: String, manifest: Dictionary)
signal action_reported(report: Dictionary)
signal silent_lore_awakened(trigger: Dictionary)
signal plot_twist_revealed(twist_id: String)
signal time_changed(day: int, time_slot: String)

const SAVE_PATH := "user://chronicle_autosave.json"

var active_world_id: String = ""
var manifest: Dictionary = {}
var cartridge_preview: Dictionary = {}
var current_day: int = 1
var current_time_slot: String = ""

var _rust_bridge: Node = null


func _ready() -> void:
	if ClassDB.class_exists(&"ChronicleWorldNode"):
		var inst: Variant = ClassDB.instantiate(&"ChronicleWorldNode")
		if inst is Node:
			_rust_bridge = inst
			add_child(_rust_bridge)
			print("[ChronicleRuntime] Native Rust GDExtension ACTIVE (ChronicleWorldNode / Godot 4.7).")
	if _rust_bridge == null:
		print("[ChronicleRuntime] Running in GDScript Cartridge Preview mode (native .so not present).")


func is_native_rust_active() -> bool:
	return _rust_bridge != null


func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_PAUSED or what == NOTIFICATION_WM_CLOSE_REQUEST:
		autosave()


func load_world_file(json_path: String) -> bool:
	var file := FileAccess.open(json_path, FileAccess.READ)
	if file == null:
		push_error("[ChronicleRuntime] Could not open world cartridge: %s" % json_path)
		return false

	var raw_json := file.get_as_text()
	var parsed: Variant = JSON.parse_string(raw_json)
	if typeof(parsed) != TYPE_DICTIONARY:
		push_error("[ChronicleRuntime] Invalid JSON in world cartridge: %s" % json_path)
		return false

	cartridge_preview = parsed
	manifest = parsed.get("manifest", {})
	active_world_id = str(manifest.get("world_id", "unknown"))
	current_day = 1
	var slots: Array = manifest.get("time_slots", ["day"])
	current_time_slot = str(slots[0]) if not slots.is_empty() else "day"

	if _rust_bridge != null:
		var ok: bool = bool(_rust_bridge.call(&"load_world_json", raw_json))
		if not ok:
			push_error("[ChronicleRuntime] Rust load_world_json failed: %s" % str(_rust_bridge.call(&"last_error")))
			return false
		active_world_id = str(_rust_bridge.call(&"world_id"))
		current_day = int(_rust_bridge.call(&"current_day"))
		current_time_slot = str(_rust_bridge.call(&"current_time_slot"))

	world_loaded.emit(active_world_id, manifest)
	time_changed.emit(current_day, current_time_slot)
	return true


func move_to(location_id: String) -> Dictionary:
	var report := _empty_report()
	if _rust_bridge != null:
		report = _parse_dict(str(_rust_bridge.call(&"move_to_json", location_id)))
	_dispatch_report(report)
	return report


func set_time_slot(slot: String) -> bool:
	if _rust_bridge != null:
		var ok := bool(_rust_bridge.call(&"set_time_slot", slot))
		if ok:
			current_time_slot = str(_rust_bridge.call(&"current_time_slot"))
			time_changed.emit(current_day, current_time_slot)
		return ok
	current_time_slot = slot
	time_changed.emit(current_day, current_time_slot)
	return true


func discover_lore(lore_id: String) -> Dictionary:
	var report := _empty_report()
	if _rust_bridge != null:
		report = _parse_dict(str(_rust_bridge.call(&"discover_lore_json", lore_id)))
	_dispatch_report(report)
	return report


func emit_action(verb: String, target: String = "", item: String = "") -> Dictionary:
	var report := _empty_report()
	if _rust_bridge != null:
		report = _parse_dict(str(_rust_bridge.call(&"emit_action_json", verb, target, item)))
	else:
		report["logs"] = ["[Preview Bus] %s target=%s item=%s @ %s" % [verb, target, item, current_time_slot]]
	_dispatch_report(report)
	return report


func advance_time_slot() -> Dictionary:
	var report := _empty_report()
	if _rust_bridge != null:
		report = _parse_dict(str(_rust_bridge.call(&"advance_time_slot_json")))
		current_day = int(_rust_bridge.call(&"current_day"))
		current_time_slot = str(_rust_bridge.call(&"current_time_slot"))
	else:
		var slots: Array = manifest.get("time_slots", ["day"])
		var idx := slots.find(current_time_slot)
		if idx == -1 or idx + 1 >= slots.size():
			current_day += 1
			current_time_slot = str(slots[0]) if not slots.is_empty() else "day"
		else:
			current_time_slot = str(slots[idx + 1])
	time_changed.emit(current_day, current_time_slot)
	_dispatch_report(report)
	return report


func advance_day() -> Dictionary:
	var report := _empty_report()
	if _rust_bridge != null:
		report = _parse_dict(str(_rust_bridge.call(&"advance_day_json")))
		current_day = int(_rust_bridge.call(&"current_day"))
		current_time_slot = str(_rust_bridge.call(&"current_time_slot"))
	else:
		current_day += 1
	time_changed.emit(current_day, current_time_slot)
	_dispatch_report(report)
	return report


func start_dialogue(tree_id: String) -> Variant:
	if _rust_bridge != null:
		return JSON.parse_string(str(_rust_bridge.call(&"start_dialogue_json", tree_id)))
	return null


func choose_dialogue_option(option_id: String) -> Dictionary:
	if _rust_bridge != null:
		var res := _parse_dict(str(_rust_bridge.call(&"choose_dialogue_option_json", option_id)))
		var rep: Dictionary = res.get("report", _empty_report())
		_dispatch_report(rep)
		return res
	return {}


func choose_storylet(storylet_id: String, choice_id: String) -> Dictionary:
	var report := _empty_report()
	if _rust_bridge != null:
		report = _parse_dict(str(_rust_bridge.call(&"choose_storylet_json", storylet_id, choice_id)))
	_dispatch_report(report)
	return report


func available_storylets() -> Array:
	if _rust_bridge != null:
		var parsed: Variant = JSON.parse_string(str(_rust_bridge.call(&"available_storylets_json")))
		if typeof(parsed) == TYPE_ARRAY:
			return parsed
	return []


func get_scheduled_npcs_for_location(location_id: String) -> Array:
	if _rust_bridge != null:
		var parsed: Variant = JSON.parse_string(str(_rust_bridge.call(&"npcs_at_current_location_json")))
		if typeof(parsed) == TYPE_ARRAY:
			return parsed
	var result: Array = []
	var social: Dictionary = cartridge_preview.get("social", {})
	for npc in social.get("npcs", []):
		var sched: Dictionary = npc.get("schedule", {})
		var active_loc := str(sched.get(current_time_slot, npc.get("location_id", "")))
		if active_loc == location_id:
			result.append(npc)
	return result


func export_save_json() -> String:
	if _rust_bridge != null:
		return str(_rust_bridge.call(&"export_save_json"))
	return "{}"


func import_save_json(save_json: String) -> bool:
	if _rust_bridge != null:
		var ok := bool(_rust_bridge.call(&"import_save_json", save_json))
		if ok:
			current_day = int(_rust_bridge.call(&"current_day"))
			current_time_slot = str(_rust_bridge.call(&"current_time_slot"))
			time_changed.emit(current_day, current_time_slot)
		return ok
	return false


func autosave() -> void:
	if _rust_bridge == null:
		return
	var save_json := export_save_json()
	var f := FileAccess.open(SAVE_PATH, FileAccess.WRITE)
	if f != null:
		f.store_string(save_json)


func _empty_report() -> Dictionary:
	return {"logs": [], "silent_triggers": [], "revealed_twists": [], "newly_available_storylets": []}


func _parse_dict(raw: String) -> Dictionary:
	var parsed: Variant = JSON.parse_string(raw)
	if typeof(parsed) == TYPE_DICTIONARY:
		return parsed
	return _empty_report()


func _dispatch_report(report: Dictionary) -> void:
	action_reported.emit(report)
	for trig in report.get("silent_triggers", []):
		silent_lore_awakened.emit(trig)
	for twist_id in report.get("revealed_twists", []):
		plot_twist_revealed.emit(str(twist_id))
