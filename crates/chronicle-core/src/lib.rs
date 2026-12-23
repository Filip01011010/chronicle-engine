//! `chronicle-core`: Zero-dependency, memory-safe, engine-agnostic
//! 5-layer reactive World-Graph runtime for modular 3D Android games.

pub mod cartridge;
pub mod dialogue;
pub mod engine;
pub mod linter;
pub mod lore;
pub mod manifest;
pub mod silent_triggers;
pub mod simulator;
pub mod social;
pub mod storylet;
pub mod world_state;

pub use cartridge::{load_cartridge_from_json, load_engine_state_json, save_engine_state_json};
pub use dialogue::{ActiveDialogue, DialogueNode, DialogueOption, DialogueTree};
pub use engine::{ChronicleEngine, StepReport, WorldCartridge};
pub use linter::{lint_cartridge, LintDiagnostic, LintReport, Severity};
pub use simulator::{simulate_all_personas, simulate_persona, PersonaKind, SimulationSummary};
