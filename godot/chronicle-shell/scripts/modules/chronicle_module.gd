class_name ChronicleModule
extends Node
## Base class for all Pluggable Tier-3 Mechanics Modules.
##
## Each world activates only the modules listed in `manifest.enabled_modules`
## (e.g., `Mod_Shortwave_Radio` in Station Meridian, `Mod_Sailing_Coastal` in Sea of Ash & Bronze).
## Modules communicate with the Rust World-Graph Core exclusively via `emit_semantic_action()`.

@export var module_id: String = ""


func is_enabled_for_world(manifest: Dictionary) -> bool:
	var enabled: Array = manifest.get("enabled_modules", [])
	return module_id in enabled


func emit_semantic_action(verb: String, target: String = "", item: String = "") -> Dictionary:
	var runtime := _get_runtime()
	if runtime == null:
		push_error("[ChronicleModule] ChronicleRuntime autoload not found in SceneTree.")
		return {}
	return runtime.call(&"emit_action", verb, target, item)


func _get_runtime() -> Node:
	if is_inside_tree():
		return get_node_or_null("/root/ChronicleRuntime")
	var loop := Engine.get_main_loop()
	if loop is SceneTree:
		return (loop as SceneTree).root.get_node_or_null("ChronicleRuntime")
	return null
