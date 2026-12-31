class_name Fairings
## Rounded covers where wings and wheels meet the hull. All follow the hull that the simulation flies, so every type gets
## its own from the same few lines.

## Of straight lines towards the corner, for curves close to a quarter of an ellipse.
const ROUND := 0.56

var _model: GliderModel


func _init(model: GliderModel) -> void:
	_model = model


## Half the width of the hull at this height, metres.
func half_at(aft: float, up: float) -> float:
	var here := _model.hull_at(aft)
	var part := minf(absf(up - here.x) / maxf(here.z, 0.001), 0.995)
	var power := _model.power_at(aft)
	return here.y * pow(1.0 - pow(part, power), 1.0 / power)


## Where the right side of the hull is this high.
func _on(aft: float, up: float) -> Vector3:
	return Vector3(half_at(aft, up), up, aft)


## From there, this far up along the skin of the hull (or down).
func _climb(aft: float, up: float, far: float) -> Vector3:
	const STEPS := 6
	var here := _model.hull_at(aft)
	var power := _model.power_at(aft)
	var at := Vector2(half_at(aft, up), up)
	for i in STEPS:
		var out := pow(at.x / maxf(here.y, 0.001), power - 1.0) / maxf(here.y, 0.001)
		var part := (at.y - here.x) / maxf(here.z, 0.001)
		var rise := signf(part) * pow(absf(part), power - 1.0) / maxf(here.z, 0.001)
		at += Vector2(-rise, out).normalized() * far / STEPS
		# Never over the top.
		at.y = clampf(at.y, here.x - 0.97 * here.z, here.x + 0.97 * here.z)
		at.x = half_at(aft, at.y)
	return Vector3(at.x, at.y, aft)


## The corner between a wing and the side of the hull, hollow above and below, tight at the nose and wider to the rear,
## where it runs out along the hull. `section` gives the wing at a distance out, `free` is how far from the middle its
## moving parts start. It lies this far above the wing, `lift`, where its colour must hide that of the wing. Returns how
## far out it reaches.
func add_wing_root(skin: GliderModel.Shell, section: Callable, hand: float, free: float, size: float, lift := 0.0) -> float:
	const AROUND := 24
	const BEHIND := 12
	var wing := func(out: float, u: float) -> Vector3:
		var s: GliderModel.Section = section.call(out)
		var p := s.point(pow(absf(u), 1.7), 1.0 if u > 0.0 else 0.0)
		return Vector3(absf(p.x), p.y, p.z)
	var chord: float = section.call(_model.hull_at(0.3).y).chord
	var columns: Array[Array] = []
	var widest := 0.0
	var foot := Vector3.ZERO
	var last_side := 1.0
	# Around the wing, from its rear edge below to that above.
	for k in range(-AROUND, AROUND + 1):
		var u := k / float(AROUND)
		var corner: Vector3 = wing.call(_model.hull_at(0.3).y, u)
		for i in 4:
			corner = wing.call(half_at(corner.z, corner.y), u)
		var along: Vector3 = wing.call(corner.x, minf(u + 0.02, 1.0)) - wing.call(corner.x, maxf(u - 0.02, -1.0))
		var rear := smoothstep(0.0, 1.0, pow(absf(u), 1.7))
		# Straight up at the rear edge, as behind it.
		var away := Vector2(along.z, -along.y).normalized()
		away.y *= 1.0 - rear
		# None where the wing lies on top of the hull.
		var here := _model.hull_at(corner.z)
		var side := smoothstep(0.0, 0.09, here.x + here.z - corner.y)
		var out := side * minf(size * chord * lerpf(0.045, 0.11, rear), maxf(free - 0.02 - corner.x, 0.02)) + 0.001
		var up := side * size * chord * lerpf(0.035, 0.07 if u > 0.0 else 0.055, rear) + 0.0005
		var end: Vector3 = wing.call(corner.x + out, u)
		var before: Vector3 = wing.call(corner.x + 0.9 * out, u)
		var above := Vector3(0, away.x, away.y) * lift
		columns.append(_column(end + above, (end - before) * 10.0, _climb(corner.z + away.y * up, corner.y, away.x * up), _climb(corner.z + away.y * up * 0.9, corner.y, away.x * up * 0.9)))
		widest = maxf(widest, end.x)
		foot = corner
		last_side = side
	# Behind it, where both halves meet in an edge that bends into the hull.
	if last_side < 0.05:
		_add_saddle(skin, wing, hand, chord)
		return widest
	var run := (size * chord * 0.13 + 0.09) * last_side
	size *= last_side
	var from: Vector3 = columns[-1][0]
	var last := _on(from.z + run, foot.y - 0.02 * run)
	var way := (last - _on(last.z - 0.02, last.y)) * run / 0.02
	for q in range(1, BEHIND + 1):
		var t := q / float(BEHIND)
		var t2 := t * t
		var t3 := t2 * t
		var edge := from * (2.0 * t3 - 3.0 * t2 + 1.0) + (foot - from) * 1.2 * (t3 - 2.0 * t2 + t) + last * (3.0 * t2 - 2.0 * t3) + way * 1.2 * (t3 - t2)
		# The edge comes down to the hull as the wing would.
		var base := _on(edge.z + (foot.z - from.z) * (1.0 - t), edge.y + (foot.y - from.y) * (1.0 - t))
		edge.x = maxf(edge.x, base.x)
		var part := clampf((edge.z - from.z) / run, 0.0, 1.0)
		var left := (1.0 - part) * (1.0 - part) * (1.0 + 2.0 * part)
		var over := size * chord * 0.07 * left
		var below := size * chord * 0.055 * left
		columns.append(_column(edge, edge - base, _climb(base.z, base.y, over), _climb(base.z, base.y, 0.9 * over)))
		columns.push_front(_column(edge, edge - base, _climb(base.z, base.y, -below), _climb(base.z, base.y, -0.9 * below)))
	_sew(skin, columns, hand, Vector3.RIGHT)
	return widest


