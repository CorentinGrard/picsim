class_name GliderModel
extends Node3D
## Draws any glider from `data/shapes.csv`, the same shapes that the simulation flies, seen from outside and from
## the front seat.
##
## Built around the datum (wing leading edge at the root): x to the right, y up, z to the rear.

const AIRBRAKE_HEIGHT := 0.127
## As dark as leaves room for the sun: a screen shows nothing brighter than white, and real white paint is never flat.
const COLOURS := {
	white = Color(0.805, 0.805, 0.795), cream = Color(0.83, 0.76, 0.58), red = Color(0.60, 0.045, 0.035), blue = Color(0.035, 0.10, 0.36),
	yellow = Color(0.90, 0.62, 0.02), orange = Color(0.86, 0.27, 0.015), silver = Color(0.70, 0.71, 0.73), grey = Color(0.50, 0.51, 0.51),
	wood = Color(0.50, 0.29, 0.12),
}
## How dull the paint is.
const ROUGH := {wood = 0.36, metal = 0.30, glass = 0.15, late = 0.09}
## How far its surface waves, as a slope.
const WAVES := {wood = 0.012, metal = 0.010, glass = 0.0045, late = 0.0022}
## Thickness of the wing compared with its chord.
const THICK := {wood = 0.155, metal = 0.16, glass = 0.165, late = 0.14}
## Where ailerons, flaps and elevators start, compared with the chord.
const HINGE := {wood = 0.76, metal = 0.78, glass = 0.82, late = 0.85}
const ELEVATOR := {wood = 0.55, metal = 0.6, glass = 0.7, late = 0.74}
const SHADER := preload("res://glider.gdshader")
## Ice on the wing, mm, with which the canopy would be white. Estimated: pilots lose sight within minutes.
const FROSTED := 2.0
## Water that arrives (`wets` of the readings) when drops on the canopy join and run off as often as they can: as in a
## thick cloud. By eye.
const STREAMS := 0.05
## Metres, as in drops.gdshader.
const PIECE := 0.15

## Whether it stands on a page, which has a light of its own, instead of flying below the sky.
@export var studio := true
var cockpit: Cockpit
## Hull and cockpit of its own, if this glider has them: see `Detail`.
var detailed: Node3D
## Draws every glider from its outlines alone. For the tool that makes the detailed models from them.
static var only_outlines := false
var _eye := Vector3.ZERO
var _yarn: Array[ShaderMaterial] = []
## Everything except the wings and the yaw string: what a real cockpit replaces.
var _hull: Array[GeometryInstance3D] = []
## Closed canopy, if there is one.
var _canopy: GeometryInstance3D
## The same glass from inside, or the windshield, with the drops on it.
var _wet_glass: GeometryInstance3D
## The same from inside, with what it reflects.
var _clear_glass: GeometryInstance3D
var _glazing: Mesh
var _drops := ShaderMaterial.new()
## Whether the camera is behind that glass, and how much rain and frost there is on it, from 0 to 1.
var _behind_glass := false
var _wet := 0.0
var _frost := 0.0
var _body: Node3D
## The person whose eyes are used, and what surrounds them, for those who look from outside.
var _pilot: Node3D
## Where the pieces of a person go.
var _person: Node3D
var _wheels: Array[Node3D] = []
var _doors: Node3D
var _shape: Dictionary
var _look: Dictionary
var _rings: PackedVector4Array
var _half := 7.5
var _bending: Array[ShaderMaterial] = []
var _brakes: Array[ShaderMaterial] = []
var _brake_plates: Array[MeshInstance3D] = []
## Parts that turn on a hinge: material, and how many radians for the full travel.
var _ailerons: Array[Array] = []
var _flaps: Array[Array] = []
var _elevators: Array[Array] = []
var _rudder: Array = []
## How far the main wheel is folded away, from 0 to 1.
var _folded := 0.0
var _driven := 0.0
## How many set off in each `PIECE` of that way, from 0 to 1, the newest first.
var _setting_off := PackedFloat32Array()
var _drop_time := 0.0


## Draws the glider that `flight` has chosen, instead of the one before. `panel` holds its instruments, else it has those that it
## was delivered with.
func build(flight: GliderFlight, with_cockpit := true, panel: InstrumentPanel = null) -> void:
	if _body:
		_body.free()
	for list: Array in [_yarn, _wheels, _bending, _brakes, _brake_plates, _ailerons, _flaps, _elevators, _rudder]:
		list.clear()
	cockpit = null
	detailed = null
	_wet_glass = null
	_clear_glass = null
	_doors = null
	_shape = flight.shape()
	_look = flight.look()
	_rings = _look.rings
	_body = Node3D.new()
	_body.position = flight.datum()
	add_child(_body)
	_place_eye()
	_canopy = null
	if Detail.exists(_shape.id) and not only_outlines:
		_add_detailed_hull()
	else:
		_add_hull()
	var before := _body.get_child_count()
	_add_wings(flight)
	var wings := _body.get_children().slice(before)
	_add_tail()
	_add_wheels(flight)
	if not detailed:
		_add_people()
	_hull.clear()
	for part in _body.get_children():
		if not wings.has(part):
			_hull.append_array(part.find_children("*", "GeometryInstance3D", true, false))
			if part is GeometryInstance3D:
				_hull.append(part)
	if with_cockpit:
		cockpit = ModelCockpit.new() if detailed else Cockpit.new()
		_body.add_child(cockpit)
		cockpit.position.x = _eye.x
		cockpit.build(flight, self, panel if panel else Panels.as_delivered(_shape.id))
		# Not a part of the hull, which throws a shadow.
		_drops.shader = preload("res://drops.gdshader")
		# Over the glass of the dials, and never before the clouds.
		_drops.render_priority = 10
		_wet_glass = _add(_glazing, _drops)
		_wet_glass.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		_wet_glass.visible = false
		_setting_off.resize(32)
		_setting_off.fill(0.0)
		var glass := _wet_glass.get_aabb()
		_drops.set_shader_parameter("glass", Vector2(glass.position.z, glass.size.z))
		if not _look.open:
			var inner := ShaderMaterial.new()
			inner.shader = preload("res://perspex_inside.gdshader")
			inner.render_priority = 9
			var edges: PackedVector2Array = _look.glass
			inner.set_shader_parameter("sill", Vector4(edges[0].y, edges[-1].y, edges[0].x, edges[-1].x))
			inner.set_shader_parameter("eyes", _eye)
			inner.set_shader_parameter("worn", {wood = 0.8, metal = 0.8, glass = 0.6, late = 0.35}[_shape.build])
			_clear_glass = _add(_glazing, inner)
			_clear_glass.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			_clear_glass.visible = false
		_add_yarn(flight)
	# Lit by its own sun, which clouds dim where the glider is.
	for part: VisualInstance3D in _body.find_children("*", "VisualInstance3D", true, false):
		part.layers = 2
	_folded = 1.0 if flight.wheel_up else 0.0
	_show_controls(flight)


## Transform of the pilot's eye, before looking around, relative to the centre of gravity.
func eye() -> Vector3:
	return _body.position + _eye


## The same from the datum, for the cockpit, which has its own middle where two sit side by side.
func seat() -> Vector3:
	return Vector3(0, _eye.y, _eye.z)


