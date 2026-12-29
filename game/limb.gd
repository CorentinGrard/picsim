class_name Limb
## An arm or a leg of two pieces that reaches for something that moves, like a hand on the stick or a foot on a pedal.

var _upper: Node3D
var _lower: Node3D
## Where its three ends are when nothing moves.
var _root: Vector3
var _joint: Vector3
var _end: Vector3
var _rest: Array[Basis] = []
## Where the lower piece ends, seen from its own origin.
var _lower_end: Vector3


## The origins of `upper` and `lower` are the shoulder and the elbow, or the hip and the knee. `end` is the wrist or the ankle.
func _init(upper: Node3D, lower: Node3D, end: Vector3) -> void:
	_upper = upper
	_lower = lower
	_root = upper.position
	_joint = lower.position
	_end = end
	_lower_end = end - _joint
	var bend := _bend_way(_end)
	_rest = [_frame(_joint - _root, bend), _frame(_end - _joint, bend)]


## Moves its end there. The joint keeps bending the same way, or more to where `lean` says.
func reach(end: Vector3, lean := Vector3.ZERO) -> void:
	var a := _root.distance_to(_joint)
	var b := _joint.distance_to(_end)
	var way := end - _root
	var far := clampf(way.length(), absf(a - b) + 0.001, a + b - 0.001)
	way = way.normalized()
	var along := (a * a - b * b + far * far) / (2.0 * far)
	var bend := _bend_way(end) + lean
	bend = (bend - way * bend.dot(way)).normalized()
	var joint := _root + way * along + bend * sqrt(maxf(a * a - along * along, 0.0))
	_upper.basis = _frame(joint - _root, bend) * _rest[0].inverse()
	_lower.position = joint
	_lower.basis = _frame(end - joint, bend) * _rest[1].inverse()


## Across the line from the root to `end`, towards the joint.
func _bend_way(end: Vector3) -> Vector3:
	var way := (end - _root).normalized()
	var aside := _joint - _root
	return (aside - way * aside.dot(way)).normalized()


static func _frame(along: Vector3, bend: Vector3) -> Basis:
	var x := along.normalized()
	var z := x.cross(bend).normalized()
	return Basis(x, z.cross(x), z)
