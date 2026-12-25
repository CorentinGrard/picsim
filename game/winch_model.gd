class_name WinchModel
extends Node3D
## A winch on a lorry. The cable leaves it at the origin, 1 m above the ground, towards +z.

const ORANGE := Color(0.85, 0.36, 0.05)
const GREY := Color(0.35, 0.36, 0.37)
const GROUND := -1.0


func _ready() -> void:
	var paint := Solids.plain(ORANGE, 0.5)
	var steel := Solids.plain(GREY, 0.5)
	var rubber := Solids.plain(Color(0.04, 0.04, 0.045), 0.95)
	var glass := Solids.plain(Color(0.09, 0.12, 0.14), 0.1)
	# Chassis, engine cover, and the cab of the driver, who looks towards the glider.
	_box(Vector3(2.1, 0.25, 6.4), Vector3(0, -0.15, -3.3), steel)
	_box(Vector3(2.0, 1.1, 2.2), Vector3(0, 0.52, -4.7), paint)
	_box(Vector3(1.0, 1.75, 1.5), Vector3(-0.5, 0.85, -2.5), paint)
	_box(Vector3(0.92, 0.75, 1.52), Vector3(-0.5, 1.25, -2.49), glass)
	_box(Vector3(1.02, 0.65, 1.2), Vector3(-0.5, 1.25, -2.5), glass)
	# Two drums, and the rollers that guide the cable.
	var lying := Basis(Vector3.BACK, PI / 2)
	for x: float in [0.35, 0.85]:
		Solids.add(self, Solids.drum(0.45, 0.36), steel, Transform3D(lying, Vector3(x, 0.45, -1.6)))
		for side: float in [-0.2, 0.2]:
			Solids.add(self, Solids.drum(0.58, 0.03), paint, Transform3D(lying, Vector3(x + side, 0.45, -1.6)))
	for x: float in [-0.12, 0.12]:
		Solids.add(self, Solids.drum(0.05, 0.5), steel, Transform3D(Basis.IDENTITY, Vector3(x, 0, -0.1)))
	_box(Vector3(0.45, 0.1, 0.25), Vector3(0, -0.28, -0.12), paint)
	for z: float in [-1.0, -4.4, -5.6]:
		for x: float in [-0.95, 0.95]:
			Solids.add(self, Solids.drum(0.46, 0.28), rubber, Transform3D(lying, Vector3(x, GROUND + 0.46, z)))
	# A yellow lamp, lit while it works.
	var lamp := Solids.plain(Color(1.0, 0.6, 0.05), 0.4)
	lamp.emission_enabled = true
	lamp.emission = Color(1.0, 0.55, 0.05)
	Solids.add(self, Solids.drum(0.09, 0.16), lamp, Transform3D(Basis.IDENTITY, Vector3(-0.5, 1.82, -2.5)))


func _box(size: Vector3, at: Vector3, material: Material) -> void:
	Solids.add(self, Solids.box(size), material, Transform3D(Basis.IDENTITY, at))
