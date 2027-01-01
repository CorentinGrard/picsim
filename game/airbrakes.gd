class_name Airbrakes
extends RefCounted
## Airbrakes that come straight out of a wing, on its top (`side` 1) or below it (-1), as those of Schempp-Hirth and of the DFS. Their
## blades stand on two arms that swing up together, so they also move along the wing while they rise, and lie flat in it when they are
## closed. How high they stand is what the simulation flies.

const Shell := GliderModel.Shell
const Section := GliderModel.Section
## How far the arms swing, radians, how deep below the skin they turn, and where on the blade they end, as parts of its length.
const SWINGS := 1.40
const DEEP := 0.030
const ENDS: Array[float] = [0.20, 0.80]
## Half the width of the cap that closes the wing, how thick it is, and how far it stands above the skin, metres.
const CAP := 0.026
const THICK := 0.0035
const PROUD := 0.0008
## Half the thickness of a blade, and the lip along its lower edge.
const BLADE := 0.0011
const LIP := 0.009
## Old ones are a single plate that leaves this part open below it: see the K 8 and the Capstan on Wikimedia Commons.
const OPEN_BELOW := 0.36
## How many pointed plates stand in a row on gliders that have those: see the M-200 on Wikimedia Commons.
const TEETH := 8

## Each blade: its material, and its part of the way.
var _blades: Array[Array] = []
var _arms: Array[ShaderMaterial] = []
## What is seen only while they are open.
var _inside: Array[MeshInstance3D] = []
var _wing: ShaderMaterial
var _side: float
var _hand: float
var _height: float
## Length of an arm.
var _reach: float


## `sections`: where they are, from the hull outwards. `height`: how far they stand out. `wing`: the paint of the wing, in which the
## opening shows. `single`: one plate, as old ones have. `holes`: with rows of holes. `teeth`: a row of pointed plates, which
## come straight through a cover that stays: `height` is half of theirs.
func _init(model: GliderModel, sections: Array[Section], place: float, side: float, hand: float, height: float, wing: ShaderMaterial, cap: ShaderMaterial, blade: Callable, single: bool, holes: bool, teeth: bool) -> void:
	_side = side
	_hand = hand
	_height = height
	_reach = height / sin(SWINGS)
	_wing = wing
	var first := sections[0]
	var last := sections[-1]
	wing.set_shader_parameter("slot", Vector4(absf(first.at.x), absf(last.at.x), first.point(place, 0.5).z, last.point(place, 0.5).z))
	model._add(_cap(sections, place).commit(), cap)
	if teeth:
		_height = 2.0 * height
		_reach = 0.0
		_wing = null
		var plates: ShaderMaterial = blade.call()
		_blades.append([plates, 1.0])
		_inside.append(model._add(_teeth(sections, place, _height).commit(), plates))
		return
	_blades.append([cap, 1.0])
	var middle := sections[sections.size() / 2]
	var room := 0.75 * (middle.surface(place, 1.0) - middle.surface(place, -1.0)) * middle.chord
	var plates := 1 if single else clampi(ceili(height / room), 1, 3)
	for i in plates:
		var part := (plates - i) / float(plates)
		var tall := minf(room, height * (1.0 - OPEN_BELOW)) if single else height / plates + 0.006
		var material: ShaderMaterial = blade.call()
		_blades.append([material, part])
		_inside.append(model._add(_plate(sections, place, 0.0045 * i, tall, holes).commit(), material))
	for end in ENDS:
		var material: ShaderMaterial = blade.call()
		_arms.append(material)
		_inside.append(model._add(_arm(sections, place, end, material).commit(), material))


## `open`: from 0 to 1.
func move(open: float) -> void:
	var angle := asin(open * sin(SWINGS))
	var along := -_hand * _side * _reach * (1.0 - cos(angle))
	for blade in _blades:
		blade[0].set_shader_parameter("moved", Vector3(along, _side * _height * open, 0.0) * blade[1])
	for arm in _arms:
		arm.set_shader_parameter("turned", _hand * angle)
	if _wing:
		_wing.set_shader_parameter("slot_above" if _side > 0.0 else "slot_below", open > 0.002)
	for part in _inside:
		part.visible = open > 0.002


