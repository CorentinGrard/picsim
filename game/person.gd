class_name Person
extends Node3D
## Somebody in a glider: a real human shape with a skeleton, made by tools/models/people.py, that takes a seat and holds the controls.
##
## The person looks along -z, as the glider does. Hips, knees and elbows find their own place from where the eyes, the hands and the
## feet have to be.

const FOLDER := "res://models/people/"
## Who can sit there.
const KNOWN: Array[String] = ["luc", "anne", "karim"]
## Colour, how dull it is, how much like metal, how deep its bumps are, threads, and how deep they are.
const LOOKS := {
	body = [Color.WHITE, 0.52, 0.0, 0.0, 0.0, 0.0], face = [Color.WHITE, 0.50, 0.0, 0.0, 0.0, 0.0], eyes = [Color.WHITE, 0.10, 0.0, 0.0, 0.0, 0.0], brows = [Color(0.30, 0.24, 0.19), 0.8, 0.0, 0.0, 0.0, 0.0],
	hair = [Color.WHITE, 0.62, 0.0, 0.0, 0.0, 0.0], shirt = [Color.WHITE, 0.92, 0.0, 0.0, 420.0, 0.07], trousers = [Color.WHITE, 0.93, 0.0, 0.8, 520.0, 0.10],
	shoes = [Color.WHITE, 0.7, 0.0, 0.0, 0.0, 0.0], glasses = [Color(0.02, 0.02, 0.022), 0.10, 0.0, 0.0, 0.0, 0.0], bob = [Color(0.86, 0.83, 0.72), 0.95, 0.0, 0.0, 60.0, 0.10],
	webbing = [Color(0.10, 0.13, 0.22), 0.88, 0.0, 0.0, 24.0, 0.22], steel = [Color(0.62, 0.63, 0.64), 0.30, 0.9, 0.0, 0.0, 0.0],
}
## Colours of the bob of each.
const BOBS := {luc = Color(0.90, 0.87, 0.76), anne = Color(0.33, 0.42, 0.58), karim = Color(0.93, 0.92, 0.88)}
## About that of the face of each, for what a canopy mirrors.
const FACES := {luc = Color(0.78, 0.60, 0.50), anne = Color(0.80, 0.63, 0.54), karim = Color(0.40, 0.27, 0.20)}
const SIDES := ["r", "l"]
## Upper and lower arm, then upper and lower leg of each, metres.
const LIMBS := {luc = [0.248, 0.252, 0.417, 0.445], anne = [0.236, 0.216, 0.378, 0.391], karim = [0.272, 0.297, 0.445, 0.493]}
## The back of each at rest: where chest, neck and head turn, then the eyes, metres above the hips and behind them.
const BACKS := {
	luc = [Vector2(0.1427, 0.1587), Vector2(0.4749, 0.2521), Vector2(0.5724, 0.2435), Vector2(0.6111, 0.1548)],
	anne = [Vector2(0.1657, 0.1353), Vector2(0.4374, 0.2595), Vector2(0.5546, 0.2448), Vector2(0.5855, 0.1686)],
	karim = [Vector2(0.1564, 0.1659), Vector2(0.5108, 0.2698), Vector2(0.6184, 0.2617), Vector2(0.6594, 0.1720)],
}
## How thick the left thigh is with its trousers, mm: from a quarter of the way to the knee to 0.95 of it, and each time 20 degrees inwards,
## straight up, then 20 and 40 degrees outwards. Measured on the models.
const THIGHS := {
	luc = [[109, 107, 99, 91], [113, 112, 104, 94], [111, 111, 104, 94], [106, 106, 101, 92], [99, 101, 97, 88], [91, 96, 94, 86], [81, 89, 90, 83], [69, 77, 80, 75]],
	anne = [[94, 99, 98, 90], [103, 107, 103, 92], [104, 110, 106, 91], [103, 108, 103, 86], [98, 100, 94, 78], [90, 91, 84, 72], [84, 83, 76, 67], [76, 74, 67, 60]],
	karim = [[115, 113, 105, 95], [121, 119, 111, 100], [118, 118, 111, 100], [111, 113, 107, 96], [103, 106, 102, 92], [95, 101, 99, 89], [85, 93, 93, 84], [71, 79, 81, 76]],
}
## How much of the lean of the back these three make up for, since one looks ahead. Then how far a back leans, from rest, radians.
const NODS: Array[float] = [0.15, 0.35, 0.5]
const LEANS := Vector2(-0.06, 1.0)
## A shoulder goes so far towards what the arm alone does not reach, metres.
const GIVES := 0.065

