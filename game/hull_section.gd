class_name HullSection
## A hull cut across: widest at some height, and closed above and below that by curves of their own, as most are. The canopy
## of older gliders is narrower than their hull, and stands on it: that is the hood.
##
## Places around it are angles: 0 is the widest place on the right, a quarter turn the top, and three quarters the bottom.

enum Arc {BELOW, ABOVE, HOOD}

## The angle of the crease on which a hood stands.
const CREASE := 0.95

## Height of the widest place, and half the width there.
var waist := 0.0
var wide := 0.001
## From there to the top of the hull itself, and down to the bottom.
var over := 0.001
var under := 0.001
## 2 for an ellipse, more for flatter sides with rounder corners.
var above := 2.0
var below := 2.0
## Where the hood stands, how far it rises above that, and half its width there.
var hooded := false
var crease := INF
var rises := 0.0
var foot := 0.0
var hood := 2.0
## How much of the curve above the waist is left below the hood.
var _left := PI / 2.0


## A hood that stands this high, up to there, from the curve of the hull inwards.
func put_hood(at: float, top: float, power: float) -> void:
	hooded = true
	crease = minf(at, waist + over)
	rises = maxf(top - crease, 0.0)
	hood = power
	foot = wide * _other((crease - waist) / over, above)
	_left = atan2((crease - waist) / over, foot / wide)


func bottom() -> float:
	return waist - under


func top() -> float:
	return crease + rises if hooded else waist + over


## Half the width of this arc, how high it is, and the height it starts from: what an ellipse would have.
func size(arc: Arc) -> Vector3:
	match arc:
		Arc.BELOW:
			return Vector3(wide, under, waist)
		Arc.ABOVE:
			return Vector3(wide, over, waist)
	return Vector3(foot, rises, crease)


func power(arc: Arc) -> float:
	return [below, above, hood][arc]


func arc_at(angle: float) -> Arc:
	if sin(angle) < 0.0:
		return Arc.BELOW
	return Arc.HOOD if hooded and sin(angle) > sin(CREASE) + 1e-5 else Arc.ABOVE


## Where that angle is on the arc, in parts of its size. Places stay evenly apart on flat sides too.
func part(angle: float, arc: Arc) -> Vector2:
	var side := signf(cos(angle))
	var turn := atan2(sin(angle), absf(cos(angle)))
	if hooded:
		if arc == Arc.ABOVE:
			turn = minf(turn / CREASE, 1.0) * _left
		elif arc == Arc.HOOD:
			turn = maxf(turn - CREASE, 0.0) / (PI / 2.0 - CREASE) * PI / 2.0
	var at := Vector2(absf(cos(turn)), sin(turn))
	var p := power(arc)
	at /= pow(pow(at.x, p) + pow(absf(at.y), p), 1.0 / p)
	return Vector2(at.x * side, at.y)


## The place on the skin, or so far inside it.
func point(angle: float, inside := 0.0) -> Vector2:
	var arc := arc_at(angle)
	var at := part(angle, arc)
	var of := size(arc)
	return Vector2(at.x * maxf(of.x - inside, 0.002), of.z + at.y * maxf(of.y - inside, 0.002))


## Where the right side is this high.
func angle_at(up: float) -> float:
	if up < waist:
		return -_turn((waist - up) / under, below)
	if not hooded:
		return _turn((up - waist) / over, above)
	if up <= crease:
		return _turn((up - waist) / over, above) / maxf(_left, 0.001) * CREASE
	return CREASE + _turn((up - crease) / maxf(rises, 0.001), hood) * (1.0 - CREASE / (PI / 2.0))


## Half its width at this height.
func half_at(up: float) -> float:
	if up < waist:
		return wide * _other((waist - up) / under, below)
	if up <= crease or not hooded:
		return wide * _other((up - waist) / over, above)
	return foot * _other((up - crease) / maxf(rises, 0.001), hood)


## The height of the skin below and above, so far from the middle.
func lower_at(aside: float, inside := 0.0) -> float:
	return waist - (under - inside) * _other(absf(aside) / wide, below)


func upper_at(aside: float) -> float:
	if hooded and absf(aside) < foot:
		return crease + rises * _other(absf(aside) / foot, hood)
	return waist + over * _other(absf(aside) / wide, above)


## Square to the right side at this height, outwards.
func normal_at(up: float) -> Vector2:
	var arc := Arc.BELOW if up < waist else Arc.HOOD if hooded and up > crease else Arc.ABOVE
	var of := size(arc)
	return normal(Vector2(half_at(up) / maxf(of.x, 0.0005), (up - of.z) / maxf(of.y, 0.0005)), arc).normalized()


## The same for a `part` of an arc, of any length.
func normal(at: Vector2, arc: Arc) -> Vector2:
	var p := power(arc) - 1.0
	var of := size(arc)
	return Vector2(signf(at.x) * pow(absf(at.x), p) / maxf(of.x, 0.0005), signf(at.y) * pow(absf(at.y), p) / maxf(of.y, 0.0005))


## About how far outside a place is, metres.
func outside(at: Vector2) -> float:
	var arc := Arc.BELOW if at.y < waist else Arc.HOOD if hooded and at.y > crease else Arc.ABOVE
	var of := size(arc)
	var p := power(arc)
	var far := pow(pow(absf(at.x) / maxf(of.x, 0.001), p) + pow(absf(at.y - of.z) / maxf(of.y, 0.001), p), 1.0 / p)
	return (far - 1.0) * minf(wide, (top() - bottom()) / 2.0)


## On a curve of this power, how far out it still is so far up, or the other way round. Both are parts of its size.
static func _other(part_of: float, p: float) -> float:
	return pow(maxf(1.0 - pow(clampf(part_of, 0.0, 1.0), p), 0.0), 1.0 / p)


static func _turn(up: float, p: float) -> float:
	return atan2(clampf(up, 0.0, 1.0), _other(up, p))
