extends CharacterBody3D
## Mobile-first 3D Hybrid Touch Controller (Godot 4.7).
##
## Combines:
## 1. Godot 4.7's built-in `VirtualJoystick` (or WASD on desktop) for smooth movement.
## 2. Tap-to-move / Tap-to-interact 3D raycast for comfortable one-handed Android play.

@export var move_speed: float = 5.5
@export var turn_speed: float = 10.0
@export var camera_node: Camera3D

var _tap_target: Vector3 = Vector3.ZERO
var _has_tap_target: bool = false
var _joystick_input: Vector2 = Vector2.ZERO


func set_virtual_joystick_vector(vec: Vector2) -> void:
	_joystick_input = vec
	if vec.length_squared() > 0.04:
		_has_tap_target = false


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventScreenTouch and event.pressed:
		_handle_tap(event.position)
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.pressed:
		_handle_tap(event.position)


func _handle_tap(screen_pos: Vector2) -> void:
	var cam := camera_node if camera_node != null else get_viewport().get_camera_3d()
	if cam == null:
		return

	var ray_origin := cam.project_ray_origin(screen_pos)
	var ray_dir := cam.project_ray_normal(screen_pos)
	var query := PhysicsRayQueryParameters3D.create(ray_origin, ray_origin + ray_dir * 80.0)
	var hit := get_world_3d().direct_space_state.intersect_ray(query)
	if hit.is_empty():
		return

	var collider: Object = hit.get("collider")
	if collider != null and collider.has_method(&"on_player_interact"):
		collider.call(&"on_player_interact")
		_has_tap_target = false
	else:
		_tap_target = hit["position"]
		_tap_target.y = global_position.y
		_has_tap_target = true


func _physics_process(delta: float) -> void:
	var input_dir := _joystick_input
	if input_dir.length_squared() < 0.01:
		var kb := Input.get_vector("ui_left", "ui_right", "ui_up", "ui_down")
		input_dir = kb

	var move_vec := Vector3.ZERO
	if input_dir.length_squared() > 0.01:
		move_vec = Vector3(input_dir.x, 0.0, input_dir.y).normalized() * move_speed
	elif _has_tap_target:
		var diff := _tap_target - global_position
		diff.y = 0.0
		if diff.length() < 0.35:
			_has_tap_target = false
		else:
			move_vec = diff.normalized() * move_speed

	velocity.x = move_vec.x
	velocity.z = move_vec.z
	if not is_on_floor():
		velocity.y -= 18.0 * delta
	else:
		velocity.y = 0.0

	move_and_slide()

	if move_vec.length_squared() > 0.05:
		var target_yaw := atan2(-move_vec.x, -move_vec.z)
		rotation.y = lerp_angle(rotation.y, target_yaw, turn_speed * delta)
