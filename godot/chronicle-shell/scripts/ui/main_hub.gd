extends Node3D
## Shared 3D Vertical Slice Hub Controller (Godot 4.7.2).
##
## Demonstrates live switching between ALL 6 World Cartridges inside a single
## stylized 3D Android shell — dynamically swapping palettes, water/sky mood,
## active pluggable modules, scheduled NPC markers, and HUD themes.

const WORLD_CATALOG := {
	"sea_of_ash_and_bronze": {
		"path": "res://../../worlds/sea_of_ash_and_bronze/world.json",
		"ground": Color(0.84, 0.72, 0.54),
		"water_shallow": Color(0.14, 0.62, 0.74, 0.92),
		"water_deep": Color(0.05, 0.24, 0.45, 0.98),
		"sun": Color(1.0, 0.92, 0.76),
		"sky": Color(0.55, 0.78, 0.95),
	},
	"canopy_of_salt_and_glass": {
		"path": "res://../../worlds/canopy_of_salt_and_glass/world.json",
		"ground": Color(0.32, 0.68, 0.46),
		"water_shallow": Color(0.18, 0.80, 0.72, 0.90),
		"water_deep": Color(0.04, 0.36, 0.42, 0.98),
		"sun": Color(0.95, 1.0, 0.88),
		"sky": Color(0.45, 0.88, 0.92),
	},
	"the_brass_concordat": {
		"path": "res://../../worlds/the_brass_concordat/world.json",
		"ground": Color(0.44, 0.38, 0.35),
		"water_shallow": Color(0.35, 0.32, 0.28, 0.94),
		"water_deep": Color(0.16, 0.14, 0.14, 0.98),
		"sun": Color(1.0, 0.78, 0.50),
		"sky": Color(0.24, 0.20, 0.28),
	},
	"the_drift_between_rings": {
		"path": "res://../../worlds/the_drift_between_rings/world.json",
		"ground": Color(0.52, 0.56, 0.58),
		"water_shallow": Color(0.20, 0.58, 0.82, 0.90),
		"water_deep": Color(0.06, 0.12, 0.22, 0.98),
		"sun": Color(0.84, 0.94, 1.0),
		"sky": Color(0.07, 0.09, 0.16),
	},
	"the_cartographers_wake": {
		"path": "res://../../worlds/the_cartographers_wake/world.json",
		"ground": Color(0.76, 0.68, 0.58),
		"water_shallow": Color(0.72, 0.80, 0.82, 0.90),
		"water_deep": Color(0.32, 0.44, 0.52, 0.98),
		"sun": Color(1.0, 0.94, 0.84),
		"sky": Color(0.68, 0.78, 0.86),
	},
	"station_meridian": {
		"path": "res://../../worlds/station_meridian/world.json",
		"ground": Color(0.86, 0.90, 0.95),
		"water_shallow": Color(0.18, 0.34, 0.42, 0.94),
		"water_deep": Color(0.05, 0.11, 0.18, 0.99),
		"sun": Color(0.65, 0.88, 0.82),
		"sky": Color(0.10, 0.18, 0.24),
	},
}

@onready var ground_mesh: MeshInstance3D = $Environment/GroundIsland
@onready var water_mesh: MeshInstance3D = $Environment/WaterPlane
@onready var sun_light: DirectionalLight3D = $Environment/SunLight
@onready var world_env: WorldEnvironment = $Environment/WorldEnvironment
@onready var title_label: Label = $HUD/TopBar/TitleLabel
@onready var status_label: Label = $HUD/TopBar/StatusLabel
@onready var world_selector: OptionButton = $HUD/TopBar/WorldSelector
@onready var log_box: RichTextLabel = $HUD/LogPanel/LogText
@onready var patron_button: Button = $HUD/BottomBar/PatronButton


func _ready() -> void:
	ChronicleRuntime.world_loaded.connect(_on_world_loaded)
	ChronicleRuntime.action_reported.connect(_on_action_reported)
	ChronicleRuntime.time_changed.connect(_on_time_changed)
	EthicalMonetization.patron_status_changed.connect(_update_patron_button)

	for world_id in WORLD_CATALOG.keys():
		world_selector.add_item(world_id)
	world_selector.item_selected.connect(_on_world_selected)
	$HUD/BottomBar/NextSlotButton.pressed.connect(func(): ChronicleRuntime.advance_time_slot())
	$HUD/BottomBar/TestActionButton.pressed.connect(_on_test_silent_action)
	patron_button.pressed.connect(func(): EthicalMonetization.purchase_remove_ads_forever())

	_update_patron_button(EthicalMonetization.is_patron)
	_load_world_by_id("sea_of_ash_and_bronze")


func _on_world_selected(index: int) -> void:
	var world_id := world_selector.get_item_text(index)
	_load_world_by_id(world_id)


func _load_world_by_id(world_id: String) -> void:
	var cfg: Dictionary = WORLD_CATALOG[world_id]
	_apply_world_palette(cfg)
	ChronicleRuntime.load_world_file(cfg["path"])


func _apply_world_palette(cfg: Dictionary) -> void:
	if ground_mesh and ground_mesh.material_override is ShaderMaterial:
		ground_mesh.material_override.set_shader_parameter("albedo_color", cfg["ground"])
	if water_mesh and water_mesh.material_override is ShaderMaterial:
		water_mesh.material_override.set_shader_parameter("shallow_color", cfg["water_shallow"])
		water_mesh.material_override.set_shader_parameter("deep_color", cfg["water_deep"])
	if sun_light:
		sun_light.light_color = cfg["sun"]
	if world_env and world_env.environment:
		world_env.environment.background_color = cfg["sky"]


func _on_world_loaded(world_id: String, manifest: Dictionary) -> void:
	title_label.text = "%s — %s" % [manifest.get("title", world_id), manifest.get("era", "")]
	var modules := ", ".join(manifest.get("enabled_modules", []))
	log_box.clear()
	log_box.append_text("[b]Loaded World:[/b] %s\n[b]Active Modules:[/b] %s\n" % [manifest.get("title", world_id), modules])


func _on_time_changed(day: int, slot: String) -> void:
	var start_loc := str(ChronicleRuntime.manifest.get("starting_location", ""))
	var npcs := ChronicleRuntime.get_scheduled_npcs_for_location(start_loc)
	status_label.text = "Day %d | %s | NPCs in Hub: %d" % [day, slot, npcs.size()]


func _on_action_reported(report: Dictionary) -> void:
	for line in report.get("logs", []):
		log_box.append_text("%s\n" % str(line))


func _on_test_silent_action() -> void:
	var verbs: Array = ChronicleRuntime.manifest.get("action_verbs", ["INSPECT"])
	var verb := str(verbs[1]) if verbs.size() > 1 else str(verbs[0])
	ChronicleRuntime.emit_action(verb, "hub_monolith", "")


func _update_patron_button(is_patron: bool) -> void:
	patron_button.text = "Patron Active (Zero Ads)" if is_patron else "Remove Ads Forever ($1.99)"
	patron_button.disabled = is_patron