## Fills the gap between a wing and the hull that carries it from below, and runs out behind it.
func _add_saddle(skin: GliderModel.Shell, wing: Callable, hand: float, chord: float) -> void:
	const LONG := 40
	var front: Vector3 = wing.call(0.0, 0.0)
	var lead := front.z
	var rear: Vector3 = wing.call(0.0, 1.0)
	var run := 0.22 * chord
	# Not under the glass.
	front.z = maxf(front.z, _model.glass_ends())
	var columns: Array[Array] = []
	for k in LONG + 1:
		var aft := lerpf(front.z + 0.03 * chord, rear.z + run, k / float(LONG))
		var here := _model.hull_at(aft)
		var behind := clampf((aft - rear.z) / run, 0.0, 1.0)
		var wide := here.y * sqrt(smoothstep(0.0, 0.2 * chord, aft - front.z - 0.02 * chord)) * (1.0 - smoothstep(rear.z - 0.5 * chord, rear.z + run, aft))
		var under: Vector3 = wing.call(0.6 * wide, -pow(clampf((aft - lead) / (rear.z - lead), 0.0, 1.0), 1.0 / 1.7))
		var top := Vector3(0.6 * wide * (1.0 - behind), lerpf(under.y + 0.003, here.x + here.z, behind * behind * (3.0 - 2.0 * behind)), aft)
		var part := minf(0.85 * wide / maxf(here.y, 0.001), 0.95)
		var power := _model.power_at(aft)
		var low := Vector3(0.85 * wide, here.x + here.z * pow(1.0 - pow(part, power), 1.0 / power) - 0.002, aft)
		top.y = maxf(top.y, low.y)
		var corner := Vector3(top.x, lerpf(low.y, top.y, 0.35), aft)
		var found := []
		for i in 9:
			found.append(top.bezier_interpolate(corner, corner.lerp(low, 0.4), low, i / 8.0))
		columns.append(found)
	_sew(skin, columns, hand, Vector3(1, 1, 0))