## How far the board is from the eye, forwards, and how far below it its middle lies, metres.
func board_from_eye() -> Vector2:
	if _look.open:
		# Behind the windshield.
		var ahead := clampf(_eye.z - _look.glass[0].x - 0.05, 0.38, 0.60)
		return Vector2(ahead, _eye.y - _ring(_eye.z - ahead).y + 0.09)
	return Vector2(0.60, 0.335)


## Whether the camera is in the pilot's head, and whether that head sits in a real cockpit, which needs no other
## around it. The hull then only throws its shadow.
func set_inside(is_inside: bool, real_cockpit := false) -> void:
	if _pilot:
		_pilot.visible = not is_inside
	# Seen from inside, it is another one. A head in a headset may go through it.
	if _canopy:
		_canopy.visible = not is_inside
	_behind_glass = is_inside and not real_cockpit
	if _clear_glass:
		_clear_glass.visible = _behind_glass
	for part in _hull:
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY if is_inside and real_cockpit else GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	if cockpit:
		cockpit.set_shown(is_inside, real_cockpit)
		if cockpit is ModelCockpit:
			cockpit.set_inside(is_inside)


## Middle, half width and half height of the hull at a distance aft of the datum.
func hull_at(aft: float) -> Vector3:
	var r := _ring(aft)
	return Vector3((r.y + r.z) / 2.0, r.w, (r.y - r.z) / 2.0)


## The same around the pilot's seat only.
func room_at(aft: float) -> Vector3:
	return hull_at(aft) - Vector3(0, absf(_eye.x), 0)


## Height of the lower edge of the canopy, or of the opening.
func sill_at(aft: float) -> float:
	var glass: PackedVector2Array = _look.glass
	if _look.open:
		return _ring(aft).y - 0.11 * smoothstep(glass[0].x, glass[0].x + 0.08, aft) * (1.0 - smoothstep(glass[1].x - 0.08, glass[1].x, aft))
	for i in glass.size() - 1:
		if aft <= glass[i + 1].x:
			return lerpf(glass[i].y, glass[i + 1].y, clampf(inverse_lerp(glass[i].x, glass[i + 1].x, aft), 0.0, 1.0))
	return glass[-1].y


## Lower edge of the canopy.
func edge() -> PackedVector2Array:
	return _look.glass


## Half the width of the hull at this height.
func half_width_at(aft: float, height: float) -> float:
	var here := hull_at(aft)
	var power := _power(aft)
	var up := clampf(absf(height - here.x) / maxf(here.z, 0.001), 0.0, 1.0)
	return here.y * pow(1.0 - pow(up, power), 1.0 / power)


## Sections of the hull are round (2) at the nose, then as flat as this hull is.
func _power(aft: float) -> float:
	return 2.15 + 4.5 * _look.boxy * smoothstep(0.0, 0.9, aft - _rings[0].x)


func update(readings: Dictionary, instruments: Dictionary, flight: GliderFlight, delta: float) -> void:
	if cockpit:
		cockpit.update(readings, instruments, flight)
		var yarn := flight.yarn()
		for material in _yarn:
			material.set_shader_parameter("points", yarn)
	var pushed := flight.wheels_pushed()
	_folded = move_toward(_folded, 1.0 if flight.wheel_up else 0.0, delta / 1.5)
	for i in _wheels.size():
		var wheel: Dictionary = _wheels[i].get_meta("wheel")
		var up: float = pushed[i] if i < pushed.size() else 0.0
		_wheels[i].position.y = wheel.middle.y + up
		_wheels[i].rotation.y = -deg_to_rad(wheel.steering * flight.rudder)
	if _shape.folds:
		_wheels[0].position.y += _folded * 0.36
		_wheels[0].visible = _folded < 0.95
		if _doors:
			_doors.visible = _folded < 0.95
	_show_controls(flight)
	_show_drops(readings, delta)


## Lets rain and frost gather on the canopy, and dry again.
func _show_drops(readings: Dictionary, delta: float) -> void:
	if not _wet_glass:
		return
	_wet = readings.get("wet", 0.0)
	_frost = clampf(readings.get("ice", 0.0) / FROSTED, 0.0, 0.9)
	# Drops that ran off while nobody looked must not come back.
	var wets: float = readings.get("wets", 0.0)
	var arrives := minf(wets / STREAMS, 1.0)
	var fast: float = readings.airspeed / 100.0
	var driven := _driven + delta * (0.03 + 0.25 * fast * fast)
	for i in mini(floori(driven / PIECE) - floori(_driven / PIECE), _setting_off.size()):
		_setting_off.insert(0, 0.0)
		_setting_off.resize(_setting_off.size() - 1)
	_setting_off[0] = _wet * arrives
	_driven = fmod(driven, 6000.0 * PIECE)
	_drop_time = fmod(_drop_time + delta * arrives, 1000.0)
	_wet_glass.visible = _behind_glass and (_wet > 0.005 or _frost > 0.01)
	if not _wet_glass.visible:
		return
	_drops.set_shader_parameter("wet", _wet)
	_drops.set_shader_parameter("frost", _frost)
	_drops.set_shader_parameter("driven", _driven)
	_drops.set_shader_parameter("setting_off", _setting_off)
	_drops.set_shader_parameter("time", _drop_time)
	var light := get_world_3d().environment.ambient_light_color if get_world_3d().environment else Color.WHITE
	_drops.set_shader_parameter("above", Vector3(light.r, light.g, light.b))
	_drops.set_shader_parameter("below", 0.35 * Vector3(light.r, light.g, light.b))


func _show_controls(flight: GliderFlight) -> void:
	var bent := flight.bent()
	for material in _bending:
		material.set_shader_parameter("bent_left", bent[0])
		material.set_shader_parameter("bent_right", bent[1])
	var droop := deg_to_rad(flight.flaps)
	for part in _flaps:
		part[0].set_shader_parameter("turned", -droop)
	for part in _ailerons:
		# The one that rises moves further than the one that goes down.
		var up: float = flight.aileron * part[1]
		part[0].set_shader_parameter("turned", deg_to_rad(20.0 if up > 0.0 else 13.0) * up - 0.6 * droop)
	for part in _elevators:
		part[0].set_shader_parameter("turned", part[1] * flight.elevator)
	if not _rudder.is_empty():
		_rudder[0].set_shader_parameter("turned", -deg_to_rad(28.0) * flight.rudder)
	for material in _brakes:
		material.set_shader_parameter("moved", Vector3(0, AIRBRAKE_HEIGHT * flight.airbrakes, 0))
	for plate in _brake_plates:
		plate.visible = flight.airbrakes > 0.01


func _place_eye() -> void:
	var glass: PackedVector2Array = _look.glass
	var last := glass[-1].x
	if _look.open:
		_eye = Vector3(-_side_by_side(), _ring(last).y + 0.17, last - 0.10)
	else:
		var back := last - 0.34
		var beside := _side_by_side()
		if _shape.seats > 1 and beside == 0.0:
			back -= 1.08
		# Room for the board and the legs.
		back = maxf(back, glass[0].x + 0.72)
		_eye = Vector3(-beside, _ring(back).y - (0.15 if _shape.seats > 1 else 0.125), back)


## Distance of each seat from the middle where two people sit side by side: in the widest hulls.
func _side_by_side() -> float:
	var wide := 0.0
	for r in _rings:
		wide = maxf(wide, r.w)
	return 0.25 if _shape.seats > 1 and wide > 0.45 else 0.0


