class_name LightningView
extends Node3D
## Shows the lightning of storms: clouds that light up from inside, and the channels that leave them.
##
## A flash is a few strokes along the same channel, about a fifteenth of a second apart. Clouds that flicker as fast,
## or more than three times each second, can make people with epilepsy ill. Here, a flash lights them up once, and
## there are never more than that. Only the thin channel flickers.

## Seconds between strokes, and how long the light of a channel and that of a cloud last.
const APART := 0.065
const LASTS := 0.03
const GLOWS := 0.16
## Seconds from one flash to the next, at least.
const REST := 0.4
## How bright a cloud gets next to a flash, compared with the light of the sky. By eye.
const BRIGHT := 3.0
## At most so many at a time, see `storm_flashes` in clouds.gdshader.
const MOST := 4

## Those that shine now: since when, seconds, moments of their strokes, where from the eye, and what shows the channel.
var _flashes: Array[Dictionary] = []
var _hour := NAN
var _rested := REST


## Lets some time pass, and returns where clouds light up: east, north and height, metres, and how much.
func update(flight: GliderFlight, terrain: Terrain, view: StormView, some: bool, eye: Vector3, ear: Vector3, visibility: float, sound: CockpitAudio, delta: float) -> PackedVector4Array:
	var hour: float = flight.readings().get("hour", 0.0)
	# Time may stand still, or jump.
	var passed := (hour - _hour) * 3600.0
	_hour = hour
	if some and passed > 0.0 and passed < 2.0:
		for strike in view.strikes(flight, terrain, eye, passed):
			_add(strike, visibility)
			if sound:
				sound.thunder(strike.channel, ear)
	_rested += delta
	var shown := PackedVector4Array()
	for flash in _flashes:
		flash.age += delta
		var channel := 0.0
		for stroke: float in flash.strokes:
			var since: float = flash.age - stroke
			if since > 0.0:
				channel += exp(-since / LASTS)
		var glow := minf(flash.age / 0.04, 1.0) * exp(-maxf(flash.age - flash.strokes[-1], 0.0) / GLOWS) * (0.92 + 0.08 * minf(channel, 1.0))
		flash.over = flash.age > flash.strokes[-1] + 5.0 * GLOWS
		if flash.mesh:
			(flash.mesh.material_override as ShaderMaterial).set_shader_parameter("bright", minf(channel, 1.0) + 0.15 * glow)
		shown.append(Vector4(flash.from.x, flash.from.y, flash.from.z, glow * BRIGHT * flash.strength))
	for flash in _flashes:
		if flash.over and flash.mesh:
			flash.mesh.queue_free()
	_flashes = _flashes.filter(func(flash: Dictionary) -> bool: return not flash.over)
	shown.resize(MOST)
	return shown


func _add(strike: Dictionary, visibility: float) -> void:
	if _flashes.size() >= MOST or _rested < REST:
		return
	_rested = 0.0
	var strokes := [0.0]
	for i in randi_range(0, 3) if strike.grounded else 1:
		strokes.append(strokes[-1] + APART * randf_range(0.7, 1.8))
	_flashes.append({
		age = 0.0, strokes = strokes, from = strike.from, over = false, strength = randf_range(0.5, 1.0),
		mesh = _channel(strike, visibility),
	})


## Ribbons along the channel and its branches, or nothing if clouds hide them.
func _channel(strike: Dictionary, visibility: float) -> MeshInstance3D:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	var any := false
	var ways: Array = strike.ways
	for w in ways.size():
		var points: PackedVector3Array = ways[w]
		var seen: PackedFloat32Array = strike.seen[w]
		# Branches are fainter, and fade towards their ends.
		var strong := 1.0 if w == 0 else 0.35
		for i in points.size() - 1:
			if maxf(seen[i], seen[i + 1]) < 0.01:
				continue
			any = true
			tool.set_normal((points[i + 1] - points[i]).normalized())
			for corner: Vector2i in [Vector2i(0, -1), Vector2i(0, 1), Vector2i(1, 1), Vector2i(0, -1), Vector2i(1, 1), Vector2i(1, -1)]:
				var k := i + corner.x
				var fades := 1.0 if w == 0 else 1.0 - k / float(points.size())
				tool.set_uv(Vector2(corner.y, 0.0))
				tool.set_color(Color(1.0, 1.0, 1.0, seen[k] * strong * fades))
				tool.add_vertex(points[k] - points[0])
	if not any:
		return null
	var shown := MeshInstance3D.new()
	shown.mesh = tool.commit()
	var material := ShaderMaterial.new()
	material.shader = preload("res://lightning.gdshader")
	material.set_shader_parameter("visibility", visibility)
	# After the clouds, which would hide it.
	material.render_priority = -90
	shown.material_override = material
	shown.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(shown)
	shown.global_position = ways[0][0]
	return shown
