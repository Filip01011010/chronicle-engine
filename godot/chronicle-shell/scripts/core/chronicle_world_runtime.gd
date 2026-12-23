extends Node
## Autoload singleton: `ChronicleRuntime`
##
## Bridges Godot 4.7 scenes and pluggable 3D modules to the Rust `chronicle-gdext-bridge`
## GDExtension. Automatically falls back to lightweight cartridge JSON inspection if the
## native `.so` has not yet been compiled on the current machine, so artists/designers
## can preview all 6 worlds immediately inside the Godot 4.7 editor.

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

var _rust_bridge: Object = null


func _ready() -> void:
	if ClassDB.class_exists(&"ChronicleWorldNode"):
		_rust_bridge = ClassDB.instantiate(&"ChronicleWorldNode")
		print("[ChronicleRuntime] Native Rust GDExtension loaded (Godot 4.7 api-4-7).")
	else:
		print("[ChronicleRuntime] Running in GDScript Cartridge Preview mode (compile Rust gdext for full simulation).")


func _notification(what: int) -> void:
	# Instant zero-loss Android auto-save whenever the player switches apps or gets a phone call.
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

	if _rust_bridge != null and _rust_bridge.has_method(&"load_world_json"):
		_rust_bridge.call(&"load_world_json", raw_json)

	world_loaded.emit(active_world_id, manifest)
	time_changed.emit(current_day, current_time_slot)
	return true


func emit_action(verb: String, target: String = "", item: String = "") -> Dictionary:
	var report := {"logs": [], "silent_triggers": [], "revealed_twists": [], "newly_available_storylets": []}
	if _rust_bridge != null and _rust_bridge.has_method(&"emit_action_json"):
		var raw: String = _rust_bridge.call(&"emit_action_json", verb, target, item)
		var parsed: Variant = JSON.parse_string(raw)
		if typeof(parsed) == TYPE_DICTIONARY:
			report = parsed
	else:
		report["logs"] = ["[Preview Bus] %s target=%s item=%s @ %s" % [verb, target, item, current_time_slot]]

	_dispatch_report(report)
	return report


func advance_time_slot() -> Dictionary:
	var report := {"logs": [], "silent_triggers": [], "revealed_twists": [], "newly_available_storylets": []}
	if _rust_bridge != null and _rust_bridge.has_method(&"advance_time_slot_json"):
		var raw: String = _rust_bridge.call(&"advance_time_slot_json")
		var parsed: Variant = JSON.parse_string(raw)
		if typeof(parsed) == TYPE_DICTIONARY:
			report = parsed
		if _rust_bridge.has_method(&"current_time_slot"):
			current_time_slot = str(_rust_bridge.call(&"current_time_slot"))
	else:
		var slots: Array = manifest.get("time_slots", ["day"])
		var idx := slots.find(current_time_slot)
		if idx == -1 or idx + 1 >= slots.size():
			current_day += 1
			current_time_slot = str(slots[0]) if not slots.is_empty() else "day"
			report["logs"] = ["=== Day %d (%s) ===" % [current_day, current_time_slot]]
		else:
			current_time_slot = str(slots[idx + 1])
			report["logs"] = ["[Clock] Day %d — %s" % [current_day, current_time_slot]]

	time_changed.emit(current_day, current_time_slot)
	_dispatch_report(report)
	return report


func get_scheduled_npcs_for_location(location_id: String) -> Array:
	var result: Array = []
	var social: Dictionary = cartridge_preview.get("social", {})
	for npc in social.get("npcs", []):
		var sched: Dictionary = npc.get("schedule", {})
		var active_loc := str(sched.get(current_time_slot, npc.get("location_id", "")))
		if active_loc == location_id:
			result.append(npc)
	return result


func autosave() -> void:
	if _rust_bridge == null or not _rust_bridge.has_method(&"export_save_json"):
		return
	var save_json: String = _rust_bridge.call(&"export_save_json")
	var f := FileAccess.open(SAVE_PATH, FileAccess.WRITE)
	if f != null:
		f.store_string(save_json)


func _dispatch_report(report: Dictionary) -> void:
	action_reported.emit(report)
	for trig in report.get("silent_triggers", []):
		silent_lore_awakened.emit(trig)
	for twist_id in report.get("revealed_twists", []):
		plot_twist_revealed.emit(str(twist_id))