var who := ""
var skeleton: Skeleton3D
var _bones := {}
## How everything is at rest and now, in the space of the skeleton.
var _rest: Array[Transform3D] = []
var _now: Array[Transform3D] = []
## Turns of the finger bones when a hand lies somewhere and when it holds something, from rest.
var _grips := {}
var _parts := {}
## How far each joint of the left fingers is raised where the hand lies on the leg, so that they follow it: index of the bone, then radians.
var _raised := {}
## How far each hand and foot is from where it should be, metres: what is out of reach.
var misses := {}


func _init(called: String) -> void:
	who = called
	var scene: Node3D
	if ResourceLoader.exists(FOLDER + who + ".glb"):
		scene = (load(FOLDER + who + ".glb") as PackedScene).instantiate()
	add_child(scene)
	# The model looks the other way.
	scene.rotation.y = PI
	skeleton = scene.find_children("*", "Skeleton3D", true, false)[0]
	for i in skeleton.get_bone_count():
		_bones[skeleton.get_bone_name(i)] = i
		_rest.append(skeleton.get_bone_global_rest(i))
	_now = _rest.duplicate()
	var player: AnimationPlayer
	for node in scene.get_children():
		if node is AnimationPlayer:
			player = node
	for grip: String in ["lies", "holds"]:
		_grips[grip] = {}
		var action := player.get_animation(grip)
		for track in action.get_track_count():
			var moved := String(action.track_get_path(track).get_concatenated_subnames())
			# The file has all bones, of which only the fingers matter.
			if action.track_get_type(track) == Animation.TYPE_ROTATION_3D and moved.get_slice("_", 0) in ["thumb", "index", "middle", "ring", "pinky"]:
				_grips[grip][_bones[moved]] = action.rotation_track_interpolate(track, 0.0)
	player.free()
	for node: MeshInstance3D in scene.find_children("*", "MeshInstance3D", true, false):
		for i in node.mesh.get_surface_count():
			var called_so := node.mesh.surface_get_material(i).resource_name
			if not _parts.has(called_so):
				_parts[called_so] = {nodes = [], material = _material(called_so)}
			node.set_surface_override_material(i, _parts[called_so].material)
			_parts[called_so].nodes.append(node)
		node.layers = 2


## A skeleton forgets what it was told before it is in the tree.
func _enter_tree() -> void:
	# Not with a function in place, which the engine would still call after this person is gone.
	show_pose.call_deferred()


## Who would like to sit on which seat of a glider, the first one most: always the same. Beside those who already sit there.
static func on_seat(id: String, sit: Array) -> Array[String]:
	var found: Array[String] = [KNOWN[0], KNOWN[1]]
	if not sit.is_empty():
		found = KNOWN.duplicate()
		if absi(hash(id)) % 2 == 0:
			found.reverse()
		# Whoever else could have been in front only comes if nobody else fits.
		found.sort_custom(func(a: String, b: String) -> bool: return a != KNOWN[0] and b == KNOWN[0])
	return found.filter(func(who: String) -> bool: return not who in sit)


func _material(called: String) -> ShaderMaterial:
	var look: Array = LOOKS[called]
	var material := ShaderMaterial.new()
	material.shader = preload("res://person.gdshader")
	material.set_shader_parameter("colour", BOBS[who] if called == "bob" else look[0])
	material.set_shader_parameter("sewn", 1.0 if called == "bob" else 0.0)
	var values := {rough = look[1], metal = look[2], bumpy = look[3], threads = look[4], threads_deep = look[5], skin = 1.0 if called in ["body", "face"] else 0.0, cuts = 0.4 if called in ["hair", "brows"] else 0.0}
	for key: String in values:
		material.set_shader_parameter(key, values[key])
	for kind: String in ["", "_bumps"]:
		for ending: String in [".jpg", ".png"]:
			var path := FOLDER + who + "_" + ("body" if called == "face" else called) + kind + ending
			if ResourceLoader.exists(path):
				material.set_shader_parameter("picture" if kind == "" else "bumps", load(path))
	return material


func set_studio(on: bool) -> void:
	for part: Dictionary in _parts.values():
		part.material.set_shader_parameter("studio", on)


