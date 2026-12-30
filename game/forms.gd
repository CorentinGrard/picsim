class_name Forms
extends RefCounted
## Shapes from which cockpits are made, each with a look and a node that it belongs to, `STILL` unless it moves. `finish` turns them
## into meshes, with the light of the sky that reaches each point.
##
## x to the right, y up, z to the rear, metres.

const STILL := "still"

## Where the nodes that move turn. All points are given as they are at rest.
var pivots := {}
var light := Daylight.new()
## Whoever looks at open surfaces.
var eye := Vector3.ZERO
## Where the pieces come from now on: seats are made once for each person.
var node := STILL
## For each node: look and sharpness, with their triangles.
var _pieces := {}


# --- Lines ------------------------------------------------------------------------------------------------

## A curve through all points, cut into equal steps.
static func smooth(points: PackedVector3Array, count: int) -> PackedVector3Array:
	var p := PackedVector3Array([2.0 * points[0] - points[1]])
	p.append_array(points)
	p.append(2.0 * points[-1] - points[-2])
	var fine := PackedVector3Array()
	for i in range(1, p.size() - 2):
		for k in 12:
			fine.append(p[i].cubic_interpolate(p[i + 1], p[i - 1], p[i + 2], k / 12.0))
	fine.append(points[-1])
	return even(fine, count)


static func even(points: PackedVector3Array, count: int) -> PackedVector3Array:
	var along := PackedFloat32Array([0.0])
	for i in range(1, points.size()):
		along.append(along[-1] + points[i].distance_to(points[i - 1]))
	var made := PackedVector3Array()
	var i := 0
	for k in count:
		var at := along[-1] * k / (count - 1)
		while i < points.size() - 2 and along[i + 1] < at:
			i += 1
		made.append(points[i].lerp(points[i + 1], clampf((at - along[i]) / maxf(along[i + 1] - along[i], 1e-9), 0.0, 1.0)))
	return made


## Of several numbers in equal steps, the one at `part` of the way.
static func at_part(values: Array, part: float) -> float:
	var x := clampf(part, 0.0, 1.0) * (values.size() - 1)
	var i := mini(int(x), values.size() - 2)
	return lerpf(values[i], values[i + 1], x - i) if values.size() > 1 else values[0]


## Around the z axis of `place`: a rectangle with round corners.
static func rounded(middle: Vector2, size: Vector2, corner: float, steps := 5) -> PackedVector2Array:
	var ring := PackedVector2Array()
	for i in 4:
		var side: Vector2 = [Vector2(1, 1), Vector2(-1, 1), Vector2(-1, -1), Vector2(1, -1)][i]
		for k in steps:
			ring.append(middle + side * (size / 2.0 - Vector2(corner, corner)) + Vector2.from_angle((i + k / float(steps - 1)) * PI / 2) * corner)
	return ring


static func circle(middle: Vector2, radius: float, sides := 48) -> PackedVector2Array:
	var ring := PackedVector2Array()
	for k in sides:
		ring.append(middle + Vector2.from_angle(TAU * k / sides) * radius)
	return ring


# --- Pieces -----------------------------------------------------------------------------------------------

## Keeps triangles. `sharp`: edges look sharp where faces meet at more than so many degrees.
func take(faces: PackedVector3Array, look: String, sharp := 40.0) -> void:
	if not _pieces.has(node):
		_pieces[node] = {}
	var key := "%s %d" % [look, sharp]
	if _pieces[node].has(key):
		_pieces[node][key].append_array(faces)
	else:
		_pieces[node][key] = faces


## Its triangles the other way round.
static func _turned_over(faces: PackedVector3Array) -> PackedVector3Array:
	for i in range(0, faces.size(), 3):
		var kept := faces[i]
		faces[i] = faces[i + 1]
		faces[i + 1] = kept
	return faces


## With its front outside.
static func _outwards(faces: PackedVector3Array) -> PackedVector3Array:
	var volume := 0.0
	var middle := faces[0]
	for i in range(0, faces.size(), 3):
		volume += (faces[i] - middle).dot((faces[i + 1] - middle).cross(faces[i + 2] - middle))
	return _turned_over(faces) if volume > 0.0 else faces