# --- Hull -----------------------------------------------------------------------------------------------

func _add_detailed_hull() -> void:
	var paint := _painted(_look.paint[0])
	paint.set_shader_parameter("seam_at", -1.0)
	if "s" in _look.trim:
		# From the tip of the nose to the wing, as on many of them.
		paint.set_shader_parameter("band_from", Vector3(-2.45, -0.166, -0.156))
		paint.set_shader_parameter("band_to", Vector3(0.02, -0.100, -0.038))
	var trim := _painted(_look.paint[2])
	trim.set_shader_parameter("seam_at", -1.0)
	var clear := _perspex()
	detailed = Detail.open(_shape.id, {paint = paint, trim = trim, glass = clear})
	_body.add_child(detailed)
	_canopy = detailed.find_child("glass")
	_canopy.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_glazing = (_canopy as MeshInstance3D).mesh


## Distance aft, top, bottom and half width.
func _ring(aft: float) -> Vector4:
	var low := 0
	var high := _rings.size() - 1
	if aft <= _rings[0].x:
		return _rings[0]
	if aft >= _rings[high].x:
		return _rings[high]
	while high - low > 1:
		var middle := (low + high) >> 1
		if _rings[middle].x <= aft:
			low = middle
		else:
			high = middle
	return _rings[low].lerp(_rings[high], inverse_lerp(_rings[low].x, _rings[high].x, aft))


## Where the hull ends and the rudder starts.
func _stern() -> float:
	var fin: PackedVector2Array = _look.fin
	if fin.size() < 4 or _rudder_on_top():
		return _rings[-1].x
	# Half way up the hull, where the hinge may already lean back.
	var foot := _hinge_foot()
	var top := fin[2].lerp(fin[1], _look.rudder)
	var r := _ring(foot.x)
	return minf(lerpf(foot.x, top.x, inverse_lerp(foot.y, top.y, (r.y + r.z) / 2.0)) + 0.01, _rings[-1].x)


## Whether the rudder stands on the hull, which then goes on below it.
func _rudder_on_top() -> bool:
	var heel: Vector2 = _look.fin[3]
	return heel.y > _ring(heel.x).y - 0.10


func _hinge_foot() -> Vector2:
	var fin: PackedVector2Array = _look.fin
	var aft: float = lerpf(fin[3].x, fin[0].x, _look.rudder)
	return Vector2(aft, fin[3].y - 0.02 if _rudder_on_top() else minf(fin[3].y, _ring(aft).z + 0.02))


func _add_hull() -> void:
	var glass: PackedVector2Array = _look.glass
	var from := glass[0].x
	var to := glass[-1].x
	# Rings, closer where the edge of the canopy moves fast.
	var at: Array[float] = []
	var stern := _stern()
	for r in _rings:
		if r.x < stern - 0.01:
			at.append(r.x)
	at.append(stern)
	for i in glass.size() - 1:
		var steps := clampi(ceili(maxf(glass[i + 1].x - glass[i].x, absf(glass[i + 1].y - glass[i].y)) / 0.03), 4, 24)
		for k in steps + 1:
			at.append(lerpf(glass[i].x, glass[i + 1].x, k / float(steps)))
	var posts: PackedFloat64Array = _look.posts
	for post in posts:
		at.append(post - 0.022)
		at.append(post + 0.022)
	if _look.open:
		for k in 9:
			at.append(from + 0.01 * k)
			at.append(to - 0.01 * k)
	at.sort()
	var rings: Array[float] = [at[0]]
	for aft in at:
		if aft - rings[-1] > 0.0015:
			rings.append(aft)

	var shell := Shell.new()
	var panes := Shell.new()
	var long := rings[-1] - rings[0]
	for i in rings.size():
		var aft := rings[i]
		var glazed := aft >= from - 0.0005 and aft <= to + 0.0005
		_add_ring(shell, aft, sill_at(aft) if glazed else INF, false, (aft - rings[0]) / long)
		if i > 0:
			shell.join_last_two()
	shell.close(Vector3.BACK)
	if not _look.open:
		var before := -1.0
		for aft in rings:
			if aft < from - 0.0005 or aft > to + 0.0005:
				continue
			var framed := false
			for post in posts:
				framed = framed or absf((aft + before) / 2.0 - post) < 0.022
			if before > -99.0 and before >= from - 0.0005:
				var skin := shell if framed else panes
				for ring: float in [before, aft]:
					_add_ring(skin, ring, sill_at(ring), true, (ring - rings[0]) / long)
				skin.join_last_two()
			before = aft
	var paint := _painted(_look.paint[0])
	paint.set_shader_parameter("seam_at", 0.03)
	if "n" in _look.trim:
		paint.set_shader_parameter("nose_to", from - 0.03 if not _look.open else rings[0] + 0.35)
		paint.set_shader_parameter("nose_top", _ring(from).y)
	paint.set_shader_parameter("stripe", "s" in _look.trim)
	var mesh := shell.commit()
	_add(mesh, paint)
	var inside := _plain(Color(0.20, 0.205, 0.21) if _shape.build != "wood" else Color(0.30, 0.22, 0.13), 0.95)
	inside.cull_mode = BaseMaterial3D.CULL_FRONT
	_add(mesh, inside)
	var clear := _perspex()
	if _look.open:
		_add_windshield(clear)
	else:
		var glazing := panes.commit()
		_canopy = _add(glazing, clear)
		_glazing = glazing
	# A wall behind the seats.
	var wall := Shell.new()
	_add_ring(wall, to - 0.01, INF, false, 0.0)
	wall.close(Vector3.FORWARD)
	_add(wall.commit(true), _plain(Color(0.16, 0.165, 0.17), 0.95))


## Points around the hull. `above`: from one edge of the canopy over the top to the other; else, below it.
func _add_ring(skin: Shell, aft: float, sill: float, above: bool, along: float) -> void:
	var parts := 20 if above else 44
	var r := _ring(aft)
	var ahead := _ring(aft - 0.01)
	var behind := _ring(aft + 0.01)
	var step := maxf(behind.x - ahead.x, 0.001)
	var middle := (r.y + r.z) / 2.0
	var tall := maxf((r.y - r.z) / 2.0, 0.0005)
	var wide := maxf(r.w, 0.0005)
	var rises := ((behind.y + behind.z) - (ahead.y + ahead.z)) / 2.0 / step
	var grows := ((behind.y - behind.z) - (ahead.y - ahead.z)) / 2.0 / step
	var widens := (behind.w - ahead.w) / step
	var power := _power(aft)
	var edge := PI / 2.0
	if sill < r.y:
		var up := clampf((sill - middle) / tall, -1.0, 1.0)
		edge = asin(pow(absf(up), power / 2.0) * signf(up))
	skin.start()
	for k in parts + 1:
		var part := k / float(parts)
		var angle := lerpf(edge, PI - edge, part) if above else lerpf(PI - edge, TAU + edge, part)
		var c := cos(angle)
		var s := sin(angle)
		c = signf(c) * pow(absf(c), 2.0 / power)
		s = signf(s) * pow(absf(s), 2.0 / power)
		var out := signf(c) * pow(absf(c), power - 1.0) / wide
		var up := signf(s) * pow(absf(s), power - 1.0) / tall
		var normal := Vector3(out, up, -(out * c * widens + up * (rises + s * grows)))
		var height := middle + s * tall
		# Without a canopy, nowhere near its edge.
		var below := sill - height if sill < r.y + 0.001 and not above else 1.0
		skin.add(Vector3(c * wide, height, aft), normal.normalized(), Vector2(along, (height - r.z) / maxf(r.y - r.z, 0.01)), Vector2(below, 0))