## Whether one looks through these eyes: then head, hat and glasses are not drawn, but still throw their shadow.
func set_inside(inside: bool) -> void:
	for part: String in ["face", "eyes", "brows", "hair", "glasses", "bob"]:
		for node: MeshInstance3D in _parts[part].nodes:
			node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY if inside else GeometryInstance3D.SHADOW_CASTING_SETTING_ON


## Where the eyes are at rest, in the space of the skeleton.
func _eyes() -> Vector3:
	return (_parts.eyes.nodes[0] as MeshInstance3D).mesh.get_aabb().get_center()


func bone(called: String) -> Vector3:
	return _now[_bones[called]].origin


## A place of the skeleton in the space of whoever holds this person.
func placed(at: Vector3) -> Vector3:
	return transform * Vector3(-at.x, at.y, -at.z)


func _own(at: Vector3) -> Vector3:
	var p := transform.affine_inverse() * at
	return Vector3(-p.x, p.y, -p.z)


## How far the eyes are above the hips and behind them when the back leans so far.
static func eyes_over_hips(called: String, leans: float) -> Vector2:
	var at: Array = BACKS[called].map(func(joint: Vector2) -> Vector2: return joint.rotated(leans))
	for i in NODS.size():
		for k in range(i + 1, at.size()):
			at[k] = at[i] + (at[k] - at[i]).rotated(-leans * NODS[i])
	return at[-1]


## How far the back leans when the eyes are so high above the hips.
static func lean_for(called: String, tall: float) -> float:
	var least := LEANS.x
	var most := LEANS.y
	for turn in 14:
		var middle := (least + most) / 2.0
		if eyes_over_hips(called, middle).x > tall:
			least = middle
		else:
			most = middle
	return (least + most) / 2.0


## Sits down with the eyes there and the hips as high as given, all in the space of the parent. Returns how far the back leans, radians.
func sit(eyes: Vector3, hips: float) -> float:
	var leans := lean_for(who, eyes.y - hips)
	_now = _rest.duplicate()
	_turn("pelvis", Quaternion(Vector3.RIGHT, -leans))
	# The neck makes up for it: one looks ahead.
	for i in NODS.size():
		_turn(["spine_03", "neck_01", "head"][i], Quaternion(Vector3.RIGHT, leans * NODS[i]))
	var now := _now[_bones.head] * (_rest[_bones.head].affine_inverse() * _eyes())
	position = eyes - Vector3(-now.x, now.y, -now.z)
	return leans


## Turns a bone and all that hangs on it.
func _turn(called: String, by: Quaternion) -> void:
	var at := _now[_bones[called]].origin
	_carry(_bones[called], Transform3D(Basis(by), at - by * at))


func _carry(index: int, by: Transform3D) -> void:
	_now[index] = by * _now[index]
	for child in skeleton.get_bone_children(index):
		_carry(child, by)


## Bends two bones so that the third one gets there. `aside` says which way the joint between them goes.
func _reach(first: String, second: String, third: String, there: Vector3, aside: Vector3) -> void:
	var a := bone(first)
	var b := bone(second)
	var c := bone(third)
	var upper := a.distance_to(b)
	var lower := b.distance_to(c)
	var way := there - a
	var far := clampf(way.length(), absf(upper - lower) + 0.005, (upper + lower) * 0.998)
	way = way.normalized()
	var along := (upper * upper - lower * lower + far * far) / (2.0 * far)
	var out := (aside - way * aside.dot(way)).normalized()
	var joint := a + way * along + out * sqrt(maxf(upper * upper - along * along, 0.0))
	_turn(first, Quaternion((b - a).normalized(), (joint - a).normalized()))
	_turn(second, Quaternion((bone(third) - joint).normalized(), (a + way * far - joint).normalized()))
	misses[third] = bone(third).distance_to(there)


