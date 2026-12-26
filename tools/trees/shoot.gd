extends Node
## Takes the pictures of one file of scanned trees, for trees.py, which gives it:
##   -- <folder of the file> <folder for the pictures> <pixels a side> <turns> <climbs, degrees> <trees> <slices>
## with commas in the last three.
## For each tree and climb, it writes all the turns one after the other, as raw RGBA: colours as `<tree>_<climb>.colour`,
## and as `<tree>_<climb>.shape` where each point faces, to the right and up, then how near it is. Then the same for
## slices of the tree, as `<tree>_slices`: so many seen from the south, then from the east, then from above, each time
## starting with the one furthest from the camera.

## Part of the height of a tree that is left out at its foot.
const SOIL := 0.03
const LOOK := """
shader_type spatial;
render_mode unshaded, cull_disabled;
uniform sampler2D colour : source_color, filter_linear_mipmap_anisotropic;
uniform sampler2D opacity : filter_linear_mipmap_anisotropic;
uniform bool shape;
uniform vec2 tiling = vec2(1.0);
uniform vec2 shift;
uniform float deep;
uniform float ground;
varying vec3 seen;
varying float height;
void vertex() {
	height = VERTEX.y;
	seen = (MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).xyz;
}
// The picture is written as if for a screen, and what isn't a colour must come back unchanged.
vec3 plain(vec3 v) {
	return mix(pow((v + 0.055) / 1.055, vec3(2.4)), v / 12.92, lessThan(v, vec3(0.04045)));
}
void fragment() {
	vec2 at = UV * tiling + shift;
	if (height < ground || texture(opacity, at).r < 0.4) {
		discard;
	}
	vec3 facing = normalize(FRONT_FACING ? NORMAL : -NORMAL);
	ALBEDO = shape ? plain(vec3(facing.xy * 0.5 + 0.5, clamp(1.0 + seen.z / deep, 0.0, 1.0))) : texture(colour, at).rgb;
}
"""


func _ready() -> void:
	var given := OS.get_cmdline_user_args()
	var folder := given[0]
	var out := given[1]
	var side := int(given[2])
	var turns := int(given[3])
	var climbs := given[4].split(",")
	var file: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(folder.path_join(folder.get_file() + ".gltf")))
	var bytes := FileAccess.get_file_as_bytes(folder.path_join(folder.get_file() + ".bin"))

	var view := SubViewport.new()
	view.size = Vector2i(side, side)
	view.own_world_3d = true
	view.transparent_bg = true
	view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	add_child(view)
	var camera := Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.keep_aspect = Camera3D.KEEP_HEIGHT
	view.add_child(camera)

	var looks: Array[ShaderMaterial] = []
	for material: Dictionary in file.materials:
		looks.append(_look(folder, file, material))

	var sizes := {}
	for node: Dictionary in file.nodes:
		if not node.name in given[5].split(","):
			continue
		var mesh := ArrayMesh.new()
		for part: Dictionary in file.meshes[node.mesh].primitives:
			var arrays := []
			arrays.resize(Mesh.ARRAY_MAX)
			arrays[Mesh.ARRAY_VERTEX] = _read(file, bytes, part.attributes.POSITION).to_vector3_array()
			arrays[Mesh.ARRAY_NORMAL] = _read(file, bytes, part.attributes.NORMAL).to_vector3_array()
			if part.attributes.has("TEXCOORD_0"):
				arrays[Mesh.ARRAY_TEX_UV] = _read(file, bytes, part.attributes.TEXCOORD_0).to_vector2_array()
			var indices := _read(file, bytes, part.indices)
			if int(file.accessors[part.indices].componentType) == 5123:
				var wide := PackedInt32Array()
				wide.resize(indices.size() / 2)
				for i in wide.size():
					wide[i] = indices.decode_u16(i * 2)
				arrays[Mesh.ARRAY_INDEX] = wide
			else:
				arrays[Mesh.ARRAY_INDEX] = indices.to_int32_array()
			mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
			mesh.surface_set_material(mesh.get_surface_count() - 1, looks[part.material])
		# It stands on the ground, in the middle of its crown. Each picture just holds it.
		var box := mesh.get_aabb()
		# Some were scanned with the soil around their foot.
		var soil := box.size.y * SOIL
		box = AABB(box.position + Vector3.UP * soil, box.size - Vector3.UP * soil)
		var middle := box.get_center()
		var wide := 0.0
		for surface in mesh.get_surface_count():
			for p: Vector3 in mesh.surface_get_arrays(surface)[Mesh.ARRAY_VERTEX]:
				wide = maxf(wide, Vector2(p.x - middle.x, p.z - middle.z).length_squared())
		wide = sqrt(wide)
		var high := box.size.y
		sizes[node.name] = [wide, high]
		var tree := MeshInstance3D.new()
		tree.mesh = mesh
		view.add_child(tree)
		var far := wide + high
		camera.near = 0.01
		camera.far = far * 2.0
		for look in looks:
			look.set_shader_parameter("deep", far * 2.0)
			look.set_shader_parameter("ground", box.position.y)
		for written_climb: String in climbs:
			var climb := deg_to_rad(float(written_climb))
			var up := high / 2.0 * cos(climb) + wide * sin(climb)
			var shots := [PackedByteArray(), PackedByteArray()]
			for turn in turns:
				var aim := Basis(Vector3.UP, TAU * turn / turns) * Basis(Vector3.RIGHT, -climb)
				await _shoot(view, camera, tree, looks, [aim, middle, far, wide, up], shots)
			_write(out.path_join("%s_%s" % [node.name, written_climb]), shots)
		var slices := [PackedByteArray(), PackedByteArray()]
		var ways := [Basis.IDENTITY, Basis(Vector3.UP, PI / 2.0), Basis(Vector3.RIGHT, -PI / 2.0)]
		var counts := given[6].split(",")
		for i in 3:
			var deep := high / 2.0 if i == 2 else wide
			var count := int(counts[i])
			for slice in count:
				camera.near = far + deep * (1.0 - 2.0 * (slice + 1) / count)
				camera.far = far + deep * (1.0 - 2.0 * slice / count)
				await _shoot(view, camera, tree, looks, [ways[i], middle, far, wide, wide if i == 2 else high / 2.0], slices)
		_write(out.path_join("%s_slices" % node.name), slices)
		tree.free()
	FileAccess.open(out.path_join("sizes.json"), FileAccess.WRITE).store_string(JSON.stringify(sizes))
	get_tree().quit()


