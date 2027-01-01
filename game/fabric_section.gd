class_name FabricSection
extends HullSection
## The cut across a hull covered with fabric, which is flat between the battens under it. Its right side comes from the
## simulation, as many points from the bottom to the top: see `Fabric` in soaring-core. Places around it are angles again, and
## those of the battens are the same all along the hull.

## Half the width and the height of each, metres.
var side: PackedVector2Array
## Which is the widest.
var middle := 0


## `from` and `to` are the sides of the two nearest rings, of which the second counts by `part_of`. Their widths are parts
## of half the width here, and their heights parts of the height.
func _init(from: PackedVector2Array, to: PackedVector2Array, part_of: float, widest: int, low: float, tall: float, half: float) -> void:
	middle = widest
	side.resize(from.size())
	var scaled := Vector2(half, tall)
	var foot_at := Vector2(0.0, low)
	for i in from.size():
		side[i] = from[i].lerp(to[i], part_of) * scaled + foot_at
	wide = half
	waist = side[middle].y
	over = maxf(low + tall - waist, 0.0005)
	under = maxf(waist - low, 0.0005)


## The angle of each of its points, for both sides: from the top on the left down and up again.
func turns() -> PackedFloat32Array:
	var all := PackedFloat32Array()
	for i in range(side.size() - 1, 0, -1):
		all.append(PI - _angle(i))
	for i in side.size():
		all.append(TAU + _angle(i))
	return all


func _angle(i: float) -> float:
	return PI / 2.0 * (i / middle - 1.0 if i < middle else (i - middle) / (side.size() - 1 - middle))


## Which point an angle is, and where between two.
func _place(angle: float) -> float:
	var turn := atan2(sin(angle), absf(cos(angle))) / (PI / 2.0)
	return clampf((1.0 + turn) * middle if turn < 0.0 else middle + turn * (side.size() - 1 - middle), 0.0, side.size() - 1.0)


func _at(place: float) -> Vector2:
	var i := mini(int(place), side.size() - 2)
	return side[i].lerp(side[i + 1], place - i)


func _outwards(i: int) -> Vector2:
	# At both ends, the other side goes on as its mirror.
	if i == 0:
		return Vector2(0, -1)
	if i == side.size() - 1:
		return Vector2(0, 1)
	var way := side[i + 1] - side[i - 1]
	return Vector2(way.y, -way.x).normalized()


## Square to the skin there, outwards.
func outwards(angle: float) -> Vector2:
	var place := _place(angle)
	var i := mini(int(place), side.size() - 2)
	var way := _outwards(i).lerp(_outwards(i + 1), place - i)
	return Vector2(way.x * signf(cos(angle)), way.y)


func point(angle: float, inside := 0.0) -> Vector2:
	var at := _at(_place(angle))
	var hand := signf(cos(angle))
	if inside > 0.0:
		var way := outwards(angle)
		at = Vector2(maxf(at.x - way.x * hand * inside, 0.002), at.y - way.y * inside)
	return Vector2(at.x * hand, at.y)


## The point at this height, as a number between those of its neighbours.
func _height(up: float) -> float:
	for i in range(1, side.size()):
		if side[i].y >= up:
			return i - 1 + clampf((up - side[i - 1].y) / maxf(side[i].y - side[i - 1].y, 1e-6), 0.0, 1.0)
	return side.size() - 1.0


func angle_at(up: float) -> float:
	return _angle(_height(up))


func half_at(up: float) -> float:
	return _at(_height(up)).x


func lower_at(aside: float, inside := 0.0) -> float:
	for i in range(1, middle + 1):
		if side[i].x >= absf(aside):
			return lerpf(side[i - 1].y, side[i].y, clampf((absf(aside) - side[i - 1].x) / maxf(side[i].x - side[i - 1].x, 1e-6), 0.0, 1.0)) + inside
	return waist


func upper_at(aside: float) -> float:
	for i in range(side.size() - 2, middle - 1, -1):
		if side[i].x >= absf(aside):
			return lerpf(side[i + 1].y, side[i].y, clampf((absf(aside) - side[i + 1].x) / maxf(side[i].x - side[i + 1].x, 1e-6), 0.0, 1.0))
	return waist


func normal_at(up: float) -> Vector2:
	return outwards(angle_at(up))


func outside(at: Vector2) -> float:
	if at.y >= side[-1].y:
		return at.y - side[-1].y
	if at.y <= side[0].y:
		return side[0].y - at.y
	# The nearest of all strips.
	var here := Vector2(absf(at.x), at.y)
	var near := INF
	for i in side.size() - 1:
		near = minf(near, here.distance_to(Geometry2D.get_closest_point_to_segment(here, side[i], side[i + 1])))
	return near if here.x > half_at(at.y) else -near