## Flush with the skin, whose slope it follows.
func _cap(sections: Array[Section], place: float) -> Shell:
	var skin := Shell.new()
	var steps := _with_ends(sections)
	var rows: Array[PackedVector3Array] = []
	for s: Section in steps:
		var ahead := s.point(place - CAP / s.chord, 0.5 + 0.5 * _side)
		var behind := s.point(place + CAP / s.chord, 0.5 + 0.5 * _side)
		var off := Vector3(0, behind.z - ahead.z, ahead.y - behind.y).normalized() * _side
		rows.append(PackedVector3Array([ahead + off * PROUD, (ahead + behind) / 2.0 + off * (PROUD + 0.0003), behind + off * PROUD, behind - off * THICK, ahead - off * THICK]))
	# The top in four pieces, split so that the line keeps its width around the corners.
	var half := rows.size() / 2
	for piece: Array in [[1, 0, 0, half], [1, 2, 0, half], [0, 1, half, rows.size() - 1], [2, 1, half, rows.size() - 1], [2, 3, 0, rows.size() - 1], [3, 4, 0, rows.size() - 1], [4, 0, 0, rows.size() - 1]]:
		var top: bool = 1 in piece.slice(0, 2)
		var normal: Vector3 = Vector3.UP * _side if top else {2: Vector3.BACK, 3: Vector3.DOWN * _side, 4: Vector3.FORWARD}[piece[0]]
		skin.shut()
		for i in range(piece[2], piece[3] + 1):
			skin.start()
			for corner: int in piece.slice(0, 2):
				var edge := CAP if corner == 1 and i > 0 and i < rows.size() - 1 else 0.0
				skin.add(rows[i][corner], normal, Vector2.ZERO, Vector2(edge if top else 1.0, 0))
			if i > piece[2]:
				skin.join_last_two()
	_close(skin, rows[0], -1.0)
	_close(skin, rows[-1], 1.0)
	return skin


## The same sections, and one just inside each end, so that the line around the cap is as thin there.
func _with_ends(sections: Array[Section]) -> Array:
	return [sections[0], _between(sections, CAP)] + sections.slice(1, -1) + [_between(sections, _long(sections) - CAP), sections[-1]]


static func _long(sections: Array[Section]) -> float:
	return absf(sections[-1].at.x - sections[0].at.x)


## The wing so far from the inner end.
static func _between(sections: Array[Section], out: float) -> Section:
	for i in range(1, sections.size()):
		var a := sections[i - 1]
		var b := sections[i]
		if absf(b.at.x - sections[0].at.x) >= out or i == sections.size() - 1:
			var t := inverse_lerp(absf(a.at.x), absf(b.at.x), absf(sections[0].at.x) + out)
			var s := Section.new()
			s.at = a.at.lerp(b.at, t)
			s.up = a.up
			s.laminar = a.laminar
			for what: String in ["chord", "thick", "camber", "pitch"]:
				s.set(what, lerpf(a.get(what), b.get(what), t))
			return s
	return sections[0]


## Hangs below the cap, `behind` the first one, with a lip along its lower edge.
func _plate(sections: Array[Section], place: float, behind: float, tall: float, holes: bool) -> Shell:
	var skin := Shell.new()
	var off := Vector3(0, 0, behind)
	var ends: Array[PackedVector3Array] = []
	var top := func(s: Section) -> Vector3: return s.point(place, 0.5 + 0.5 * _side) + off - Vector3.UP * _side * THICK
	var down := Vector3.DOWN * _side
	for face: Array in [[Vector2(-BLADE, 0.0), Vector2(-BLADE, tall), Vector3.FORWARD], [Vector2(BLADE, 0.0), Vector2(BLADE, tall), Vector3.BACK], [Vector2(-BLADE, tall), Vector2(LIP, tall), down],
			[Vector2(LIP, tall), Vector2(LIP, tall - 0.002), Vector3.BACK], [Vector2(LIP, tall - 0.002), Vector2(BLADE, tall - 0.002), -down]]:
		if holes and absf(face[2].z) > 0.5 and face[1].y - face[0].y > 0.01:
			_with_holes(skin, sections, top, face[0].x, tall, face[2])
			continue
		skin.shut()
		for i in sections.size():
			var at: Vector3 = top.call(sections[i])
			skin.start()
			for corner: Vector2 in [face[0], face[1]]:
				skin.add(at + down * corner.y + Vector3(0, 0, corner.x), face[2], Vector2.ZERO, Vector2.ONE)
			if i > 0:
				skin.join_last_two()
	for i: int in [0, sections.size() - 1]:
		var at: Vector3 = top.call(sections[i])
		ends.append(PackedVector3Array([at + Vector3(0, 0, -BLADE), at + Vector3(0, 0, BLADE), at + down * tall + Vector3(0, 0, BLADE), at + down * tall + Vector3(0, 0, -BLADE)]))
	_close(skin, ends[0], -1.0)
	_close(skin, ends[1], 1.0)
	return skin


