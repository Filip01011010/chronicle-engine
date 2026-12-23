class_name ModShortwaveRadio
extends ChronicleModule
## Concrete Tier-3 Module for *Station Meridian* (`Mod_Shortwave_Radio`).
## Translates tactile analog radio tuning and cassette playback directly into
## Rust World-Graph semantic actions (enabling the 03:00 Numbers-Station silent quest!).

func _init() -> void:
	module_id = "Mod_Shortwave_Radio"


func tune_frequency(freq_id: String) -> Dictionary:
	return emit_semantic_action("TUNE_RADIO", freq_id, "")


func broadcast_cassette(cassette_item: String) -> Dictionary:
	return emit_semantic_action("BROADCAST_TONE", "", cassette_item)
