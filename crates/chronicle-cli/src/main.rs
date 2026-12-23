//! Chronicle Engine CLI:
//! - `demo`                     : Lint + simulate ALL 6 worlds side-by-side on the exact same Rust core
//! - `lint <world.json>`        : Run Lore Consistency & Graph Integrity Linter
//! - `simulate <world.json>`    : Run 4 automated player personas across a world cartridge
//! - `play <world.json>`        : Interactive playable REPL (exploration, schedules, dialogues, silent triggers, ripples)

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process;

use chronicle_core::{
    lint_cartridge, load_cartridge_from_json, load_engine_state_json, save_engine_state_json,
    simulate_all_personas, ChronicleEngine, Severity,
};

const ALL_WORLDS: &[&str] = &[
    "worlds/sea_of_ash_and_bronze/world.json",
    "worlds/canopy_of_salt_and_glass/world.json",
    "worlds/the_brass_concordat/world.json",
    "worlds/the_drift_between_rings/world.json",
    "worlds/the_cartographers_wake/world.json",
    "worlds/station_meridian/world.json",
];

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        process::exit(1);
    }

    match args[1].as_str() {
        "demo" => run_demo(),
        "lint" => {
            let path = args.get(2).unwrap_or_else(|| {
                eprintln!("Usage: chronicle-cli lint <path/to/world.json>");
                process::exit(1);
            });
            if !run_lint(path) {
                process::exit(1);
            }
        }
        "simulate" => {
            let path = args.get(2).unwrap_or_else(|| {
                eprintln!("Usage: chronicle-cli simulate <path/to/world.json>");
                process::exit(1);
            });
            run_simulate(path);
        }
        "play" => {
            let path = args.get(2).unwrap_or_else(|| {
                eprintln!("Usage: chronicle-cli play <path/to/world.json>");
                process::exit(1);
            });
            run_interactive_play(path);
        }
        _ => {
            print_usage();
            process::exit(1);
        }
    }
}

fn print_usage() {
    println!("Chronicle Engine CLI (Rust Modular World-Graph Core + Godot 4.7 Ready)");
    println!("Commands:");
    println!("  demo                      Lint & simulate ALL 6 worlds side-by-side");
    println!("  lint <world.json>         Validate lore consistency, schedules, dialogues & triggers");
    println!("  simulate <world.json>     Run 4 automated player personas through the world");
    println!("  play <world.json>         Play interactively in the terminal");
}

fn run_demo() {
    println!("========================================================================");
    println!("  CHRONICLE ENGINE — 6-WORLD MODULAR PROOF (100% IDENTICAL RUST CORE)");
    println!("========================================================================");

    for world_path in ALL_WORLDS {
        if !Path::new(world_path).exists() {
            eprintln!("Could not find '{}'. Run from workspace root.", world_path);
            process::exit(1);
        }
        println!("\n------------------------------------------------------------------------");
        let ok = run_lint(world_path);
        if !ok {
            process::exit(1);
        }
        run_simulate(world_path);
    }
}

fn run_lint(path: &str) -> bool {
    let content = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Failed to read '{}': {}", path, e);
        process::exit(1);
    });
    let cartridge = load_cartridge_from_json(&content).unwrap_or_else(|e| {
        eprintln!("Failed to load cartridge '{}': {}", path, e);
        process::exit(1);
    });

    let report = lint_cartridge(&cartridge);
    println!(
        "WORLD: {} ({})",
        cartridge.manifest.title, cartridge.manifest.era
    );
    println!(
        "  Modules   : {}",
        cartridge.manifest.enabled_modules.join(", ")
    );
    let axes: Vec<&str> = cartridge
        .manifest
        .social_axes
        .keys()
        .map(String::as_str)
        .collect();
    println!("  Axes      : {}", axes.join(", "));
    println!(
        "  Graph     : {} lore nodes, {} lore edges, {} NPCs, {} dialogues, {} silent triggers, {} storylets, {} twists",
        cartridge.lore.nodes.len(),
        cartridge.lore.edges.len(),
        cartridge.social.npcs.len(),
        cartridge.dialogues.len(),
        cartridge.silent_triggers.len(),
        cartridge.storylets.len(),
        cartridge.plot_twists.len()
    );
    println!(
        "  Linter    : {} error(s), {} warning(s)",
        report.errors(),
        report.warnings()
    );
    for diag in &report.diagnostics {
        let tag = match diag.severity {
            Severity::Error => "ERROR",
            Severity::Warning => "WARN ",
        };
        println!("    [{} {}] {}", tag, diag.code, diag.message);
    }
    report.is_clean()
}