## Clear acrylic glass, seen from outside.
func _perspex() -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = preload("res://perspex.gdshader")
	material.set_shader_parameter("studio", studio)
	return material


func _add_windshield(material: Material) -> void:
	var glass: PackedVector2Array = _look.glass
	var skin := Shell.new()
	for row in 7:
		var up := row / 6.0
		skin.start()
		for k in 17:
			var turn := lerpf(-1.25, 1.25, k / 16.0)
			var foot := glass[0].x + 0.20 - 0.20 * cos(turn)
			var r := _ring(foot)
			var across := sin(turn) * r.w * 0.80
			var base := (r.y + r.z) / 2.0 + (r.y - r.z) / 2.0 * sqrt(maxf(1.0 - 0.6 * pow(sin(turn), 4.0), 0.0))
			skin.add(Vector3(across * (1.0 - 0.18 * up), base - 0.01 + 0.24 * up * (0.45 + 0.55 * cos(turn)), foot + 0.20 * up),
				Vector3(sin(turn), 0.5, -cos(turn)).normalized(), Vector2.ZERO, Vector2.ONE)
		if row > 0:
			skin.join_last_two()
	var glazing := skin.commit()
	_add(glazing, material)
	_glazing = glazing


# --- Wings ----------------------------------------------------------------------------------------------

func _add_wings(flight: GliderFlight) -> void:
	var wing := flight.wing_shape()
	_half = wing[-1].x
	var thick: float = THICK[_shape.build]
	var hinge: float = HINGE[_shape.build]
	var rises: PackedVector2Array = _look.rises
	var braced: bool = not _look.strut.is_empty()
	var height := func(out: float) -> float:
		for i in rises.size() - 1:
			if out <= rises[i + 1].x:
				return lerpf(rises[i].y, rises[i + 1].y, inverse_lerp(rises[i].x, rises[i + 1].x, out))
		return rises[-1].y
	# On top of the hull, or through its sides.
	var over := 0.5 * thick * wing[0].y > _ring(0.35 * wing[0].y).y - 0.03
	var root := 0.0 if over else 0.86 * _ring(wing[0].y).w
	var side := 0.0 if over else _ring(0.25 * wing[0].y).w
	var tip := _half * (0.955 if _look.round_tips else 0.992)
	# How far the ends are turned down, and from where on.
	const DROOP := 0.10
	var droops := _half - 0.42

	# Sections at every place where something starts or ends, and enough others to bend smoothly.
	var ailerons: Vector2 = _shape.ailerons
	var brakes: Vector2 = _shape.airbrakes
	var places: Array[float] = [root, ailerons.x, ailerons.y, brakes.x, brakes.y, tip]
	for w in wing:
		places.append(w.x)
	for r in rises:
		places.append(r.x)
	for i in 25:
		places.append(lerpf(root, tip, i / 24.0))
	if not over:
		for i in 6:
			places.append(side + 0.03 * i)
	for i in 7:
		places.append(lerpf(tip, _half, sin(i / 6.0 * PI / 2.0)))
	if _look.tips_down:
		for i in 9:
			places.append(lerpf(droops, tip, i / 9.0))
	places.sort()

	for hand: float in [-1.0, 1.0]:
		var section := func(out: float) -> Section:
			var w := wing[-1]
			for i in wing.size() - 1:
				if out <= wing[i + 1].x:
					w = wing[i].lerp(wing[i + 1], inverse_lerp(wing[i].x, wing[i + 1].x, out))
					break
			var s := Section.new()
			s.chord = w.y
			s.thick = thick * lerpf(1.0, 0.85, out / _half)
			s.camber = 0.03
			var edge := w.z
			if not over:
				# Rounds off the corner with the hull.
				var near := pow(1.0 - clampf((out - side) / 0.15, 0.0, 1.0), 2.0)
				edge -= 0.035 * w.y * near
				s.chord *= 1.0 + 0.11 * near
				s.thick *= 1.0 + 0.22 * near
			if out > tip:
				# Rounded ends, more or less.
				var left := sqrt(maxf(1.0 - pow((out - tip) / (_half - tip), 2.0), 0.0))
				var kept := lerpf(0.10 if _look.round_tips else 0.80, 1.0, left)
				edge += 0.45 * s.chord * (1.0 - kept)
				s.chord *= kept
				s.thick *= lerpf(0.55 if _look.tips_down else 0.25, 1.0, left)
			s.at = Vector3(hand * out, height.call(out), edge)
			s.up = Vector3.UP
			s.pitch = deg_to_rad(w.w)
			if _look.tips_down and out > droops:
				var down := (out - droops) / (_half - droops)
				s.at.y -= DROOP * pow(down, 2.4)
				s.up = Vector3(-hand * -1.0 * sin(0.62 * pow(down, 1.4)), cos(0.62 * pow(down, 1.4)), 0)
			return s
		var paint := func(cut: bool) -> ShaderMaterial:
			var material := _painted(_look.paint[1])
			if "t" in _look.trim:
				material.set_shader_parameter("tips_from", 0.945 * _half)
			material.set_shader_parameter("half_span", _half)
			material.set_shader_parameter("seam_at", 0.0 if cut else -1.0)
			_bending.append(material)
			return material
		var between := func(from: float, to: float) -> Array[Section]:
			var found: Array[Section] = [section.call(from)]
			for out in places:
				if out > from + 0.002 and out < to - 0.002:
					found.append(section.call(out))
			found.append(section.call(to))
			return found
		var flapped: bool = not flight.flap_settings().is_empty()
		var flaps_from := side + 0.12
		var fixed: ShaderMaterial = paint.call(true)
		var skin := Shell.new()
		var parts := [[root, ailerons.x, 1.0], [ailerons.x, ailerons.y, hinge], [ailerons.y, _half, 1.0]]
		if flapped:
			parts = [[root, flaps_from, 1.0], [flaps_from, ailerons.x, hinge], [ailerons.x, ailerons.y, hinge], [ailerons.y, _half, 1.0]]
		for part: Array in parts:
			_add_foil(skin, between.call(part[0], part[1]), 0.0, part[2])
		if _look.winglet > 0.0:
			_add_foil(skin, _winglet(section.call(_half), hand), 0.0, 1.0)
		_add(skin.commit(), fixed)
		if _look.tips_down:
			_add_tip_wheel(section.call(_half - 0.075), hand)
		var moving := [[ailerons.x + 0.004, ailerons.y - 0.004, _ailerons, hand]]
		if flapped:
			moving.append([flaps_from + 0.004, ailerons.x - 0.004, _flaps, 1.0])
		for part: Array in moving:
			var material: ShaderMaterial = paint.call(true)
			var sections: Array[Section] = between.call(part[0], part[1])
			var piece := Shell.new()
			_add_foil(piece, sections, hinge, 1.0)
			_add(piece.commit(), material)
			_hang(material, sections[0].point(hinge, 0.5), sections[-1].point(hinge, 0.5), hand)
			part[2].append([material, part[3]])
		_add_airbrake(between.call(brakes.x, brakes.y), paint)
		if braced:
			_add_strut(section, hand)