static func _towards(faces: PackedVector3Array, to: Vector3) -> PackedVector3Array:
	var sum := 0.0
	for i in range(0, faces.size(), 3):
		sum += (faces[i + 2] - faces[i]).cross(faces[i + 1] - faces[i]).dot(to - faces[i])
	return _turned_over(faces) if sum < 0.0 else faces


static func _quads(faces: PackedVector3Array, before: PackedVector3Array, after: PackedVector3Array, around: bool) -> void:
	var n := before.size()
	for k in n if around else n - 1:
		var l := (k + 1) % n
		faces.append_array(PackedVector3Array([before[k], before[l], after[l], before[k], after[l], after[k]]))


static func _cap(faces: PackedVector3Array, ring: PackedVector3Array, last: bool) -> void:
	var middle := Vector3.ZERO
	for p in ring:
		middle += p
	middle /= ring.size()
	for k in ring.size():
		var l := (k + 1) % ring.size()
		faces.append_array(PackedVector3Array([middle, ring[k], ring[l]] if last else [middle, ring[l], ring[k]]))


## A surface through rows of points, seen from `to`, or from the eye.
func sheet(rows: Array[PackedVector3Array], look: String, sharp := 40.0, to := Vector3.INF) -> void:
	var faces := PackedVector3Array()
	for i in rows.size() - 1:
		_quads(faces, rows[i], rows[i + 1], false)
	take(_towards(faces, eye if to == Vector3.INF else to), look, sharp)


## The same as thick as cardboard, so that its edges show.
func shell(rows: Array[PackedVector3Array], look: String, thick: float, sharp := 40.0, to := Vector3.INF) -> void:
	var front := PackedVector3Array()
	for i in rows.size() - 1:
		_quads(front, rows[i], rows[i + 1], false)
	var sum := 0.0
	var from := eye if to == Vector3.INF else to
	for i in range(0, front.size(), 3):
		sum += (front[i + 2] - front[i]).cross(front[i + 1] - front[i]).dot(from - front[i])
	var side := signf(sum)
	var back: Array[PackedVector3Array] = []
	var n := rows[0].size()
	for i in rows.size():
		var row := PackedVector3Array()
		for k in n:
			var a := rows[mini(i + 1, rows.size() - 1)][k] - rows[maxi(i - 1, 0)][k]
			var b := rows[i][mini(k + 1, n - 1)] - rows[i][maxi(k - 1, 0)]
			row.append(rows[i][k] + a.cross(b).normalized() * thick * side)
		back.append(row)
	var faces := front
	for i in rows.size() - 1:
		_quads(faces, back[i + 1], back[i], false)
	_quads(faces, back[0], rows[0], false)
	_quads(faces, rows[-1], back[-1], false)
	var left: Array[PackedVector3Array] = [PackedVector3Array(), PackedVector3Array(), PackedVector3Array(), PackedVector3Array()]
	for i in rows.size():
		left[0].append(rows[i][0])
		left[1].append(back[i][0])
		left[2].append(back[i][n - 1])
		left[3].append(rows[i][n - 1])
	_quads(faces, left[0], left[1], false)
	_quads(faces, left[2], left[3], false)
	take(_outwards(faces), look, sharp)


## A closed body through rings of points.
func body(rings: Array[PackedVector3Array], look: String, sharp := 40.0, ends := true) -> void:
	var faces := PackedVector3Array()
	for i in rings.size() - 1:
		_quads(faces, rings[i], rings[i + 1], true)
	if ends:
		_cap(faces, rings[0], false)
		_cap(faces, rings[-1], true)
	take(_outwards(faces), look, sharp)


## A body whose rings follow each other all the way round, like a frame.
func hoop(rings: Array[PackedVector3Array], look: String, sharp := 40.0) -> void:
	var faces := PackedVector3Array()
	for i in rings.size():
		_quads(faces, rings[i], rings[(i + 1) % rings.size()], true)
	take(_outwards(faces), look, sharp)


