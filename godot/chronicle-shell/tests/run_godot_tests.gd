extends SceneTree
## Headless automated test suite executed directly by Godot 4.7.2:
##   godot --headless --path godot/chronicle-shell -s res://tests/run_godot_tests.gd

func _init() -> void:
	call_deferred("_run_suite")


func _run_suite() -> void:
	var failures: Array[String] = []

	# 1. Verify MainHub 3D scene instantiates cleanly
	var hub_packed: PackedScene = load("res://scenes/main_hub.tscn")
	if hub_packed == null:
		failures.append("Failed to load res://scenes/main_hub.tscn")
	else:
		var hub: Node = hub_packed.instantiate()
		root.add_child(hub)
		await process_frame

		var runtime := root.get_node_or_null("ChronicleRuntime")
		var scaler := root.get_node_or_null("QualityScaler")
		var monetization := root.get_node_or_null("EthicalMonetization")

		if runtime == null:
			failures.append("ChronicleRuntime autoload missing")
		if scaler == null:
			failures.append("QualityScaler autoload missing")
		if monetization == null:
			failures.append("EthicalMonetization autoload missing")

		# 2. Verify all 6 worlds load inside Godot 4.7.2 & expose valid manifests
		var worlds := [
			"sea_of_ash_and_bronze",
			"canopy_of_salt_and_glass",
			"the_brass_concordat",
			"the_drift_between_rings",
			"the_cartographers_wake",
			"station_meridian",
		]
		for wid in worlds:
			var path := "res://worlds/%s/world.json" % wid
			if not runtime.load_world_file(path):
				failures.append("Failed to load world inside Godot: %s" % path)
			elif runtime.active_world_id != wid:
				failures.append("World ID mismatch: got %s expected %s" % [runtime.active_world_id, wid])

		# 3. Verify time-slot NPC schedule behavior on Canopy of Salt & Glass
		runtime.load_world_file("res://worlds/canopy_of_salt_and_glass/world.json")
		var morning_npcs: Array = runtime.get_scheduled_npcs_for_location("mangrove_terrace")
		if morning_npcs.size() != 2:
			failures.append("Expected 2 NPCs at mangrove_terrace at sun_rise, got %d" % morning_npcs.size())
		runtime.advance_time_slot()
		var noon_npcs: Array = runtime.get_scheduled_npcs_for_location("mangrove_terrace")
		if noon_npcs.size() != 0:
			failures.append("Expected 0 NPCs at mangrove_terrace at zenith_tide, got %d" % noon_npcs.size())

		# 4. Verify pluggable Tier-3 modules instantiate and emit semantic actions
		var radio_mod := ModShortwaveRadio.new()
		var ritual_mod := ModRitualOffering.new()
		root.add_child(radio_mod)
		root.add_child(ritual_mod)
		var radio_rep: Dictionary = radio_mod.tune_frequency("freq_4625")
		if radio_rep.get("logs", []).is_empty():
			failures.append("ModShortwaveRadio.tune_frequency returned empty report")

		# 5. Verify EthicalMonetization 2/day cap + Remove Ads Forever unlock
		monetization.is_patron = false
		monetization.ads_watched_today = 0
		if not monetization.can_offer_optional_rewarded_ad():
			failures.append("Expected optional rewarded ad to be allowed initially")
		monetization.request_optional_convenience("fast_travel")
		monetization.request_optional_convenience("hint")
		if monetization.can_offer_optional_rewarded_ad():
			failures.append("Daily rewarded ad cap (2/day) was not enforced")
		monetization.purchase_remove_ads_forever()
		if not monetization.is_patron:
			failures.append("Remove Ads Forever did not enable patron status")

		hub.queue_free()
		radio_mod.queue_free()
		ritual_mod.queue_free()

	if failures.is_empty():
		print("[Godot 4.7.2 Headless Test] ALL CHECKS PASSED (6 worlds, 3D MainHub, schedules, modules, ethical monetization).")
		quit(0)
	else:
		for f in failures:
			push_error("[Godot 4.7.2 Headless Test] FAIL: %s" % f)
		quit(1)
