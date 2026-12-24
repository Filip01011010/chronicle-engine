extends SceneTree
## Live Godot 4.7.2 + Native Rust GDExtension End-to-End Test Suite:
##   godot --headless --path godot/chronicle-shell -s res://tests/run_godot_tests.gd

func _init() -> void:
	call_deferred("_run_suite")


func _run_suite() -> void:
	var failures: Array[String] = []

	var hub_packed: PackedScene = load("res://scenes/main_hub.tscn")
	if hub_packed == null:
		failures.append("Failed to load res://scenes/main_hub.tscn")
	else:
		var hub: Node = hub_packed.instantiate()
		root.add_child(hub)
		await process_frame

		var runtime := root.get_node_or_null("ChronicleRuntime")
		var monetization := root.get_node_or_null("EthicalMonetization")

		if runtime == null:
			failures.append("ChronicleRuntime autoload missing")
		elif not runtime.is_native_rust_active():
			failures.append("Expected native Rust GDExtension (ChronicleWorldNode) to be ACTIVE in Godot 4.7.2!")

		# 1. Load all 6 worlds through the LIVE Rust GDExtension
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
				failures.append("Rust GDExtension failed to load world: %s" % path)
			elif runtime.active_world_id != wid:
				failures.append("World ID mismatch: got %s expected %s" % [runtime.active_world_id, wid])

		# 2. Live 5-layer simulation inside Godot 4.7.2 on Canopy of Salt & Glass
		runtime.load_world_file("res://worlds/canopy_of_salt_and_glass/world.json")

		# 2a. Check scheduled NPCs at sun_rise (both Sable & Lin at mangrove_terrace)
		var morning_npcs: Array = runtime.get_scheduled_npcs_for_location("mangrove_terrace")
		if morning_npcs.size() != 2:
			failures.append("Expected 2 scheduled NPCs at mangrove_terrace at sun_rise, got %d" % morning_npcs.size())

		# 2b. Live Branching Dialogue Graph through Rust GDExtension
		var dlg: Variant = runtime.start_dialogue("sable_terrace_chat")
		if typeof(dlg) != TYPE_DICTIONARY or dlg.get("node_id") != "greet":
			failures.append("Failed to start branching dialogue via Rust GDExtension")
		var step1: Dictionary = runtime.choose_dialogue_option("ask_coral")
		if step1.get("dialogue", {}).get("node_id") != "evasive":
			failures.append("Dialogue did not transition to 'evasive'")
		runtime.choose_dialogue_option("farewell") # discovers diver_nursery_buoy lore clue!

		# 2c. Live Silent Lore Quest Awakening (Intentional!) + Dormant Plot Twist!
		runtime.move_to("glass_spire_rooftops")
		runtime.set_time_slot("twilight_glow")
		runtime.emit_action("TUNE_CHIME", "spire_high_c", "tuning_fork_chime")
		runtime.emit_action("TUNE_CHIME", "spire_low_g", "tuning_fork_chime")
		var final_rep: Dictionary = runtime.emit_action("TUNE_CHIME", "spire_note_e", "tuning_fork_chime")

		var silent_trigs: Array = final_rep.get("silent_triggers", [])
		if silent_trigs.size() != 1 or silent_trigs[0].get("mode") != "Intentional":
			failures.append("Expected Intentional Silent Lore Trigger 'Awakening of the Archive Whale', got: %s" % str(silent_trigs))

		var twists: Array = final_rep.get("revealed_twists", [])
		if not ("twist_sable_echo_symbiosis" in twists):
			failures.append("Expected Plot Twist 'twist_sable_echo_symbiosis' to fire in live Rust GDExtension!")

		# 2d. Live Save/Load JSON roundtrip through Rust GDExtension
		runtime.advance_day()
		var save_blob: String = runtime.export_save_json()
		runtime.load_world_file("res://worlds/canopy_of_salt_and_glass/world.json")
		if runtime.current_day != 1:
			failures.append("Fresh reload should start on Day 1")
		if not runtime.import_save_json(save_blob) or runtime.current_day != 2:
			failures.append("Rust GDExtension import_save_json failed to restore Day 2 state")

		# 3. Verify Pluggable Tier-3 Modules emit directly into live Rust engine
		runtime.load_world_file("res://worlds/sea_of_ash_and_bronze/world.json")
		runtime.move_to("twin_pillars_stele")
		runtime.set_time_slot("crescent_moon")
		var ritual_mod := ModRitualOffering.new()
		root.add_child(ritual_mod)
		ritual_mod.pour_libation("red_wine")
		var oath_rep: Dictionary = ritual_mod.bury_offering("meteoric_iron")
		var oath_trigs: Array = oath_rep.get("silent_triggers", [])
		if oath_trigs.size() != 1 or oath_trigs[0].get("mode") != "Accidental":
			failures.append("Expected Accidental Silent Discovery via ModRitualOffering, got: %s" % str(oath_trigs))

		# 4. Verify EthicalMonetization 2/day cap + Remove Ads Forever
		monetization.is_patron = false
		monetization.ads_watched_today = 0
		monetization.request_optional_convenience("fast_travel")
		monetization.request_optional_convenience("hint")
		if monetization.can_offer_optional_rewarded_ad():
			failures.append("Daily rewarded ad cap (2/day) was not enforced")
		monetization.purchase_remove_ads_forever()
		if not monetization.is_patron:
			failures.append("Remove Ads Forever did not enable patron status")

		hub.queue_free()
		ritual_mod.queue_free()

	if failures.is_empty():
		print("[Godot 4.7.2 + LIVE RUST GDEXTENSION TEST] ALL CHECKS PASSED! (6 worlds, schedules, dialogues, Intentional & Accidental silent quests, Plot Twist, Save/Load, Modules, Ethical Monetization)")
		quit(0)
	else:
		for f in failures:
			push_error("[Godot 4.7.2 Test] FAIL: %s" % f)
		quit(1)