## Pointed plates side by side, with their points at the skin.
func _teeth(sections: Array[Section], place: float, tall: float) -> Shell:
	var skin := Shell.new()
	var down := Vector3.DOWN * _side
	var wide := _long(sections) / TEETH
	for i in TEETH:
		var ring := PackedVector3Array()
		for corner: Vector2 in [Vector2(i + 0.03, tall), Vector2(i + 0.47, 0.0), Vector2(i + 0.53, 0.0), Vector2(i + 0.97, tall)]:
			ring.append(_between(sections, corner.x * wide).point(place, 0.5 + 0.5 * _side) + down * corner.y)
		for face: float in [-1.0, 1.0]:
			var side := PackedVector3Array()
			for p in ring:
				side.append(p + Vector3(0, 0, face * BLADE))
			_fan(skin, side, Vector3(0, 0, face))
	return skin


## One side of a plate with two rows of holes, by turns: each in a square of its own.
func _with_holes(skin: Shell, sections: Array[Section], top: Callable, across: float, tall: float, normal: Vector3) -> void:
	const SIDES := 16
	var down := Vector3.DOWN * _side
	var high := tall / 2.0
	var count := maxi(roundi(_long(sections) / (high * 1.25)), 1)
	var wide := _long(sections) / count
	for row in 2:
		for i in count:
			var middle := (i + 0.5) * wide
			var ring: Array[Array] = []
			for k in SIDES + 1:
				var round_it := Vector2.from_angle(TAU * k / SIDES)
				var square := round_it / maxf(absf(round_it.x), absf(round_it.y)) * Vector2(wide / 2.0, high / 2.0)
				var hole := round_it * 0.30 * minf(high, wide)
				var found := []
				for p: Vector2 in [hole, square]:
					var at: Vector3 = top.call(_between(sections, clampf(middle + p.x, 0.0, _long(sections))))
					found.append(at + down * (high * (row + 0.5) + p.y) + Vector3(0, 0, across))
				ring.append(found)
			skin.shut()
			for k in SIDES + 1:
				skin.start()
				for p: Vector3 in ring[k]:
					skin.add(p, normal, Vector2.ZERO, Vector2.ONE)
				if k > 0:
					skin.join_last_two()


## A flat bar with round ends, behind the blade. It lies along the wing and turns around its end.
func _arm(sections: Array[Section], place: float, end: float, material: ShaderMaterial) -> Shell:
	const HALF := 0.011
	const ROUND := 8
	var skin := Shell.new()
	var down := Vector3.DOWN * _side * DEEP
	var far := _long(sections) * end
	var on := _between(sections, far)
	var at := on.point(place, 0.5 + 0.5 * _side) + down
	# It leads outwards on the top and inwards below.
	var from := at - Vector3(_hand * _side * _reach, 0, 0)
	material.set_shader_parameter("hinge_at", from)
	material.set_shader_parameter("hinge_along", Vector3.BACK)
	var outline := PackedVector2Array()
	for half in 2:
		for k in ROUND + 1:
			outline.append(Vector2(_reach * (1 - half), 0) + Vector2.from_angle(-PI / 2.0 + PI * (k / float(ROUND) + half)) * HALF)
	var lies := func(p: Vector2, aft: float) -> Vector3: return from + Vector3(_hand * _side * p.x, p.y, aft)
	for aft: float in [0.016, 0.021]:
		var face := PackedVector3Array()
		for p in outline:
			face.append(lies.call(p, aft))
		_fan(skin, face, Vector3.FORWARD if aft < 0.018 else Vector3.BACK)
	skin.shut()
	for k in outline.size() + 1:
		var p := outline[k % outline.size()]
		var middle := Vector2(clampf(p.x, 0.0, _reach), 0.0)
		var normal := Vector3(_hand * _side * (p - middle).x, (p - middle).y, 0.0).normalized()
		skin.start()
		for aft: float in [0.016, 0.021]:
			skin.add(lies.call(p, aft), normal, Vector2.ZERO, Vector2.ONE)
		if k > 0:
			skin.join_last_two()
	return skin


func _close(skin: Shell, ring: PackedVector3Array, out: float) -> void:
	_fan(skin, ring, Vector3(_hand * out, 0, 0))


static func _fan(skin: Shell, ring: PackedVector3Array, normal: Vector3) -> void:
	skin.shut()
	skin.start()
	var first := skin.points.size()
	for p in ring:
		skin.add(p, normal, Vector2.ZERO, Vector2.ONE)
	for k in range(1, ring.size() - 1):
		skin._triangle(first, first + k, first + k + 1)
