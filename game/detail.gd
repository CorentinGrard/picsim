class_name Detail
## Detailed models of the outside of gliders, made by tools/models. A glider without one is drawn from its outlines alone.
##
## Such a model has the hull, the frame of the canopy and its glass. Wings and tail are drawn like those of any other glider, since they
## bend and turn, and so is the cockpit: see `Interior`.

const FOLDER := "res://models/"


static func exists(id: String) -> bool:
	return ResourceLoader.exists(FOLDER + id + ".glb")


## The model with its materials. `looks` gives those of the paint, of its trim, of the glass and of rubber.
static func open(id: String, looks: Dictionary) -> Node3D:
	var model: Node3D = (load(FOLDER + id + ".glb") as PackedScene).instantiate()
	for node: MeshInstance3D in model.find_children("*", "MeshInstance3D", true, false):
		for i in node.mesh.get_surface_count():
			var called := node.mesh.surface_get_material(i).resource_name
			node.set_surface_override_material(i, looks[called])
	return model