## Two directions across a path at each of its points, that turn as little as possible.
static func frames(path: PackedVector3Array) -> Array[Basis]:
	var found: Array[Basis] = []
	var first := Vector3.ZERO
	for i in path.size():
		var along := (path[mini(i + 1, path.size() - 1)] - path[maxi(i - 1, 0)]).normalized()
		if i == 0:
			first = along.cross(Vector3.UP if absf(along.y) < 0.9 else Vector3.BACK)
		first = (first - along * first.dot(along)).normalized()
		found.append(Basis(first, along.cross(first), along))
	return found


## Along a path, with a `radius` for its points in equal steps. `count` makes it a curve of so many points, `domes` its ends round,
## and `flat` squeezes it.
func tube(path: PackedVector3Array, radius: Array, look: String, sides := 14, count := 0, domes := false, flat := 1.0, sharp := 50.0) -> void:
	if count > 0:
		path = smooth(path, count)
	var across := frames(path)
	var rings: Array[PackedVector3Array] = []
	var last := path.size() - 1
	for i in path.size():
		rings.append(_ring(path[i], across[i], at_part(radius, i / float(last)), sides, flat))
	if domes:
		for k in range(1, 6):
			var a := k / 5.0 * PI / 2 * 0.95
			var r0: float = radius[0]
			var r1: float = radius[-1]
			rings.push_front(_ring(path[0] - across[0].z * sin(a) * r0 * flat, across[0], r0 * cos(a), sides, flat))
			rings.append(_ring(path[last] + across[last].z * sin(a) * r1 * flat, across[last], r1 * cos(a), sides, flat))
	body(rings, look, sharp)


static func _ring(at: Vector3, across: Basis, radius: float, sides: int, flat: float) -> PackedVector3Array:
	var ring := PackedVector3Array()
	for k in sides:
		var a := TAU * k / sides
		ring.append(at + (across.x * cos(a) + across.y * sin(a) * flat) * radius)
	return ring


## A body made on a lathe: `profile` holds distances from the axis and along it.
func turned(profile: Array[Vector2], at: Vector3, axis: Vector3, look: String, sides := 24, sharp := 40.0, ends := true) -> void:
	var up := axis.normalized()
	var a := up.cross(Vector3.UP if absf(up.y) < 0.9 else Vector3.RIGHT).normalized()
	var across := Basis(a, up.cross(a), up)
	var rings: Array[PackedVector3Array] = []
	for p in profile:
		rings.append(_ring(at + up * p.y, across, maxf(p.x, 1e-5), sides, 1.0))
	body(rings, look, sharp, ends)


## A block with softened edges.
func box(size: Vector3, at: Vector3, look: String, turn := Basis.IDENTITY, bevel := 0.002) -> void:
	var h := size / 2.0
	var b := minf(bevel, minf(h.x, minf(h.y, h.z)) * 0.9)
	var corner := func(s: Vector3, flat: int) -> Vector3:
		var p := s * (h - Vector3(b, b, b))
		p[flat] = s[flat] * h[flat]
		return at + turn * p
	var faces := PackedVector3Array()
	var add := func(points: Array) -> void:
		var out := Vector3.ZERO
		for p: Vector3 in points:
			out += p - at
		if (points[2] - points[0]).cross(points[1] - points[0]).dot(out) < 0.0:
			points.reverse()
		for i in range(1, points.size() - 1):
			faces.append_array(PackedVector3Array([points[0], points[i], points[i + 1]]))
	for axis in 3:
		var u := (axis + 1) % 3
		var v := (axis + 2) % 3
		for side: float in [-1.0, 1.0]:
			var ring := []
			for uv: Array in [[-1, -1], [1, -1], [1, 1], [-1, 1]]:
				var s := Vector3.ZERO
				s[axis] = side
				s[u] = uv[0]
				s[v] = uv[1]
				ring.append(corner.call(s, axis))
			add.call(ring)
			# Edges between this axis and the next.
			for other: float in [-1.0, 1.0]:
				var a := Vector3.ZERO
				a[axis] = side
				a[u] = other
				a[v] = -1.0
				var c := a
				c[v] = 1.0
				add.call([corner.call(a, axis), corner.call(c, axis), corner.call(c, u), corner.call(a, u)])
	for x: float in [-1.0, 1.0]:
		for y: float in [-1.0, 1.0]:
			for z: float in [-1.0, 1.0]:
				var s := Vector3(x, y, z)
				add.call([corner.call(s, 0), corner.call(s, 1), corner.call(s, 2)])
	take(faces, look, 60.0)