## Adds two pictures to `shots`, colours and shape, seen from `aim`, `far` away. They hold the tree just as wide and high.
func _shoot(view: SubViewport, camera: Camera3D, tree: Node3D, looks: Array[ShaderMaterial], given: Array, shots: Array) -> void:
	var aim: Basis = given[0]
	var wide: float = given[3]
	var high: float = given[4]
	camera.size = high * 2.0
	camera.transform = Transform3D(aim, aim.z * given[2])
	# As wide as high for the camera. The tree is squeezed across the view instead, as the camera cannot do it.
	var squeeze := aim * Basis.from_scale(Vector3(high / wide, 1.0, 1.0)) * aim.transposed()
	tree.transform = Transform3D(squeeze, squeeze * -given[1])
	for shape in 2:
		for look in looks:
			look.set_shader_parameter("shape", shape == 1)
		view.render_target_update_mode = SubViewport.UPDATE_ONCE
		await RenderingServer.frame_post_draw
		var image := view.get_texture().get_image()
		image.convert(Image.FORMAT_RGBA8)
		shots[shape].append_array(image.get_data())


func _write(path: String, shots: Array) -> void:
	for shape in 2:
		FileAccess.open(path + [".colour", ".shape"][shape], FileAccess.WRITE).store_buffer(shots[shape])


func _read(file: Dictionary, bytes: PackedByteArray, accessor: int) -> PackedByteArray:
	var view: Dictionary = file.bufferViews[file.accessors[accessor].bufferView]
	return bytes.slice(int(view.byteOffset), int(view.byteOffset) + int(view.byteLength))


func _look(folder: String, file: Dictionary, material: Dictionary) -> ShaderMaterial:
	var look := ShaderMaterial.new()
	look.shader = Shader.new()
	look.shader.code = LOOK
	var base: Dictionary = material.pbrMetallicRoughness.get("baseColorTexture", {})
	if base.is_empty():
		push_error("%s has no picture" % material.name)
		return look
	var moved: Dictionary = base.get("extensions", {}).get("KHR_texture_transform", {})
	if moved.has("scale"):
		look.set_shader_parameter("tiling", Vector2(moved.scale[0], moved.scale[1]))
	if moved.has("offset"):
		look.set_shader_parameter("shift", Vector2(moved.offset[0], moved.offset[1]))
	# textures/<file>_<what>_1k.jpg, or for some only textures/<file>_diff_1k.jpg
	var uri: String = file.images[file.textures[base.index].source].uri
	var what := uri.get_file().trim_prefix(folder.get_file() + "_").get_slice("_1k", 0)
	var colour := _picture(folder, [what, "Diffuse" if what == "diff" else what])
	look.set_shader_parameter("colour", colour)
	var names := [what.replace("diff", "alpha")] + (["Alpha"] if what == "diff" else [])
	var see_through := String(material.get("alphaMode", "OPAQUE")) != "OPAQUE"
	look.set_shader_parameter("opacity", _picture(folder, names) if see_through else null)
	return look


func _picture(folder: String, names: Array) -> ImageTexture:
	for name: String in names:
		var path := folder.path_join(name + ".jpg")
		if FileAccess.file_exists(path):
			var image := Image.new()
			# Some are PNG, whatever their name says.
			var bytes := FileAccess.get_file_as_bytes(path)
			if bytes[0] == 0x89:
				image.load_png_from_buffer(bytes)
			else:
				image.load_jpg_from_buffer(bytes)
			image.generate_mipmaps()
			return ImageTexture.create_from_image(image)
	push_error("no picture among %s" % [names])
	return null