fn run_simulate(path: &str) {
    let content = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Failed to read '{}': {}", path, e);
        process::exit(1);
    });
    let cartridge = load_cartridge_from_json(&content).unwrap_or_else(|e| {
        eprintln!("Failed to load cartridge '{}': {}", path, e);
        process::exit(1);
    });

    let summaries = simulate_all_personas(&cartridge, 5);
    println!("\n  Automated 5-Day Multi-Persona Simulation:");
    for s in summaries {
        println!("    * {}", s.persona.name());
        println!(
            "      Lore: {} | NPC memories: {} | Storylets: {:?} | Twists: {:?}",
            s.lore_discovered, s.total_npc_memories, s.storylets_completed, s.twists_revealed
        );
        println!(
            "      Silent Quests -> Intentional: {:?} | Accidental: {:?}",
            s.silent_triggers_intentional, s.silent_triggers_accidental
        );
    }
}

fn run_interactive_play(path: &str) {
    let content = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Failed to read '{}': {}", path, e);
        process::exit(1);
    });
    let cartridge = load_cartridge_from_json(&content).unwrap_or_else(|e| {
        eprintln!("Failed to load cartridge '{}': {}", path, e);
        process::exit(1);
    });
    let mut engine = ChronicleEngine::from_cartridge(cartridge);

    println!("============================================================");
    println!("  {} — {}", engine.manifest.title, engine.manifest.subtitle);
    println!("  Era: {}", engine.manifest.era);
    println!("============================================================");
    println!("Type 'help' for commands.");

    let stdin = io::stdin();
    let mut input = String::new();
    loop {
        print!(
            "\n[Day {} | {} | {}]> ",
            engine.day,
            engine.current_time_slot(),
            engine.current_location
        );
        let _ = io::stdout().flush();
        input.clear();
        if stdin.read_line(&mut input).unwrap_or(0) == 0 {
            break;
        }
        let parts: Vec<&str> = input.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }

        match parts[0] {
            "help" => {
                println!("Commands:");
                println!("  look                                  Show current location, clues, scheduled NPCs & quests");
                println!("  go <location_id>                      Travel to another location");
                println!("  time <slot> | nextslot                Shift time slot (moves scheduled NPCs)");
                println!("  read <lore_id>                        Inspect a lore clue");
                println!("  talk <dialogue_id>                    Start a branching NPC dialogue");
                println!("  reply <option_id>                     Choose a dialogue response");
                println!("  act <VERB> [target|-] [item|-]        Perform raw physical action (silent triggers!)");
                println!("  choose <storylet_id> <choice_id>      Make a choice in an unlocked storylet");
                println!("  npcs                                  View live multi-axis NPC social graph & locations");
                println!("  world                                 View live world variables & inventory");
                println!("  nextday                               Advance 1 day (delivers multi-hop rumors & ripples)");
                println!("  save <file> / load <file>             Save or load game state JSON");
                println!("  quit                                  Exit");
            }
            "look" => {
                let loc = &engine.manifest.locations[&engine.current_location];
                println!("Location: {} ({})", loc.name, loc.id);
                println!("  {}", loc.description);
                println!("  Exits: {}", loc.connected_to.join(", "));
                println!("  Lore clues here: {}", loc.lore_clues.join(", "));
                println!("  Time slots: {}", engine.manifest.time_slots.join(", "));
                let npcs_here: Vec<String> = engine
                    .npcs_at_current_location()
                    .into_iter()
                    .map(|n| format!("{} ({})", n.name, n.id))
                    .collect();
                println!("  NPCs here right now: {}", npcs_here.join(", "));
                if !engine.dialogues.is_empty() {
                    let dlgs: Vec<&str> = engine.dialogues.keys().map(String::as_str).collect();
                    println!("  Dialogue trees: {}", dlgs.join(", "));
                }
                println!("  Available Storylets:");
                for st in engine.available_storylets() {
                    println!("    - [{}] {}: {}", st.id, st.title, st.prompt);
                    for ch in &st.choices {
                        println!("        * {} -> {}", ch.id, ch.label);
                    }
                }
            }
            "go" if parts.len() >= 2 => match engine.move_to(parts[1]) {
                Ok(rep) => print_logs(&rep.logs),
                Err(e) => println!("Error: {}", e),
            },
            "time" if parts.len() >= 2 => {
                if engine.set_time_slot(parts[1]) {
                    println!("Time set to '{}'", engine.current_time_slot());
                } else {
                    println!("Invalid slot. Valid: {}", engine.manifest.time_slots.join(", "));
                }
            }
            "nextslot" => {
                let rep = engine.advance_time_slot();
                print_logs(&rep.logs);
            }
            "read" if parts.len() >= 2 => match engine.discover_lore(parts[1]) {
                Ok(rep) => print_logs(&rep.logs),
                Err(e) => println!("Error: {}", e),
            },
            "talk" if parts.len() >= 2 => match engine.start_dialogue(parts[1]) {
                Ok(node) => {
                    println!("  {}: \"{}\"", node.speaker_npc, node.text);
                    for opt in engine.available_dialogue_options() {
                        println!("    [{}] {}", opt.id, opt.label);
                    }
                }
                Err(e) => println!("Error: {}", e),
            },
            "reply" if parts.len() >= 2 => match engine.choose_dialogue_option(parts[1]) {
                Ok(rep) => {
                    print_logs(&rep.logs);
                    for opt in engine.available_dialogue_options() {
                        println!("    [{}] {}", opt.id, opt.label);
                    }
                }
                Err(e) => println!("Error: {}", e),
            },
            "act" if parts.len() >= 2 => {
                let target = parts.get(2).copied().filter(|s| *s != "-").map(String::from);
                let item = parts.get(3).copied().filter(|s| *s != "-").map(String::from);
                let rep = engine.perform_action(parts[1], target, item);
                print_logs(&rep.logs);
            }
            "choose" if parts.len() >= 3 => match engine.choose_storylet(parts[1], parts[2]) {
                Ok(rep) => print_logs(&rep.logs),
                Err(e) => println!("Error: {}", e),
            },
            "npcs" => {
                let slot = engine.current_time_slot();
                for npc in engine.social.npcs.values() {
                    println!(
                        "  {} ({}) [{} @ {}]",
                        npc.name,
                        npc.id,
                        npc.role,
                        npc.location_at(slot)
                    );
                    let stats: Vec<String> = npc
                        .stats
                        .iter()
                        .map(|(k, v)| format!("{}={}", k, v))
                        .collect();
                    println!("    Stats: {}", stats.join(", "));
                }
            }
            "world" => {
                println!("  Inventory: {:?}", engine.inventory);
                println!("  Quests: {:?}", engine.quests);
                for (k, v) in &engine.world_state.vars {
                    println!("  world.{} = {}", k, ChronicleEngine::format_var(v));
                }
            }
            "nextday" => {
                let rep = engine.advance_day();
                print_logs(&rep.logs);
            }
            "save" if parts.len() >= 2 => {
                let json = save_engine_state_json(&engine);
                match fs::write(parts[1], json) {
                    Ok(_) => println!("Saved state to '{}'", parts[1]),
                    Err(e) => println!("Save failed: {}", e),
                }
            }
            "load" if parts.len() >= 2 => match fs::read_to_string(parts[1]) {
                Ok(s) => match load_engine_state_json(&mut engine, &s) {
                    Ok(_) => println!("Loaded state from '{}'", parts[1]),
                    Err(e) => println!("Load failed: {}", e),
                },
                Err(e) => println!("Read failed: {}", e),
            },
            "quit" | "exit" => break,
            _ => println!("Unknown command. Type 'help'."),
        }
    }
}

fn print_logs(logs: &[String]) {
    for l in logs {
        println!("  {}", l);
    }
}
