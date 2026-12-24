extends Node3D
## Terrain prototype: opens the tiles around LFNL and lets the camera fly over them.
##
## Options go after "--":
##   --terrain=<folder>  use other tiles
##   --benchmark         fly a fixed path, print measurements and quit (see benchmark.gd)

const START_ABOVE_GROUND := 300.0
const START_HEADING := 135.0  # towards Pic Saint-Loup

@onready var terrain: Terrain = $Terrain
@onready var camera: Camera3D = $Camera

var start: Dictionary
## Vertical resolution used to choose tiles; the benchmark replaces it.
var pixels_per_radian := 0.0
var placed := false


func _ready() -> void:
	var folder := option("--terrain=", ProjectSettings.globalize_path("res://").path_join("../data/terrain/lfnl"))
	var description := folder.path_join("tileset.json")
	var info = JSON.parse_string(FileAccess.get_file_as_string(description)) if FileAccess.file_exists(description) else null
	if info == null:
		$Info.text = "No terrain in %s\nSee the README to download and build it." % folder
		set_process(false)
		return
	start = info.start
	$Credits.text = info.credits
	if not terrain.open(folder, start.lat, start.lon):
		set_process(false)
		return
	camera.global_position = Vector3(0, 1000, 0)
	camera.rotation_degrees = Vector3(-12, -START_HEADING, 0)
	if "--benchmark" in OS.get_cmdline_user_args():
		var benchmark := preload("res://benchmark.gd").new()
		benchmark.main = self
		add_child(benchmark)


func _process(_delta: float) -> void:
	var scale_now := pixels_per_radian
	if scale_now == 0.0:
		scale_now = get_viewport().size.y / (2.0 * tan(deg_to_rad(camera.fov) / 2.0))
	camera.global_transform = terrain.update_view(camera.global_position, scale_now) * camera.global_transform

	var ground := terrain.ground_height(camera.global_position)
	if is_nan(ground):
		return
	var place := terrain.to_geographic(camera.global_position)
	if not placed:
		placed = true
		camera.global_position = terrain.position_at(place[0], place[1], ground + START_ABOVE_GROUND)
	elif place[2] < ground + 1.5:
		camera.global_position = terrain.position_at(place[0], place[1], ground + 1.5)

	var stats := terrain.stats()
	$Info.text = "%d fps\n%.5f, %.5f\nAltitude %d m, %d m above ground\nSpeed %d km/h (mouse wheel)\nTiles: %d shown, %d loaded, %d to load" % [
		Engine.get_frames_per_second(), place[0], place[1], place[2], place[2] - ground,
		camera.speed * 3.6, stats.shown, stats.loaded, stats.missing]


static func option(prefix: String, fallback: String) -> String:
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with(prefix):
			return argument.trim_prefix(prefix)
	return fallback