## A small wheel on which a wing rests on the ground.
func _add_tip_wheel(tip: Section, hand: float) -> void:
	var tyre := CylinderMesh.new()
	tyre.top_radius = 0.036
	tyre.bottom_radius = 0.036
	tyre.height = 0.022
	tyre.radial_segments = 24
	tyre.rings = 1
	# In the mesh itself, because the wing bends in the shader.
	var turned := ArrayMesh.new()
	var parts := tyre.get_mesh_arrays()
	var place := Transform3D(Basis(Vector3.BACK, PI / 2.0), tip.point(0.50, 0.0) + Vector3(0, -0.008, 0))
	parts[Mesh.ARRAY_VERTEX] = place * (parts[Mesh.ARRAY_VERTEX] as PackedVector3Array)
	parts[Mesh.ARRAY_NORMAL] = Transform3D(place.basis, Vector3.ZERO) * (parts[Mesh.ARRAY_NORMAL] as PackedVector3Array)
	parts[Mesh.ARRAY_TANGENT] = null
	turned.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, parts)
	var material := _painted("white")
	material.set_shader_parameter("half_span", _half)
	material.set_shader_parameter("seam_at", -1.0)
	material.set_shader_parameter("paint", Color(0.55, 0.55, 0.53))
	_bending.append(material)
	_add(turned, material)


func _winglet(tip: Section, hand: float) -> Array[Section]:
	var found: Array[Section] = [tip]
	var tall: float = _look.winglet
	for i in range(1, 8):
		var t := i / 7.0
		var s := Section.new()
		# Curves up, then stands almost upright, leaning out and back.
		var lean := deg_to_rad(80.0) * smoothstep(0.0, 0.5, t)
		var before := found[-1]
		var step := tall / 6.4
		s.at = before.at + Vector3(hand * cos(lean), sin(lean), 0.55) * step
		s.up = Vector3(-hand * sin(lean), cos(lean), 0)
		s.chord = tip.chord * lerpf(1.0, 0.38, t)
		s.thick = 0.11 if i < 7 else 0.03
		s.pitch = tip.pitch * (1.0 - t)
		found.append(s)
	return found


func _add_airbrake(sections: Array[Section], paint: Callable) -> void:
	var steps := sections.size()
	# A cap level with the skin of the wing, on a plate that hides inside.
	for piece: Array in [[0.026, 0.0035, -0.004, true], [0.005, 0.0, -0.10, false]]:
		var skin := Shell.new()
		var corners := [Vector2(-piece[0], piece[2]), Vector2(-piece[0], piece[1]), Vector2(piece[0], piece[1]), Vector2(piece[0], piece[2])]
		for face in 3:
			for i in steps:
				var s := sections[i]
				var at := s.point(0.52, 1.0)
				skin.start()
				for corner: Vector2 in [corners[face], corners[face + 1]]:
					var normal: Vector3 = [Vector3.FORWARD, Vector3.UP, Vector3.BACK][face]
					skin.add(at + Vector3(0, corner.y, corner.x), normal, Vector2.ZERO, Vector2(0.026 - absf(corner.x) if piece[3] else 1.0, 0))
				if i > 0:
					skin.join_last_two()
		var material: ShaderMaterial = paint.call(false) if piece[3] else _painted("grey")
		material.set_shader_parameter("seam_at", 0.0 if piece[3] else -1.0)
		material.set_shader_parameter("half_span", _half)
		if not piece[3]:
			_bending.append(material)
		_brakes.append(material)
		var node := _add(skin.commit(true), material)
		if not piece[3]:
			_brake_plates.append(node)


func _add_strut(section: Callable, hand: float) -> void:
	var strut: PackedFloat64Array = _look.strut
	var end: Section = section.call(strut[2] * _half)
	var ends: Array[Section] = []
	for at: Vector3 in [Vector3(hand * _ring(strut[0]).w * 0.92, strut[1], strut[0] - 0.04), end.point(0.25, 0.0) + Vector3(0, 0.01, -0.04)]:
		var s := Section.new()
		s.at = at
		s.up = Vector3.UP
		s.chord = 0.09
		s.thick = 0.36
		ends.append(s)
	var skin := Shell.new()
	_add_foil(skin, ends, 0.0, 1.0)
	_add(skin.commit(), _painted(_look.paint[1]))


# --- Tail -----------------------------------------------------------------------------------------------

func _add_tail() -> void:
	var fin: PackedVector2Array = _look.fin
	var hinge: float = ELEVATOR[_shape.build]
	var size: PackedFloat64Array = _look.stabiliser
	var root := size[0]
	var tip := size[1]
	var half := size[2]
	var sweep := size[3]
	var slope := deg_to_rad(size[4])
	var front: Vector2 = _look.stabiliser_at
	var old: bool = _shape.build in ["wood", "metal"]
	for hand: float in [-1.0, 1.0]:
		var sections: Array[Section] = []
		var outward := Vector3(hand * cos(slope), sin(slope), 0)
		# On the hull, from its side.
		var from := 0.0
		for i in 15:
			var t := i / 14.0 if i < 8 else lerpf(0.5, 1.0, sin((i - 7) / 7.0 * PI / 2.0))
			var s := Section.new()
			var kept := 1.0
			var round_from := 0.78 if old else 0.93
			if t > round_from:
				kept = lerpf(0.30 if old else 0.72, 1.0, sqrt(maxf(1.0 - pow((t - round_from) / (1.0 - round_from), 2.0), 0.0)))
			var chord := lerpf(root, tip, t)
			s.chord = chord * kept
			s.at = Vector3(0, front.y, front.x + sweep * t + 0.5 * chord * (1.0 - kept)) + outward * lerpf(from, half, t)
			s.up = Vector3(-hand * sin(slope), cos(slope), 0)
			s.thick = 0.11 * (1.0 if t < 1.0 else 0.5)
			sections.append(s)
		var travel := deg_to_rad(22.0)
		if _look.flying:
			var whole := _painted(_look.paint[1])
			var skin := Shell.new()
			_add_foil(skin, sections, 0.0, 1.0)
			_add(skin.commit(), whole)
			var axis := sections[0].point(0.28, 0.5)
			_hang(whole, axis, axis + outward, hand)
			_elevators.append([whole, 0.45 * travel])
		else:
			var fixed := Shell.new()
			_add_foil(fixed, sections, 0.0, hinge)
			_add(fixed.commit(), _painted(_look.paint[1]))
			var material := _painted(_look.paint[1])
			var moving := Shell.new()
			_add_foil(moving, sections, hinge, 1.0)
			_add(moving.commit(), material)
			_hang(material, sections[0].point(hinge, 0.5), sections[7].point(hinge, 0.5), hand)
			_elevators.append([material, travel])
	if fin.size() < 4:
		return

	var foot := _hinge_foot()
	var hinge_top := fin[2].lerp(fin[1], _look.rudder)
	var top := fin[1].y
	# A hull of its own already has a round foot there, longer than the usual one.
	var curve := 0.24 if detailed else 0.16
	# Front, hinge and rear of the fin at this height.
	var across := func(up: float) -> Vector3:
		var t := inverse_lerp(fin[0].y, maxf(top, fin[2].y), up)
		var lead := lerpf(fin[0].x, fin[1].x, inverse_lerp(fin[0].y, top, up))
		# Runs smoothly into the hull.
		lead -= curve * pow(clampf(1.0 - (up - fin[0].y) / curve, 0.0, 1.0), 2.0) if up >= fin[0].y else curve
		var line := lerpf(foot.x, hinge_top.x, inverse_lerp(foot.y, hinge_top.y, up))
		var rear := lerpf(fin[3].x, fin[2].x, inverse_lerp(fin[3].y, fin[2].y, up))
		var bend := 0.80 if old else 0.93
		if t > bend and _shape.tail_shape != "T":
			var kept := lerpf(0.45 if old else 0.8, 1.0, sqrt(maxf(1.0 - pow((t - bend) / (1.0 - bend), 2.0), 0.0)))
			lead = lerpf(line, lead, kept)
			rear = lerpf(line, rear, kept)
		var low := inverse_lerp(foot.y, foot.y + 0.30, up)
		if old and low < 1.0:
			rear = lerpf(line, rear, lerpf(0.45, 1.0, sqrt(maxf(1.0 - pow(1.0 - low, 2.0), 0.0))))
		return Vector3(lead, line, rear)
	var upright := func(from: float, to: float, moving: bool) -> Mesh:
		var skin := Shell.new()
		var sections: Array[Section] = []
		var cuts: Array[float] = []
		for i in 19:
			var t := i / 18.0
			var up := lerpf(from, to, t * 0.8 if i < 10 else lerpf(0.4, 1.0, sin((i - 9) / 9.0 * PI / 2.0)))
			var lines: Vector3 = across.call(up)
			var s := Section.new()
			s.at = Vector3(0, up, lines.x)
			s.up = Vector3.RIGHT
			s.chord = maxf(lines.z - lines.x, 0.02)
			s.thick = 0.115
			sections.append(s)
			cuts.append(clampf((lines.y - lines.x) / s.chord, 0.05, 0.95))
		if moving:
			_add_foil(skin, sections, 0.0, 1.0, cuts, [])
		else:
			_add_foil(skin, sections, 0.0, 1.0, [], cuts)
		return skin.commit()
	var highest := maxf(top, fin[2].y)
	_add(upright.call(fin[0].y - 0.10, highest, false), _painted(_look.paint[0]))
	var rudder := _painted(_look.paint[2] if "r" in _look.trim else _look.paint[0])
	_add(upright.call(foot.y, highest, true), rudder)
	_hang(rudder, Vector3(0, foot.y, foot.x), Vector3(0, hinge_top.y, hinge_top.x), 1.0)
	_rudder = [rudder]
	_add_letters(across, fin[0].y, top)


