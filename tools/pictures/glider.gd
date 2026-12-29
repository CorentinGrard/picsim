extends SceneTree
## Photographs the Twin III of the game on nothing, for the icon and the start picture. See pictures.py.

## Heading (0 flies away, 90 to the right), pitch and bank, and from how far above it is seen, degrees. An icon is small:
## there, `span` keeps only a part of the span, and `high` makes the hull thicker.
const POSES := {
	start = {turned = [24.0, 5.0, -26.0], above = 16.0, span = 1.0, high = 1.0, sun = Vector3(-28, 18, 0)},
	icon = {turned = [44.0, 16.0, 45.0], above = 10.0, span = 0.5, high = 1.2, sun = Vector3(-10, 30, 0)}}
const SPAN := 18.0
const LENS := 24.0


func _initialize() -> void:
	_run()


func _run() -> void:
	await process_frame
	var flight := GliderFlight.new()
	flight.choose("twin3", 170.0, 0.0)
	var view := SubViewport.new()
	view.size = Vector2i(2000, 1400)
	view.transparent_bg = true
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	root.add_child(view)
	GliderPictures.light(view)
	view.msaa_3d = Viewport.MSAA_8X
	var sun: DirectionalLight3D = view.find_children("*", "DirectionalLight3D", true, false)[0]
	sun.light_energy = 1.5
	var model := GliderModel.new()
	view.add_child(model)
	model.build(flight, false)
	var camera := Camera3D.new()
	camera.fov = LENS
	camera.keep_aspect = Camera3D.KEEP_WIDTH
	view.add_child(camera)
	for name: String in POSES:
		var pose: Dictionary = POSES[name]
		var turned := Basis(Vector3.UP, deg_to_rad(-pose.turned[0])) * Basis(Vector3.RIGHT, deg_to_rad(pose.turned[1])) * Basis(Vector3.FORWARD, deg_to_rad(pose.turned[2]))
		model.basis = turned * Basis.from_scale(Vector3(pose.span, pose.high, 1.0))
		var above := deg_to_rad(pose.above)
		var away: float = maxf(SPAN * pose.span, 9.0) * 0.56 / tan(deg_to_rad(LENS / 2.0))
		camera.look_at_from_position(Vector3(0, sin(above), cos(above)) * away, Vector3.ZERO)
		sun.rotation_degrees = pose.sun
		view.render_target_update_mode = SubViewport.UPDATE_ONCE
		for i in 3:
			await RenderingServer.frame_post_draw
		view.get_texture().get_image().save_png(OS.get_cmdline_user_args()[0].path_join(name + ".png"))
	quit()
