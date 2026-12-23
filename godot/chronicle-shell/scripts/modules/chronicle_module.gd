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
	return ChronicleRuntime.emit_action(verb, target, item)