## Letters of the glider on its fin, as in competitions. Invented.
func _add_letters(across: Callable, foot: float, top: float) -> void:
	var number := absi(hash(_shape.id))
	var letters := String.chr(65 + number % 26) + String.chr(65 + (number / 26) % 26)
	var up := lerpf(foot, top, 0.52)
	var lines: Vector3 = across.call(up)
	var tall := minf(0.30, 0.62 * (lines.y - lines.x))
	for hand: float in [-1.0, 1.0]:
		var label := Label3D.new()
		label.text = letters
		label.font_size = 96
		label.outline_size = 0
		label.pixel_size = tall / 96.0
		label.modulate = COLOURS[_look.paint[2]] if _look.paint[0] != _look.paint[2] else COLOURS.white
		label.shaded = true
		label.double_sided = false
		label.alpha_cut = Label3D.ALPHA_CUT_OPAQUE_PREPASS
		label.position = Vector3(hand * (0.058 * (lines.z - lines.x) + 0.006), up, lerpf(lines.x, lines.y, 0.56))
		label.rotation.y = hand * PI / 2.0
		_body.add_child(label)


# --- Wheels and people ------------------------------------------------------------------------------------

func _add_wheels(flight: GliderFlight) -> void:
	for wheel in flight.wheels():
		var holder := Node3D.new()
		holder.position = wheel.middle
		holder.set_meta("wheel", wheel)
		var tyre := TorusMesh.new()
		tyre.outer_radius = wheel.radius
		tyre.inner_radius = wheel.radius * 0.50
		tyre.rings = 32
		var hub := CylinderMesh.new()
		hub.top_radius = wheel.radius * 0.62
		hub.bottom_radius = hub.top_radius
		hub.height = wheel.radius * 0.30
		for part: Array in [[tyre, _plain(Color(0.03, 0.03, 0.03), 0.9)], [hub, _plain(Color(0.55, 0.56, 0.57), 0.45)]]:
			var node := MeshInstance3D.new()
			node.mesh = part[0]
			node.material_override = part[1]
			node.rotation.z = PI / 2
			holder.add_child(node)
		_body.add_child(holder)
		_wheels.append(holder)
	var main: Dictionary = _wheels[0].get_meta("wheel")
	var belly := _ring(main.middle.z).z
	if _shape.folds:
		# Doors hang on both sides of the wheel.
		_doors = Node3D.new()
		_body.add_child(_doors)
		for hand: float in [-1.0, 1.0]:
			var plate := BoxMesh.new()
			plate.size = Vector3(0.006, 0.13, 0.56)
			var door := MeshInstance3D.new()
			door.mesh = plate
			door.material_override = _plain(COLOURS[_look.paint[0]], 0.3)
			door.position = Vector3(hand * 0.135, belly - 0.045, main.middle.z - 0.03)
			door.rotation.z = hand * 0.12
			_doors.add_child(door)
	if _shape.skid:
		var skin := Shell.new()
		var from := _rings[0].x + 0.30
		var to: float = main.middle.z - main.radius - 0.03
		for face in 2:
			for i in 13:
				var t := i / 12.0
				var aft := lerpf(from, to, t)
				var low := _ring(aft).z - 0.055 * sin(minf(t * 3.0, 1.0) * PI / 2.0) - 0.025 * face
				skin.start()
				for hand: float in [-1.0, 1.0]:
					skin.add(Vector3(hand * 0.05, low, aft), Vector3.UP if face == 0 else Vector3.DOWN, Vector2.ZERO, Vector2.ONE)
				if i > 0:
					skin.join_last_two()
		_add(skin.commit(true), _plain(Color(0.36, 0.22, 0.10), 0.7))


