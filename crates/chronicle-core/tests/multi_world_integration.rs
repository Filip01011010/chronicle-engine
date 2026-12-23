//! End-to-end integration tests verifying ALL 6 distinct world cartridges run
//! cleanly on the exact same zero-dependency Rust `chronicle-core` engine,
//! including NPC schedules, multi-hop rumor decay, branching dialogue graphs,
//! intentional vs. accidental silent lore quests, plot twists, and save/load.

use std::fs;
use std::path::PathBuf;

use chronicle_core::silent_triggers::DiscoveryMode;
use chronicle_core::{
    lint_cartridge, load_cartridge_from_json, load_engine_state_json, save_engine_state_json,
    simulate_all_personas, ChronicleEngine,
};

const ALL_SIX_WORLDS: &[&str] = &[
    "worlds/sea_of_ash_and_bronze/world.json",
    "worlds/canopy_of_salt_and_glass/world.json",
    "worlds/the_brass_concordat/world.json",
    "worlds/the_drift_between_rings/world.json",
    "worlds/the_cartographers_wake/world.json",
    "worlds/station_meridian/world.json",
];

fn load_world(rel_path: &str) -> chronicle_core::WorldCartridge {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop(); // crates/
    path.pop(); // workspace root
    path.push(rel_path);
    let data = fs::read_to_string(&path).expect("world file should exist");
    load_cartridge_from_json(&data).expect("world cartridge should parse")
}

#[test]
fn all_six_worlds_pass_lore_consistency_linter_cleanly() {
    for world in ALL_SIX_WORLDS {
        let cartridge = load_world(world);
        let report = lint_cartridge(&cartridge);
        assert!(
            report.is_clean(),
            "World '{}' failed linting with {} errors: {:?}",
            world,
            report.errors(),
            report.diagnostics
        );
        assert_eq!(
            report.warnings(),
            0,
            "World '{}' had unexpected warnings: {:?}",
            world,
            report.diagnostics
        );
    }
}

#[test]
fn silent_lore_quests_distinguish_intentional_vs_accidental_discovery() {
    // 1. Intentional discovery in Sea of Ash & Bronze (reads tablet first)
    let bronze = load_world("worlds/sea_of_ash_and_bronze/world.json");
    let mut eng_intentional = ChronicleEngine::from_cartridge(bronze);
    eng_intentional
        .discover_lore("cracked_hittite_tablet")
        .unwrap();
    eng_intentional.move_to("twin_pillars_stele").unwrap();
    eng_intentional.set_time_slot("crescent_moon");
    eng_intentional.perform_action("POUR_LIBATION", None, Some("red_wine".into()));
    let rep = eng_intentional.perform_action("BURY_OFFERING", None, Some("meteoric_iron".into()));

    assert_eq!(rep.fired_silent_triggers.len(), 1);
    assert_eq!(rep.fired_silent_triggers[0].mode, DiscoveryMode::Intentional);
    assert_eq!(
        eng_intentional.world_state.get_bool("citadel_path_open"),
        Some(true)
    );

    // 2. Accidental discovery in Station Meridian (never reads logbook, experiments with radio!)
    let meridian = load_world("worlds/station_meridian/world.json");
    let mut eng_accidental = ChronicleEngine::from_cartridge(meridian);
    eng_accidental.move_to("abandoned_lighthouse").unwrap();
    eng_accidental.set_time_slot("03:00");
    eng_accidental.perform_action("TUNE_RADIO", Some("freq_4625".into()), None);
    let rep2 = eng_accidental.perform_action(
        "BROADCAST_TONE",
        None,
        Some("tone_3_1_4_cassette".into()),
    );

    assert_eq!(rep2.fired_silent_triggers.len(), 1);
    assert_eq!(rep2.fired_silent_triggers[0].mode, DiscoveryMode::Accidental);
    assert_eq!(
        eng_accidental.world_state.get_bool("drone_canister_dropped"),
        Some(true)
    );
}

#[test]
fn npc_schedules_control_witnessing_and_presence() {
    let canopy = load_world("worlds/canopy_of_salt_and_glass/world.json");
    let mut eng = ChronicleEngine::from_cartridge(canopy);

    // At sun_rise, Lin is at mangrove_terrace (NOT glass_spire_rooftops)
    eng.set_time_slot("sun_rise");
    eng.move_to("glass_spire_rooftops").unwrap();
    let ing_before = eng.social.get_stat("artificer_lin", "ingenuity").unwrap();
    eng.perform_action("TUNE_CHIME", Some("spire_high_c".into()), Some("tuning_fork_chime".into()));
    assert_eq!(
        eng.social.get_stat("artificer_lin", "ingenuity").unwrap(),
        ing_before,
        "Lin is away at mangrove_terrace during sun_rise and should not witness TUNE_CHIME"
    );

    // Shift to zenith_tide -> Lin moves to glass_spire_rooftops and witnesses TUNE_CHIME!
    eng.advance_time_slot();
    assert_eq!(eng.current_time_slot(), "zenith_tide");
    eng.perform_action("TUNE_CHIME", Some("spire_low_g".into()), Some("tuning_fork_chime".into()));
    assert!(
        eng.social.get_stat("artificer_lin", "ingenuity").unwrap() > ing_before,
        "Lin is present at glass_spire_rooftops during zenith_tide and should witness TUNE_CHIME"
    );
}

