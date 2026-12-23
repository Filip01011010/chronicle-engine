extends Node
## Autoload singleton: `QualityScaler`
##
## Auto-tunes Godot 4.7 GLES3 / Mobile rendering parameters across budget,
## mid-range, and flagship Android devices to avoid thermal throttling.

enum Tier { LOW, MEDIUM, HIGH }

var current_tier: Tier = Tier.MEDIUM


func _ready() -> void:
	current_tier = _detect_device_tier()
	apply_tier(current_tier)


func _detect_device_tier() -> Tier:
	if not OS.has_feature("android"):
		return Tier.HIGH

	var gpu := RenderingServer.get_video_adapter_name().to_lower()
	var mem_mb := int(OS.get_memory_info().get("physical", 4_000_000_000) / (1024 * 1024))

	if mem_mb <= 3500 or gpu.contains("mali-g52") or gpu.contains("adreno 5") or gpu.contains("powervr"):
		return Tier.LOW
	if mem_mb >= 7500 or gpu.contains("adreno 7") or gpu.contains("immortalis") or gpu.contains("xclipse"):
		return Tier.HIGH
	return Tier.MEDIUM


func apply_tier(tier: Tier) -> void:
	current_tier = tier
	var vp := get_viewport()
	match tier:
		Tier.LOW:
			Engine.max_fps = 30
			if vp:
				vp.msaa_3d = Viewport.MSAA_DISABLED
				vp.scaling_3d_scale = 0.75
		Tier.MEDIUM:
			Engine.max_fps = 60
			if vp:
				vp.msaa_3d = Viewport.MSAA_2X
				vp.scaling_3d_scale = 0.90
		Tier.HIGH:
			Engine.max_fps = 60
			if vp:
				vp.msaa_3d = Viewport.MSAA_4X
				vp.scaling_3d_scale = 1.0
	print("[QualityScaler] Applied Android tier: %s (FPS cap: %d)" % [Tier.keys()[tier], Engine.max_fps])