## Puts a hand (0: right, 1: left) there. `turned`: its basis in the space of the parent, where x points to the thumb, y from the wrist
## to the fingers and z out of the palm. `elbow`: which way that goes. `closed`: from 0, open, to 1, a fist.
func put_hand(side: int, wrist: Vector3, turned: Basis, elbow: Vector3, closed: float) -> void:
	var s: String = SIDES[side]
	var shoulder := bone("upperarm_" + s)
	var more: float = shoulder.distance_to(_own(wrist)) - 0.97 * (LIMBS[who][0] + LIMBS[who][1])
	if more > 0.0:
		var neck := bone("clavicle_" + s)
		var ahead := shoulder + (_own(wrist) - shoulder).normalized() * minf(more * 1.3, GIVES)
		_turn("clavicle_" + s, Quaternion((shoulder - neck).normalized(), (ahead - neck).normalized()))
	_reach("upperarm_" + s, "lowerarm_" + s, "hand_" + s, _own(wrist), Vector3(-elbow.x, elbow.y, -elbow.z))
	var flip := Basis(Vector3.UP, PI)
	var goal := flip * turned
	_turn("hand_" + s, (goal * _palm(s, _now).inverse()).orthonormalized().get_rotation_quaternion())
	for index: int in _grips.lies:
		if skeleton.get_bone_name(index).ends_with(s):
			var parent := skeleton.get_bone_parent(index)
			var local := _rest[parent].affine_inverse() * _rest[index]
			local.basis = Basis((_grips.lies[index] as Quaternion).slerp(_grips.holds[index], closed))
			var before := _now[index]
			_carry(index, _now[parent] * local * before.affine_inverse())
	if side == 1 and closed < 1.0:
		for index: int in _raised:
			_raise(index, _raised[index] * (1.0 - closed))


## Turns a joint of the left hand up, away from the palm.
func _raise(index: int, by: float) -> void:
	var at := _now[index].origin
	var turned := Basis(_palm("l", _now).x, by)
	_carry(index, Transform3D(turned, at - turned * at))


## Lays the fingers of the left hand, which is on the leg, along the cloth.
func lay_fingers() -> void:
	# How high the next joint is then, or the tip, metres.
	const ABOVE: Array[float] = [0.020, 0.0105, 0.0075]
	const TIP := 0.022
	_raised.clear()
	for finger: String in ["index", "middle", "ring", "pinky"]:
		for joint in 3:
			var index: int = _bones["%s_0%d_l" % [finger, joint + 1]]
			_raised[index] = 0.0
			for turn in 3:
				var next := bone("%s_0%d_l" % [finger, joint + 2]) if joint < 2 else _now[index] * Vector3(0, TIP, 0)
				var by := clampf((ABOVE[joint] - above_thigh(placed(next))) / _now[index].origin.distance_to(next), -0.35, 0.35)
				_raise(index, by)
				_raised[index] += by


## Where the cloth of the left thigh is as it lies now: `along` of the way to the knee, and so many degrees outwards from its top.
func on_thigh(along: float, around: float) -> Vector3:
	var thigh: int = _bones.thigh_l
	var rest := (_rest[_bones.calf_l].origin - _rest[thigh].origin).normalized()
	var toes := _rest[_bones.ball_l].origin - _rest[_bones.foot_l].origin
	var up := _now[thigh].basis * _rest[thigh].basis.inverse() * (toes - rest * toes.dot(rest)).normalized()
	var way := bone("calf_l") - bone("thigh_l")
	var row := clampf((along - 0.25) * 10.0, 0.0, 6.999)
	var column := clampf(around / 20.0 + 1.0, 0.0, 2.999)
	var sizes: Array = THIGHS[who]
	var at := func(i: int) -> float: return lerpf(sizes[i][int(column)], sizes[i][int(column) + 1], fposmod(column, 1.0))
	var thick: float = 0.001 * lerpf(at.call(int(row)), at.call(int(row) + 1), fposmod(row, 1.0))
	return placed(bone("thigh_l") + way * along + up.rotated(way.normalized(), deg_to_rad(-around)) * thick)


## How far a place is above the cloth of the left thigh, metres.
func above_thigh(at: Vector3) -> float:
	var hip := placed(bone("thigh_l"))
	var thigh := placed(bone("calf_l")) - hip
	var along := (at - hip).dot(thigh) / thigh.length_squared()
	var middle := hip + thigh * along
	var around := (on_thigh(along, 0.0) - middle).signed_angle_to(at - middle, -thigh.normalized())
	return at.distance_to(middle) - on_thigh(along, rad_to_deg(around)).distance_to(middle)


## Where the wrist is, and how the hand is turned as `put_hand` wants it, for a hand around something at `grip`, whose thumb points
## `along` it, and whose fingers go `fingers`. `closed`: 0 if it only lies on it.
static func hand_at(side: int, grip: Vector3, along: Vector3, fingers: Vector3, closed: float) -> Transform3D:
	var y := fingers.normalized()
	var x := (along - y * along.dot(y)).normalized()
	if closed > 0.0:
		# The fingers go around it, so they give way.
		x = along.normalized()
		y = (fingers - x * fingers.dot(x)).normalized()
	var palm := x.cross(y) * (1.0 if side == 0 else -1.0)
	return Transform3D(Basis(x, y, x.cross(y)), grip - y * lerpf(0.075, 0.082, closed) - palm * lerpf(0.022, 0.036, closed))