## A flat plate with holes. Its front is the x and y of `place`, seen from its z.
func plate(outline: PackedVector2Array, holes: Array[PackedVector2Array], thick: float, place: Transform3D, look: String, bevel := 0.0008, fine := 0.022) -> void:
	var rims: Array[PackedVector2Array] = [outline]
	rims.append_array(holes)
	var fronts: Array[PackedVector2Array] = []
	for i in rims.size():
		# The outline gets smaller at the front, and holes get wider.
		fronts.append(_moved(rims[i], -bevel if i == 0 else bevel))
	var flat := Daylight.plate(fronts[0], fronts.slice(1), fine)
	var faces := PackedVector3Array()
	for p in flat:
		faces.append(place * Vector3(p.x, p.y, 0.0))
	take(_towards(faces, place * Vector3(0, 0, 1)), look, 20.0)
	var edges := PackedVector3Array()
	for i in rims.size():
		var rings: Array[PackedVector3Array] = [_lifted(fronts[i], 0.0, place), _lifted(rims[i], -bevel, place), _lifted(rims[i], -thick, place)]
		var strip := PackedVector3Array()
		for k in 2:
			_quads(strip, rings[k], rings[k + 1], true)
		strip = _outwards_of(strip, place, rims[i], i > 0)
		edges.append_array(strip)
	take(edges, look, 60.0)


static func _outwards_of(strip: PackedVector3Array, place: Transform3D, ring: PackedVector2Array, inside: bool) -> PackedVector3Array:
	var middle := Vector2.ZERO
	for p in ring:
		middle += p
	middle /= ring.size()
	var to := place * Vector3(middle.x, middle.y, 0.0)
	var sum := 0.0
	for i in range(0, strip.size(), 3):
		sum += (strip[i + 2] - strip[i]).cross(strip[i + 1] - strip[i]).dot(to - strip[i])
	return _turned_over(strip) if (sum < 0.0) == inside else strip


static func _lifted(ring: PackedVector2Array, up: float, place: Transform3D) -> PackedVector3Array:
	var made := PackedVector3Array()
	for p in ring:
		made.append(place * Vector3(p.x, p.y, up))
	return made


## A closed line moved outwards.
static func _moved(ring: PackedVector2Array, by: float) -> PackedVector2Array:
	var area := 0.0
	for i in ring.size():
		area += ring[i].cross(ring[(i + 1) % ring.size()])
	var made := PackedVector2Array()
	for i in ring.size():
		var along := (ring[(i + 1) % ring.size()] - ring[i - 1]).normalized()
		made.append(ring[i] + Vector2(along.y, -along.x) * by * signf(area))
	return made


# --- All together -----------------------------------------------------------------------------------------

## Everything that light falls on, with how bright each look is, but for what is too small to matter.
func gather(bright: Dictionary, small: String) -> void:
	for name: String in _pieces:
		if name == small:
			continue
		for key: String in _pieces[name]:
			light.add(_pieces[name][key], bright.get(key.get_slice(" ", 0), 0.3))


## One mesh for each node, as children of `parent`. `material` gives that of a look.
func finish(parent: Node3D, material: Callable) -> Dictionary:
	var made := {}
	for name: String in _pieces:
		var pivot: Vector3 = pivots.get(name, Vector3.ZERO)
		var mesh := ArrayMesh.new()
		var thing := MeshInstance3D.new()
		thing.name = name
		for key: String in _pieces[name]:
			var faces: PackedVector3Array = _pieces[name][key]
			mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, light.finish(Transform3D(Basis.IDENTITY, -pivot) * faces, float(key.get_slice(" ", 1)), Transform3D(Basis.IDENTITY, pivot)))
			mesh.surface_set_material(mesh.get_surface_count() - 1, material.call(key.get_slice(" ", 0)))
		thing.mesh = mesh
		thing.position = pivot
		parent.add_child(thing)
		made[name] = thing
	return made
