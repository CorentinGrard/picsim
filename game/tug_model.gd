class_name TugModel
extends Node3D
## The tow plane that tug.rs flies, a Robin DR 400: low wing with tips bent upwards, fixed wheels in fairings.
##
## Sizes from its flight manual (span 8.72 m, length 6.96 m, wing area 14.2 m²), the rest estimated on photographs.
## Its middle of gravity is at the origin, 1.1 m above the ground, and it looks along -z.

const WHITE := Color(0.90, 0.90, 0.88)
const RED := Color(0.62, 0.07, 0.05)
const DARK := Color(0.05, 0.06, 0.07)
## Where the wing bends upwards, its tip, metres from the middle, and how much it rises there.
const BEND := 2.15
const TIP := 4.36
const RISE := 0.55
const GROUND := -1.1

var _propeller: Node3D


func _ready() -> void:
	_add_hull()
	for hand: float in [-1.0, 1.0]:
		_add_wing(hand)
	_add_tail()
	_add_wheels()
	_add_propeller()


func turn(delta: float) -> void:
	# Too fast to be seen turning: a slower move shows that it does.
	_propeller.rotation.z += 9.0 * delta


func _add_hull() -> void:
	# From the nose: distance ahead of the middle, height of the middle, halves of width and height, squareness.
	var shape: Array[Array] = [
		[2.25, 0.00, 0.16, 0.16, 2.0], [2.15, 0.00, 0.34, 0.30, 2.3], [1.75, 0.00, 0.47, 0.41, 2.8], [1.15, 0.01, 0.53, 0.46, 3.0],
		[0.3, 0.00, 0.56, 0.50, 3.2], [-0.8, 0.00, 0.55, 0.48, 3.2], [-1.7, 0.06, 0.42, 0.40, 3.0], [-3.0, 0.14, 0.24, 0.26, 2.6],
		[-4.3, 0.20, 0.08, 0.14, 2.3], [-4.6, 0.21, 0.03, 0.09, 2.0]]
	var rings: Array[PackedVector3Array] = []
	for s in shape:
		rings.append(Solids.ring(Vector3(0, s[1], -s[0]), s[2], s[3], s[4], 24))
	var paint := func(p: Vector3) -> Color: return RED if p.y < 0.02 + 0.03 * p.z else WHITE
	Solids.add(self, Solids.loft(rings, paint), Solids.paint())
	# The glass above it.
	var glass: Array[PackedVector3Array] = []
	for s: Array in [[1.20, 0.40, 0.44, 0.05], [0.55, 0.46, 0.48, 0.32], [0.0, 0.48, 0.49, 0.42], [-0.7, 0.45, 0.46, 0.36], [-1.75, 0.38, 0.26, 0.06]]:
		glass.append(Solids.ring(Vector3(0, s[1], -s[0]), s[2], s[3], 2.6, 20))
	var clear := Solids.plain(Color(0.10, 0.14, 0.17), 0.08)
	clear.metallic_specular = 0.8
	Solids.add(self, Solids.loft(glass, func(_p: Vector3) -> Color: return DARK), clear)


func _add_wing(hand: float) -> void:
	# Distance out, front ahead of the middle, chord, height.
	var shape: Array[Array] = [[0.0, 0.62, 1.72, -0.36], [BEND, 0.62, 1.72, -0.30], [2.4, 0.61, 1.70, -0.25], [TIP - 0.15, 0.30, 1.00, -0.30 + RISE], [TIP, 0.10, 0.62, -0.28 + RISE]]
	var rings: Array[PackedVector3Array] = []
	for s in shape:
		var ring := Solids.foil(Vector3(hand * s[0], s[3], -s[1]), s[2], 0.13)
		if hand < 0.0:
			ring.reverse()
		rings.append(ring)
	Solids.add(self, Solids.loft(rings, func(p: Vector3) -> Color: return RED if absf(p.x) > 3.7 else WHITE), Solids.paint())


func _add_tail() -> void:
	for hand: float in [-1.0, 1.0]:
		var rings: Array[PackedVector3Array] = []
		for s: Array in [[0.0, 0.85], [1.55, 0.78], [1.62, 0.55]]:
			var ring := Solids.foil(Vector3(hand * s[0], 0.22, 3.72), s[1], 0.09)
			if hand < 0.0:
				ring.reverse()
			rings.append(ring)
		Solids.add(self, Solids.loft(rings, func(_p: Vector3) -> Color: return WHITE), Solids.paint())
	var fin: Array[PackedVector3Array] = []
	# Height, distance behind the middle, chord.
	for s: Array in [[0.18, 3.15, 1.50], [0.45, 3.65, 1.02], [1.12, 4.12, 0.60], [1.18, 4.20, 0.45]]:
		fin.append(Solids.foil(Vector3(0, s[0], s[1]), s[2], 0.10, Vector3.LEFT))
	Solids.add(self, Solids.loft(fin, func(p: Vector3) -> Color: return RED if p.y > 0.75 else WHITE), Solids.paint())


func _add_wheels() -> void:
	var rubber := Solids.plain(DARK, 0.9)
	var level := Basis(Vector3.BACK, PI / 2)
	for at: Vector3 in [Vector3(-1.29, 0, 0.42), Vector3(1.29, 0, 0.42), Vector3(0, 0, -1.28)]:
		var middle := Vector3(at.x, GROUND + 0.19, at.z)
		Solids.add(self, Solids.drum(0.19, 0.13), rubber, Transform3D(level, middle))
		var fairing: Array[PackedVector3Array] = []
		for s: Array in [[-0.42, 0.03, 0.05], [-0.28, 0.09, 0.15], [0.0, 0.11, 0.19], [0.35, 0.08, 0.14], [0.68, 0.02, 0.04]]:
			fairing.append(Solids.ring(middle + Vector3(0, 0.08, s[0]), s[1], s[2], 2.2, 14))
		Solids.add(self, Solids.loft(fairing, func(_p: Vector3) -> Color: return WHITE), Solids.paint())
		var top := -0.36 if at.x != 0.0 else -0.35
		var leg := Solids.drum(0.055, top - middle.y)
		Solids.add(self, leg, Solids.plain(WHITE, 0.4), Transform3D(Basis.IDENTITY, Vector3(at.x, (top + middle.y) / 2.0, at.z)))


func _add_propeller() -> void:
	_propeller = Node3D.new()
	_propeller.position = Vector3(0, 0, -2.36)
	add_child(_propeller)
	var disc := StandardMaterial3D.new()
	disc.albedo_color = Color(0.12, 0.12, 0.13, 0.16)
	disc.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	disc.cull_mode = BaseMaterial3D.CULL_DISABLED
	disc.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	var across := Basis(Vector3.RIGHT, PI / 2)
	Solids.add(_propeller, Solids.drum(0.90, 0.004), disc, Transform3D(across, Vector3.ZERO)).cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var blades := disc.duplicate()
	blades.albedo_color.a = 0.25
	Solids.add(_propeller, Solids.box(Vector3(1.8, 0.13, 0.006)), blades).cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var spinner: Array[PackedVector3Array] = []
	for s: Array in [[-0.22, 0.02], [-0.14, 0.09], [0.0, 0.14], [0.12, 0.15]]:
		spinner.append(Solids.ring(Vector3(0, 0, s[0]), s[1], s[1], 2.0, 16))
	Solids.add(_propeller, Solids.loft(spinner, func(_p: Vector3) -> Color: return RED), Solids.paint())