#[test]
fn multi_hop_rumor_cascade_decays_across_days() {
    // In Sea of Ash & Bronze:
    // captain_kaelen -> archon_nikias (hop 1, delay 1 day, weight -0.6)
    // archon_nikias  -> raider_varkas (hop 2, delay 1 day, weight +0.8 * decay 0.65)
    let bronze = load_world("worlds/sea_of_ash_and_bronze/world.json");
    let mut eng = ChronicleEngine::from_cartridge(bronze);

    let varkas_day1 = eng.social.get_stat("raider_varkas", "trust").unwrap();
    let nikias_day1 = eng.social.get_stat("archon_nikias", "trust").unwrap();

    eng.choose_storylet("harbor_grain_dispute", "defend_refugees").unwrap();

    // Day 2: Hop 1 reaches Nikias and Thalassa
    eng.advance_day();
    let nikias_day2 = eng.social.get_stat("archon_nikias", "trust").unwrap();
    assert!(nikias_day2 < nikias_day1, "Hop 1 rumor should lower rival Nikias's trust on Day 2");
    assert_eq!(
        eng.social.get_stat("raider_varkas", "trust").unwrap(),
        varkas_day1,
        "Hop 2 rumor to Varkas should not land until Day 3"
    );

    // Day 3: Hop 2 attenuated rumor reaches Nikias's secret ally Varkas!
    eng.advance_day();
    let varkas_day3 = eng.social.get_stat("raider_varkas", "trust").unwrap();
    assert!(
        varkas_day3 < varkas_day1,
        "Hop 2 decayed rumor should propagate from Nikias to secret ally Varkas on Day 3"
    );
}

#[test]
fn branching_dialogue_graph_checks_lore_and_reveals_plot_twist() {
    let canopy = load_world("worlds/canopy_of_salt_and_glass/world.json");
    let mut eng = ChronicleEngine::from_cartridge(canopy);

    // At sun_rise, Elder Sable is at mangrove_terrace
    eng.set_time_slot("sun_rise");
    eng.start_dialogue("sable_terrace_chat").unwrap();

    // Before discovering echo_seven_maintenance_log, only 1 option is visible
    assert_eq!(eng.available_dialogue_options().len(), 1);
    eng.choose_dialogue_option("ask_coral").unwrap();
    assert_eq!(
        eng.current_dialogue_node().map(|n| n.id.as_str()),
        Some("evasive")
    );
    eng.choose_dialogue_option("farewell").unwrap();
    assert!(eng.lore.is_discovered("diver_nursery_buoy"));

    // Now discover the ledger -> conditional dialogue branch unlocks & triggers Plot Twist!
    eng.discover_lore("echo_seven_maintenance_log").unwrap();
    eng.start_dialogue("sable_terrace_chat").unwrap();
    assert_eq!(eng.available_dialogue_options().len(), 2);
    let rep = eng.choose_dialogue_option("confront_ledger").unwrap();
    assert!(
        rep.revealed_twists
            .contains(&"twist_sable_echo_symbiosis".to_string()),
        "Dialogue revelation should trigger Sable/Echo-Seven Plot Twist"
    );
    assert!(eng.social.is_secret_revealed("elder_sable", "echo_seven"));
}

#[test]
fn save_and_reload_preserves_full_graph_state() {
    let meridian = load_world("worlds/station_meridian/world.json");
    let mut eng = ChronicleEngine::from_cartridge(meridian.clone());
    eng.choose_storylet("channel_9_tape_dilemma", "share_quietly_with_soren")
        .unwrap();
    eng.advance_day();

    let saved = save_engine_state_json(&eng);
    let mut restored = ChronicleEngine::from_cartridge(meridian);
    load_engine_state_json(&mut restored, &saved).expect("save reload should succeed");

    assert_eq!(restored.day, eng.day);
    assert_eq!(
        restored.social.get_stat("dr_soren", "trust"),
        eng.social.get_stat("dr_soren", "trust")
    );
    assert_eq!(restored.completed_storylets, eng.completed_storylets);
}

#[test]
fn all_six_worlds_exercise_silent_quests_and_plot_twists_across_personas() {
    for world in ALL_SIX_WORLDS {
        let cartridge = load_world(world);
        let summaries = simulate_all_personas(&cartridge, 5);
        assert!(
            summaries
                .iter()
                .any(|s| !s.silent_triggers_intentional.is_empty()),
            "LoreHunter should trigger an intentional silent quest in {}",
            world
        );
        assert!(
            summaries
                .iter()
                .any(|s| !s.silent_triggers_accidental.is_empty()),
            "AccidentalWanderer should trigger an accidental silent quest in {}",
            world
        );
        assert!(
            summaries.iter().any(|s| !s.twists_revealed.is_empty()),
            "At least one persona should trigger a Plot Twist in {}",
            world
        );
    }
}