## One person in each seat, with a hat against the sun, and what one sees around them through the canopy.
func _add_people() -> void:
	var beside := _side_by_side()
	var seats: Array[Vector3] = [_eye]
	if _shape.seats > 1:
		seats.append(Vector3(-_eye.x, _eye.y, _eye.z) if beside > 0.0 else _eye + Vector3(0, 0, maxf(_look.glass[-1].x - 0.34 - _eye.z, 0.95)))
	var shirts: Array[Color] = [Color(0.10, 0.20, 0.42), Color(0.55, 0.55, 0.50), Color(0.42, 0.10, 0.08), Color(0.12, 0.30, 0.20)]
	for i in seats.size():
		_person = Node3D.new()
		_body.add_child(_person)
		if i == 0:
			_pilot = _person
		var at := seats[i]
		var r := _ring(at.z)
		var top := r.y - 0.035 if not _look.open else at.y + 0.14
		var head := Vector3(at.x, top - 0.135, at.z + 0.07)
		var floor_at := r.z + 0.10
		var shirt := shirts[(absi(hash(_shape.id)) + i) % shirts.size()]
		var skin_colour := Color(0.62, 0.42, 0.30)
		_blob(head, Vector3(0.155, 0.22, 0.20), skin_colour)
		# Hat with its brim, and dark glasses.
		_blob(head + Vector3(0, 0.055, 0.005), Vector3(0.185, 0.15, 0.215), Color(0.85, 0.84, 0.78))
		_blob(head + Vector3(0, 0.035, -0.01), Vector3(0.29, 0.03, 0.32), Color(0.85, 0.84, 0.78))
		_blob(head + Vector3(0, 0.0, -0.085), Vector3(0.13, 0.035, 0.05), Color(0.02, 0.02, 0.025))
		var neck := head + Vector3(0, -0.14, 0.03)
		var hip := Vector3(at.x, floor_at + 0.12, at.z - 0.20)
		_limb(neck + Vector3(0, -0.10, 0.01), hip, 0.135, shirt)
		for hand: float in [-1.0, 1.0]:
			var shoulder := neck + Vector3(hand * 0.17, -0.07, 0.0)
			var elbow := Vector3(at.x + hand * 0.21, lerpf(shoulder.y, hip.y, 0.75), at.z - 0.12)
			_limb(shoulder, elbow, 0.048, shirt)
			_limb(elbow, Vector3(at.x + hand * 0.07, hip.y + 0.12, at.z - 0.40), 0.038, skin_colour)
			_limb(hip + Vector3(hand * 0.09, 0, 0), Vector3(at.x + hand * 0.13, hip.y + 0.13, at.z - 0.60), 0.075, Color(0.09, 0.11, 0.18))
		# Seat, and the board with its hood.
		var back := (neck.y - floor_at) * 0.95
		_block(Vector3(0.40, back, 0.05), Vector3(at.x, floor_at + 0.55 * back, at.z + 0.19), Color(0.10, 0.10, 0.11), 0.42)
		if i == 0 or beside == 0.0:
			var board := Vector3(at.x if beside == 0.0 else 0.0, at.y - 0.27, at.z - 0.64)
			if _look.open:
				board = Vector3(0.0, _ring(_look.glass[0].x).y - 0.10, _look.glass[0].x - 0.02)
			_block(Vector3(0.36 if beside == 0.0 else 0.7, 0.24, 0.10), board, Color(0.045, 0.045, 0.05), -0.25)


func _blob(at: Vector3, box: Vector3, colour: Color) -> void:
	var ball := SphereMesh.new()
	ball.radius = 0.5
	ball.height = 1.0
	ball.radial_segments = 24
	ball.rings = 12
	var node := _add(ball, _plain(colour, 0.85), _person)
	node.position = at
	node.scale = box


func _block(box: Vector3, at: Vector3, colour: Color, lean: float) -> void:
	var mesh := BoxMesh.new()
	mesh.size = box
	var node := _add(mesh, _plain(colour, 0.9), _person)
	node.position = at
	node.rotation.x = lean


func _limb(from: Vector3, to: Vector3, radius: float, colour: Color) -> void:
	var limb := CapsuleMesh.new()
	limb.radius = radius
	limb.height = from.distance_to(to) + 2.0 * radius
	limb.radial_segments = 16
	limb.rings = 4
	var node := _add(limb, _plain(colour, 0.95), _person)
	node.position = (from + to) / 2.0
	node.basis = Basis(Quaternion(Vector3.UP, (to - from).normalized()))


# --- Pieces ---------------------------------------------------------------------------------------------

func _add(mesh: Mesh, material: Material, parent: Node3D = _body) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.material_override = material
	# Shaders move the wings further than their meshes say.
	node.extra_cull_margin = 3.0
	parent.add_child(node)
	return node


static func _plain(colour: Color, roughness: float) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = colour
	material.roughness = roughness
	return material


func _painted(colour: String) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = SHADER
	material.set_shader_parameter("paint", COLOURS[colour])
	material.set_shader_parameter("trim", COLOURS[_look.paint[2]])
	material.set_shader_parameter("studio", studio)
	material.set_shader_parameter("rough", ROUGH[_shape.build])
	material.set_shader_parameter("waves", WAVES[_shape.build])
	material.set_shader_parameter("metal", 0.65 if colour == "silver" else 0.0)
	material.set_shader_parameter("skin", {wood = 1, metal = 2}.get(_shape.build, 0))
	return material


## Lets a part turn around the line from `a` to `b`. A positive angle raises the rear edge, or moves it to the right.
static func _hang(material: ShaderMaterial, a: Vector3, b: Vector3, hand: float) -> void:
	material.set_shader_parameter("hinge_at", a)
	material.set_shader_parameter("hinge_along", (b - a).normalized() * -hand)


## A wing, or the part of it between two places along its chord. `starts` and `ends` give them for each section instead.
static func _add_foil(skin: Shell, sections: Array[Section], from: float, to: float, starts: Array[float] = [], ends: Array[float] = []) -> void:
	const POINTS := 15
	for i in sections.size():
		var s := sections[i]
		var a := from if starts.is_empty() else starts[i]
		var b := to if ends.is_empty() else ends[i]
		var next := sections[mini(i + 1, sections.size() - 1)]
		var last := sections[maxi(i - 1, 0)]
		skin.start()
		# Along the lower side to the front, then back along the upper side.
		for k in range(-POINTS, POINTS + 1):
			# Closer to each other at the front, where it curves most.
			var t := pow(absf(k) / POINTS, 1.7)
			var x := lerpf(a, b, t)
			var above := signf(k)
			var at := s.at + s.along(x) + s.up * (s.surface(x, above) * s.chord)
			if a > 0.0:
				# Rounded, so that it does not open a gap when it turns.
				var deep := s.surface(a, 1.0) - s.surface(a, 0.0)
				at.z -= deep * s.chord * sqrt(maxf(1.0 - pow(minf(absf(k) / 3.0, 1.0), 2.0), 0.0))
				if absi(k) < 3:
					at = s.at + s.along(a) - Vector3(0, 0, deep * s.chord * cos(k / 3.0 * PI / 2.0)) \
						+ s.up * ((s.surface(a, 0.0) + deep * sin(k / 3.0 * PI / 2.0)) * s.chord)
			var tangent := (s.along(x + 0.005) + s.up * (s.surface(minf(x + 0.005, 1.0), above) * s.chord)) - (s.along(maxf(x - 0.005, 0.0)) + s.up * (s.surface(maxf(x - 0.005, 0.0), above) * s.chord))
			var outwards := (next.at + next.along(x) + next.up * next.surface(x, above) * next.chord) - (last.at + last.along(x) + last.up * last.surface(x, above) * last.chord)
			var normal := outwards.cross(tangent).normalized()
			if normal.dot(s.up) * above < 0.0 or (k == 0 and normal.z > 0.0):
				normal = -normal
			if k == 0 or (a > 0.0 and absi(k) < 3):
				normal = (Vector3(0, 0, -1) + s.up * (k / 3.0)).normalized()
			var cut := 1.0
			if b < 0.999:
				cut = (b - x) * s.chord
			elif a > 0.0:
				cut = (x - a) * s.chord
			skin.add(at, normal, Vector2(x, 0), Vector2(cut, 0))
		if i > 0:
			skin.join_last_two()
	skin.close((sections[-1].at - sections[0].at).normalized())
	skin.close_first((sections[0].at - sections[-1].at).normalized())
	skin.shut()


