class_name ModRitualOffering
extends ChronicleModule
## Concrete Tier-3 Module for *The Sea of Ash & Bronze* and *The Cartographer's Wake*.
## Emits physical world ritual/offering actions with zero NPC dialogue prompts.

func _init() -> void:
	module_id = "Mod_Tablet_Translation"


func pour_libation(item_id: String) -> Dictionary:
	return emit_semantic_action("POUR_LIBATION", "", item_id)


func bury_offering(item_id: String) -> Dictionary:
	return emit_semantic_action("BURY_OFFERING", "", item_id)