func hold(side: int, grip: Vector3, along: Vector3, fingers: Vector3, elbow: Vector3, closed: float) -> void:
	var there := hand_at(side, grip, along, fingers, closed)
	put_hand(side, there.origin, there.basis, elbow, closed)


## Rough triangles of the body as it sits, on which light falls and which leave shade.
func faces() -> PackedVector3Array:
	var found := PackedVector3Array()
	for part: Array in [["pelvis", "spine_02", 0.13, 0.8], ["spine_02", "neck_01", 0.13, 0.75], ["thigh_r", "calf_r", 0.075, 1.0], ["thigh_l", "calf_l", 0.075, 1.0], ["calf_r", "foot_r", 0.055, 1.0],
			["calf_l", "foot_l", 0.055, 1.0], ["upperarm_r", "lowerarm_r", 0.045, 1.0], ["upperarm_l", "lowerarm_l", 0.045, 1.0], ["neck_01", "head", 0.055, 1.0]]:
		var a := placed(bone(part[0]))
		var b := placed(bone(part[1]))
		var way := (b - a).normalized()
		var x := (Vector3.RIGHT - way * way.x).normalized()
		var y: Vector3 = way.cross(x) * part[3]
		var rings: Array[PackedVector3Array] = []
		for t: float in [0.0, 0.33, 0.67, 1.0]:
			var ring := PackedVector3Array()
			for k in 10:
				ring.append(a.lerp(b, t) + (x * cos(TAU * k / 10.0) * (1.35 if part[2] > 0.1 else 1.0) + y * sin(TAU * k / 10.0)) * part[2])
			rings.append(ring)
		for i in 3:
			for k in 10:
				var l := (k + 1) % 10
				found.append_array(PackedVector3Array([rings[i][k], rings[i][l], rings[i + 1][l], rings[i][k], rings[i + 1][l], rings[i + 1][k]]))
	var top := placed(bone("head")) + Vector3(0, 0.10, 0)
	var ball := SphereMesh.new()
	ball.radius = 0.11
	ball.height = 0.24
	ball.radial_segments = 10
	ball.rings = 5
	found.append_array(Transform3D(Basis.IDENTITY, top) * ball.get_faces())
	return found


## Light inside this box of the parent, see `Daylight.field`.
func lit_by(field: Texture3D, box: AABB) -> void:
	for part: Dictionary in _parts.values():
		part.material.set_shader_parameter("field", field)
		# The skeleton looks the other way.
		part.material.set_shader_parameter("field_from", box.position - position)
		part.material.set_shader_parameter("field_size", box.size)


## Which way a hand lies: x to the thumb, y to the fingers, z out of the palm of the right hand, and out of the back of the left one.
func _palm(s: String, of: Array[Transform3D]) -> Basis:
	var wrist := of[_bones["hand_" + s]].origin
	var ahead := (of[_bones["middle_01_" + s]].origin - wrist).normalized()
	var thumb := of[_bones["index_01_" + s]].origin - of[_bones["pinky_01_" + s]].origin
	thumb = (thumb - ahead * thumb.dot(ahead)).normalized()
	return Basis(thumb, ahead, thumb.cross(ahead))


## Puts a foot (0: right, 1: left) with its ankle there, its sole leaning back so much, radians, and the knee `aside` of straight up.
func put_foot(side: int, ankle: Vector3, sole: float, aside: float) -> void:
	var s: String = SIDES[side]
	_reach("thigh_" + s, "calf_" + s, "foot_" + s, _own(ankle), Vector3(aside * (1.0 if side == 1 else -1.0), 1.0, 0.15))
	var way := (bone("ball_" + s) - bone("foot_" + s)).normalized()
	_turn("foot_" + s, Quaternion(way, Vector3(0.06 * (1.0 if side == 1 else -1.0), sin(sole), cos(sole)).normalized()))


## Shows all this. Call it once everything has its place.
func show_pose() -> void:
	for index in _now.size():
		var parent := skeleton.get_bone_parent(index)
		var local := _now[index] if parent < 0 else _now[parent].affine_inverse() * _now[index]
		skeleton.set_bone_pose_position(index, local.origin)
		skeleton.set_bone_pose_rotation(index, local.basis.get_rotation_quaternion())