## Where a wing is cut along its chord, and what it looks like there.
class Section:
	## Leading edge.
	var at := Vector3.ZERO
	var up := Vector3.UP
	var chord := 1.0
	var thick := 0.12
	var camber := 0.0
	## Nose up, radians.
	var pitch := 0.0

	func along(x: float) -> Vector3:
		return (Vector3(0, 0, cos(pitch)) - up * sin(pitch)) * (x * chord)

	## Height of the upper side (1), lower side (-1) or middle (0) above the chord, compared with it.
	func surface(x: float, side: float) -> float:
		var half := 5.0 * thick * (0.2969 * sqrt(x) - 0.126 * x - 0.3516 * x * x + 0.2843 * x * x * x - 0.1026 * x * x * x * x)
		return 4.0 * camber * x * (1.0 - x) + side * half

	## A point between the lower side (0) and the upper one (1).
	func point(x: float, height: float) -> Vector3:
		return at + along(x) + up * (surface(x, height * 2.0 - 1.0) * chord)


## Collects rows of points and joins them.
class Shell:
	var points: PackedVector3Array = []
	var normals: PackedVector3Array = []
	var places: PackedVector2Array = []
	var edges: PackedVector2Array = []
	var indices: PackedInt32Array = []
	var _rows: PackedInt32Array = []
	var _first := 0

	func start() -> void:
		_rows.append(points.size())

	func add(point: Vector3, normal: Vector3, place: Vector2, edge: Vector2) -> void:
		points.append(point)
		normals.append(normal)
		places.append(place)
		edges.append(edge)

	func join_last_two() -> void:
		var a := _rows[-2]
		var b := _rows[-1]
		for k in b - a - 1:
			_triangle(a + k, b + k, a + k + 1)
			_triangle(a + k + 1, b + k, b + k + 1)

	## Faces the side that the normals say.
	func _triangle(a: int, b: int, c: int) -> void:
		var face := (points[c] - points[a]).cross(points[b] - points[a])
		if face.dot(normals[a] + normals[b] + normals[c]) >= 0.0:
			indices.append_array([a, b, c])
		else:
			indices.append_array([a, c, b])

	## Closes the last row with a flat end.
	func close(normal: Vector3) -> void:
		_cap(_rows[-1], points.size() - _rows[-1], normal)

	func close_first(normal: Vector3) -> void:
		_cap(_first_row(), _rows[_first + 1] - _rows[_first], normal)

	## What follows is a separate piece.
	func shut() -> void:
		_first = _rows.size()

	func _first_row() -> int:
		return _rows[_first]

	func _cap(from: int, count: int, normal: Vector3) -> void:
		var start_at := points.size()
		for k in count:
			add(points[from + k], normal, places[from + k], Vector2.ONE)
		# Between the two ends of the row, so that thin sections stay clean.
		var a := start_at
		var b := start_at + count - 1
		while b - a > 1:
			_triangle(a, a + 1, b)
			if b - a > 2:
				_triangle(a + 1, b - 1, b)
			a += 1
			b -= 1

	func commit(both_sides := false) -> ArrayMesh:
		if both_sides:
			for i in range(0, indices.size(), 3):
				indices.append_array([indices[i], indices[i + 2], indices[i + 1]])
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = points
		arrays[Mesh.ARRAY_NORMAL] = normals
		arrays[Mesh.ARRAY_TEX_UV] = places
		arrays[Mesh.ARRAY_TEX_UV2] = edges
		arrays[Mesh.ARRAY_INDEX] = indices
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		return mesh


func _add_yarn(flight: GliderFlight) -> void:
	# On the glass, in front of the eyes.
	var ahead := _eye.z - 0.68
	# Where two sit side by side, each has one.
	var top := func(aft: float, aside := 0.0) -> float:
		var here := hull_at(aft)
		var power := _power(aft)
		return here.x + here.z * pow(1.0 - pow(minf(absf(_eye.x + aside) / here.y, 1.0), power), 1.0 / power)
	var place := Transform3D.IDENTITY
	var bulge := Vector2.ZERO
	if _look.open:
		# On top of the windshield.
		place.origin = Vector3(_eye.x, _ring(_look.glass[0].x).y + 0.235, _look.glass[0].x + 0.20)
	else:
		# Where it shows above the compass.
		while top.call(ahead) < _eye.y - 0.06 * (_eye.z - ahead) and ahead < _eye.z - 0.35:
			ahead += 0.02
		var here: float = top.call(ahead)
		# What is drawn is the middle of flat pieces, a little lower than the true curve.
		place = Transform3D(Basis(Vector3.RIGHT, -atan2(top.call(ahead + 0.1) - here, 0.1)), Vector3(_eye.x, here + 0.001, ahead))
		const APART := 0.1
		var curve := func(before: float, after: float) -> float: return maxf((2.0 * here - before - after) / APART / APART, 0.0)
		bulge = Vector2(curve.call(top.call(ahead, -APART), top.call(ahead, APART)), curve.call(top.call(ahead - APART), top.call(ahead + APART)))
	flight.tie_yarn(place, bulge)
	for shader: Shader in [preload("res://yarn.gdshader"), preload("res://yarn_fuzz.gdshader")]:
		var material := ShaderMaterial.new()
		material.shader = shader
		material.set_shader_parameter("points", flight.yarn())
		material.set_shader_parameter("radius", GliderFlight.yarn_radius())
		_yarn.append(material)
		var wool := MeshInstance3D.new()
		wool.mesh = _twisted_mesh(2 if _yarn.size() == 1 else 1)
		wool.material_override = material
		wool.custom_aabb = AABB(Vector3.ONE * -0.2, Vector3.ONE * 0.4)
		wool.transform = place
		_body.add_child(wool)
	var tape := MeshInstance3D.new()
	var piece := BoxMesh.new()
	piece.size = Vector3(0.016, 0.0003, 0.022)
	tape.mesh = piece
	tape.transform = place * Transform3D(Basis.IDENTITY, Vector3(0, 0.0025, -0.004))
	var white := _plain(Color(0.95, 0.94, 0.90, 0.55), 0.6)
	white.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	# Seen from inside, with the light behind it.
	white.backlight_enabled = true
	white.backlight = Color(0.9, 0.9, 0.85)
	tape.material_override = white
	_body.add_child(tape)


## One or two threads, that the shaders of the yaw string put in place: UV.y goes along the wool, UV.x around each
## thread, and UV2.x tells which one it is.
static func _twisted_mesh(threads: int) -> ArrayMesh:
	const RINGS := 180
	const SIDES := 7
	var corners := PackedVector3Array()
	var around := PackedVector2Array()
	var which := PackedVector2Array()
	var indices := PackedInt32Array()
	for ply in threads:
		for i in RINGS + 1:
			for j in SIDES + 1:
				if i > 0 and j > 0:
					var at := corners.size()
					var before := at - SIDES - 1
					indices.append_array([before - 1, at, before, before - 1, at - 1, at])
				corners.append(Vector3.ZERO)
				around.append(Vector2(float(j) / SIDES, float(i) / RINGS))
				which.append(Vector2(ply, 0))
	var parts := []
	parts.resize(Mesh.ARRAY_MAX)
	parts[Mesh.ARRAY_VERTEX] = corners
	parts[Mesh.ARRAY_TEX_UV] = around
	parts[Mesh.ARRAY_TEX_UV2] = which
	parts[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, parts)
	return mesh