## A hollow curve from one skin to another. `lead`: how the first one goes on away from the corner, as far as the corner
## is. `last`: a little before `to` on the way from the corner.
func _column(at: Vector3, lead: Vector3, to: Vector3, last: Vector3) -> Array:
	const ROWS := 10
	var a := at - lead * ROUND
	var b := to - (to - last) * 10.0 * ROUND
	var found := []
	for i in ROWS + 1:
		var t := i / float(ROWS)
		found.append(at.bezier_interpolate(a, b, to, t))
	return found


## A streamlined cover around the part of a wheel that sticks out of the belly.
class Cover:
	## Where it starts, is deepest and ends along the hull, metres aft.
	var from := 0.0
	var fullest := 0.0
	var to := 0.0
	var half := 0.1
	var deep := 0.05

	func _init(at: float, ahead: float, behind: float, half_width: float, depth: float) -> void:
		from = at - ahead
		to = at + behind
		fullest = at
		half = half_width
		deep = depth

	## How much of its size it has here.
	func size_at(aft: float) -> float:
		if aft <= from or aft >= to:
			return 0.0
		# Leaves the belly in a hollow curve at both ends, and is level around the wheel.
		return smoothstep(0.0, 0.8, (aft - from) / (fullest - from)) if aft < fullest else smoothstep(0.0, 0.8, (to - aft) / (to - fullest))

	## How far it reaches below the belly, with a soft foot.
	func depth_at(across: float, aft: float) -> float:
		var size := size_at(aft)
		var out := absf(across) / maxf(half * pow(size, 0.8), 0.001)
		var raw := deep * size * (1.0 - pow(minf(out, EDGE), 3.0))
		var soft := minf(0.02, 0.35 * deep * size)
		var least := deep * size * (1.0 - pow(EDGE, 3.0))
		return 0.5 * (raw + sqrt(raw * raw + soft * soft)) - 0.5 * (least + sqrt(least * least + soft * soft))

	const EDGE := 1.25


## Draws a cover below the hull. `belly` gives points of the hull for a distance across and aft.
func add_cover(skin: GliderModel.Shell, cover: Cover, belly: Callable) -> void:
	const LONG := 44
	const HALF := 14
	var columns: Array[Array] = []
	for i in LONG + 1:
		# Closer to each other at both ends.
		var aft := lerpf(cover.from, cover.to, 0.5 - 0.5 * cos(PI * i / LONG))
		var wide := maxf(cover.half * pow(cover.size_at(aft), 0.8), 0.002) * Cover.EDGE
		var column := []
		for k in range(-HALF, HALF + 1):
			var part := k / float(HALF)
			var across := wide * signf(part) * pow(absf(part), 0.8)
			column.append(belly.call(across, aft) + Vector3(0, 0.0004 - cover.depth_at(across, aft), 0))
		columns.append(column)
	_sew(skin, columns, 1.0, Vector3.DOWN, HALF)


## Joins columns of points, with normals from their neighbours. `test`: one of them, counted along the middle
## column, that looks `outwards`.
func _sew(skin: GliderModel.Shell, columns: Array[Array], hand: float, outwards: Vector3, test := -1) -> void:
	var facing := func(c: int, i: int) -> Vector3:
		var column := columns[c]
		var down: Vector3 = column[mini(i + 1, column.size() - 1)] - column[maxi(i - 1, 0)]
		var across: Vector3 = columns[mini(c + 1, columns.size() - 1)][i] - columns[maxi(c - 1, 0)][i]
		return down.cross(across)
	var turned := signf((facing.call(columns.size() >> 1, posmod(test, columns[0].size())) as Vector3).dot(outwards))
	for c in columns.size():
		skin.start()
		var normal := outwards
		for i in columns[c].size():
			var found: Vector3 = facing.call(c, i)
			if found.length() > 1e-9:
				normal = found.normalized() * turned
			var p: Vector3 = columns[c][i]
			skin.add(Vector3(hand * p.x, p.y, p.z), Vector3(hand * normal.x, normal.y, normal.z), Vector2.ZERO, Vector2.ONE)
		if c > 0:
			skin.join_last_two()
	skin.shut()
