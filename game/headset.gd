class_name Headset
extends Node3D
## Shows the game in a VR headset, through OpenXR.
##
## The window then mirrors what the pilot sees. What it showed before, menu and messages, goes on a panel in
## front of the pilot. A headset can only be found while the engine starts, with `--xr-mode on`.

## The panel: how far from the eyes, and how high, metres. A menu then looks as large as a page held in the hands.
const FAR := 1.0
const HIGH := 0.85
## Nothing closer than this is drawn, metres. A head may come close to the canopy.
const NEAR := 0.05

## The pilot has put the headset on, or taken it off.
signal worn(is_worn: bool)

var on := false
## Where the head is.
var camera: XRCamera3D
## What both eyes see.
var eyes: SubViewport
var _interface: XRInterface
var _origin: XROrigin3D
var _panel: MeshInstance3D
var _pointer: CanvasLayer


## Uses the headset that the engine found. Returns false if there is none.
func start() -> bool:
	_interface = XRServer.find_interface("OpenXR")
	on = _interface != null and _interface.is_initialized()
	if not on:
		return false
	eyes = SubViewport.new()
	eyes.use_xr = true
	eyes.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	add_child(eyes)
	_origin = XROrigin3D.new()
	eyes.add_child(_origin)
	camera = XRCamera3D.new()
	camera.near = NEAR
	camera.far = 300000.0
	_origin.add_child(camera)
	_build_panel()
	_build_pointer()

	var window := get_viewport()
	window.disable_3d = true
	window.transparent_bg = true
	RenderingServer.viewport_set_update_mode(window.get_viewport_rid(), RenderingServer.VIEWPORT_UPDATE_ALWAYS)
	get_window().size_changed.connect(_fit)
	_fit()
	_interface.session_focussed.connect(func() -> void: worn.emit(true))
	_interface.session_visible.connect(func() -> void: worn.emit(false))
	# The headset gives the rhythm, not the screen.
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	return true


func _build_panel() -> void:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.disable_fog = true
	# In front of the cockpit, which would cut it.
	material.no_depth_test = true
	material.render_priority = 100
	material.albedo_texture = get_viewport().get_texture()
	material.texture_filter = BaseMaterial3D.TEXTURE_FILTER_LINEAR
	material.texture_repeat = false
	_panel = MeshInstance3D.new()
	_panel.mesh = QuadMesh.new()
	_panel.material_override = material
	_panel.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_panel.position = Vector3(0, 0.06, -FAR)
	_origin.add_child(_panel)


## The mouse's own pointer is not part of the picture.
func _build_pointer() -> void:
	_pointer = CanvasLayer.new()
	_pointer.layer = 100
	var arrow := Polygon2D.new()
	arrow.polygon = PackedVector2Array([Vector2(0, 0), Vector2(0, 22), Vector2(5, 17), Vector2(9, 25), Vector2(13, 23), Vector2(9, 15), Vector2(16, 15)])
	arrow.color = Color(1.0, 0.72, 0.30)
	_pointer.add_child(arrow)
	add_child(_pointer)


## The mirror fills the window, and the panel has its shape.
func _fit() -> void:
	var window := Vector2(get_window().size)
	var eye := size()
	var filled := eye * maxf(window.x / eye.x, window.y / eye.y)
	RenderingServer.viewport_attach_to_screen(eyes.get_viewport_rid(), Rect2((window - filled) / 2.0, filled), DisplayServer.MAIN_WINDOW_ID)
	_panel.mesh.size = Vector2(HIGH * window.x / window.y, HIGH)


## Puts the pilot in the seat, looking ahead, wherever the headset was.
func centre() -> void:
	if on:
		XRServer.center_on_hmd(XRServer.RESET_BUT_KEEP_TILT, false)


## `seat` is where the eyes are and look when the pilot sits straight. `shown` says whether there is something to
## read on the panel, and `pointing` whether the mouse can click on it.
func update(seat: Transform3D, shown: bool, pointing: bool) -> void:
	# What the window showed goes on the panel, and the window belongs to the mirror. The engine undoes this each
	# time the size of the window or of the words changes.
	RenderingServer.viewport_attach_to_screen(get_viewport().get_viewport_rid(), Rect2(), DisplayServer.INVALID_SCREEN)
	_origin.global_transform = seat.orthonormalized()
	_panel.visible = shown
	_pointer.visible = pointing
	_pointer.offset = get_viewport().get_mouse_position()


## Pixels for each eye.
func size() -> Vector2:
	return _interface.get_render_target_size()


## Half the width and height of what both eyes see together, at one metre.
func lens() -> Vector2:
	var most := Vector2.ZERO
	for i in _interface.get_view_count():
		var p := _interface.get_projection_for_view(i, size().x / size().y, NEAR, 1000.0)
		most = most.max(Vector2((1.0 + absf(p.z.x)) / p.x.x, (1.0 + absf(p.z.y)) / absf(p.y.y)))
	return most
