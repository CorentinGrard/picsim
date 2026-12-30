class_name SeatMirror
extends SubViewport
## A picture of everything in the cockpit from straight above, without any light: what the canopy mirrors to the pilot. It is only
## taken when the view from the seat opens, so that it costs nothing in flight.

## Only what is also on this layer is in the picture. The shaders know by it that they shall leave out the light: see `SEAT_MIRROR`
## in around.gdshaderinc.
const LAYER := 1 << 10
## How much it shows across, metres, and its length in pixels.
const WIDE := 0.96
const LONG := 768
## Looks down, with the nose at the upper edge.
const DOWN := Basis(Vector3.RIGHT, Vector3.FORWARD, Vector3.UP)

var _camera := Camera3D.new()
var _seen_from: Transform3D
var _of: Node3D


## `of` holds the parts of the glider. `from` and `to`: where the canopy begins and ends aft. `top`: higher than all that is below it.
func _init(of: Node3D, from: float, to: float, top: float) -> void:
	_of = of
	var long := to - from
	size = Vector2i(roundi(WIDE / long * LONG), LONG)
	transparent_bg = true
	msaa_3d = Viewport.MSAA_4X
	debug_draw = Viewport.DEBUG_DRAW_UNSHADED
	positional_shadow_atlas_size = 0
	render_target_update_mode = SubViewport.UPDATE_DISABLED
	var plain := Environment.new()
	plain.background_mode = Environment.BG_COLOR
	plain.background_color = Color(0, 0, 0, 0)
	plain.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	plain.ambient_light_color = Color.WHITE
	_camera.environment = plain
	_camera.cull_mask = LAYER
	_camera.set_orthogonal(long, 0.02, 3.0)
	_seen_from = Transform3D(DOWN, Vector3(0, top + 0.1, (from + to) / 2.0))
	add_child(_camera)


## Takes it again, at the end of this frame.
func take() -> void:
	render_target_update_mode = SubViewport.UPDATE_ONCE
	if not RenderingServer.frame_pre_draw.is_connected(_aim):
		RenderingServer.frame_pre_draw.connect(_aim, CONNECT_ONE_SHOT)


## A viewport is not a place in the world, so its camera does not move with the glider.
func _aim() -> void:
	if is_inside_tree() and _of.is_inside_tree():
		RenderingServer.camera_set_transform(_camera.get_camera_rid(), _of.global_transform * _seen_from)
