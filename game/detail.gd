class_name Detail
## Detailed models of gliders, made by tools/models. A glider without one is drawn from its outlines alone.
##
## Such a model has a hull and what is inside it. Wings and tail are drawn like those of any other glider, since they bend and turn.

## Colour, how dull it is, how much like metal, then which tiny bumps it has, how wide they are and how deep.
const LOOKS := {
	lining = [Color(0.27, 0.273, 0.28), 0.92, 0.0, "cloth", 0.030, 0.30],
	gelcoat = [Color(0.70, 0.70, 0.68), 0.36, 0.0],
	cowl = [Color(0.125, 0.125, 0.13), 0.66, 0.0, "leather", 0.050, 0.32],
	panel = [Color(0.29, 0.295, 0.305), 0.55, 0.0, "leather", 0.018, 0.16],
	fabric = [Color(0.56, 0.17, 0.09), 0.95, 0.0, "cloth", 0.020, 0.45],
	leather = [Color(0.17, 0.165, 0.16), 0.62, 0.0, "leather", 0.045, 0.45],
	rubber = [Color(0.10, 0.10, 0.103), 0.72, 0.0, "leather", 0.020, 0.18],
	metal = [Color(0.72, 0.73, 0.74), 0.32, 0.9],
	white = [Color(0.86, 0.86, 0.84), 0.40, 0.0],
	black = [Color(0.12, 0.12, 0.125), 0.48, 0.0],
	blue = [Color(0.05, 0.24, 0.66), 0.42, 0.0],
	green = [Color(0.05, 0.45, 0.17), 0.42, 0.0],
	yellow = [Color(0.92, 0.70, 0.05), 0.42, 0.0],
	red = [Color(0.70, 0.05, 0.04), 0.42, 0.0],
	webbing = [Color(0.13, 0.17, 0.30), 0.90, 0.0, "cloth", 0.012, 0.50],
	jeans = [Color(0.13, 0.17, 0.27), 0.95, 0.0, "cloth", 0.016, 0.50],
	shirt = [Color(0.50, 0.54, 0.58), 0.95, 0.0, "cloth", 0.014, 0.35],
	shoe = [Color(0.20, 0.15, 0.12), 0.70, 0.0, "leather", 0.040, 0.40],
	skin = [Color(0.62, 0.42, 0.32), 0.60, 0.0, "leather", 0.030, 0.14],
	hat = [Color(0.85, 0.84, 0.78), 0.95, 0.0, "cloth", 0.014, 0.35],
}
const FOLDER := "res://models/"


static func exists(id: String) -> bool:
	return ResourceLoader.exists(FOLDER + id + ".glb")


## The model with its materials. `looks` gives those of the paint, of its trim and of the glass.
static func open(id: String, looks: Dictionary) -> Node3D:
	var model: Node3D = (load(FOLDER + id + ".glb") as PackedScene).instantiate()
	var light: Texture2D = load(FOLDER + id + "_light.png")
	for node: MeshInstance3D in model.find_children("*", "MeshInstance3D", true, false):
		for i in node.mesh.get_surface_count():
			var called := node.mesh.surface_get_material(i).resource_name
			if not looks.has(called):
				looks[called] = _material(LOOKS[called], light)
			node.set_surface_override_material(i, looks[called])
	return model


static func _material(look: Array, light: Texture2D) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = preload("res://cockpit.gdshader")
	for given: Array in [["colour", look[0]], ["rough", look[1]], ["metal", look[2]], ["light", light]]:
		material.set_shader_parameter(given[0], given[1])
	if look.size() > 3:
		material.set_shader_parameter("grain", load(FOLDER + look[3] + ".png"))
		material.set_shader_parameter("grain_wide", look[4])
		material.set_shader_parameter("grain_deep", look[5])
	return material
