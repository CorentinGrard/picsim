extends SceneTree
## Works out the skyline of Pic Saint-Loup and Hortus, as seen from the east, from the relief of the game. See pictures.py.

## Latitude, longitude and height of the eye, the middle of the view and how wide it is, degrees.
const EYE := [43.787, 3.915, 380.0]
const TOWARDS := 270.5
const WIDE := 36.0
const POINTS := 1281
## Each of these distances, metres, gives one line: the highest angle above the level of the eye, degrees.
const BANDS := [[3000.0, 5000.0], [5000.0, 9500.0], [9500.0, 16000.0], [16000.0, 30000.0], [30000.0, 60000.0]]
const EARTH := 6371000.0


func _initialize() -> void:
	var folder := ProjectSettings.globalize_path("res://").path_join("../data/terrain/lfnl").simplify_path()
	var about: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(folder.path_join("tileset.json")))
	var flight := GliderFlight.new()
	flight.open_ground(folder, about.get("runways", []))
	var lines := []
	for band: Array in BANDS:
		var line := []
		for i in POINTS:
			var azimuth := deg_to_rad(TOWARDS + (i / (POINTS - 1.0) - 0.5) * WIDE)
			var best := -90.0
			var far: float = band[0]
			while far < band[1]:
				var north := rad_to_deg(cos(azimuth) * far / EARTH)
				var east := rad_to_deg(sin(azimuth) * far / EARTH / cos(deg_to_rad(EYE[0])))
				# Farther ground sinks behind the curve of the earth, a little less because the air bends light.
				var up: float = flight.ground_height(EYE[0] + north, EYE[1] + east) - EYE[2] - far * far / 2.0 / (EARTH * 1.16)
				best = maxf(best, rad_to_deg(atan2(up, far)))
				far *= 1.006
			line.append(snappedf(best, 0.01))
		lines.append(line)
	FileAccess.open(OS.get_cmdline_user_args()[0], FileAccess.WRITE).store_string(JSON.stringify({wide = WIDE, lines = lines}) + "\n")
	quit()
