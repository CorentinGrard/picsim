class_name Launcher
## Puts the game among the applications of a Linux desktop, with its icon, and takes it away again. Such a launcher is a
## small text file: https://specifications.freedesktop.org/desktop-entry-spec/latest

const ABOUT := "Fly gliders over real landscapes, in simulated air"
const KIND := "Glider simulator"
const SOUGHT := "glider;sailplane;soaring;flight;"
## The game, or its project when Godot runs it: once that is gone, the launcher leads nowhere.
const PLACE := "X-PicSim-Place="

## Tests put them elsewhere.
static var file := OS.get_data_dir().path_join("applications/PicSim.desktop")
static var icon := ProjectSettings.globalize_path("user://icon.png")


static func is_possible() -> bool:
	return OS.has_feature("linux")


static func is_there() -> bool:
	return FileAccess.file_exists(file)


## Returns whether it worked.
static func add() -> bool:
	DirAccess.make_dir_recursive_absolute(file.get_base_dir())
	if (load("res://icon.png") as Texture2D).get_image().save_png(icon) != OK:
		return false
	var program := OS.get_executable_path()
	# Without a game of its own, the program is Godot, which has to be told what to run.
	var project := "" if OS.has_feature("template") else ProjectSettings.globalize_path("res://").trim_suffix("/")
	var written := FileAccess.open(file, FileAccess.WRITE)
	return written != null and written.store_string(text(program, project))


static func remove() -> bool:
	DirAccess.remove_absolute(icon)
	return DirAccess.remove_absolute(file) == OK


## The folder of the game may have moved since: then the launcher follows. Another copy of the game that is still there
## keeps it.
static func follow() -> void:
	if not is_possible() or not is_there():
		return
	for line in FileAccess.get_file_as_string(file).split("\n"):
		if line.begins_with(PLACE):
			var place := line.trim_prefix(PLACE).c_unescape()
			if not FileAccess.file_exists(place) and not DirAccess.dir_exists_absolute(place):
				add()


## What the file says. `project` is empty if the program needs none.
static func text(program: String, project: String) -> String:
	var starts := _quoted(program) + ("" if project == "" else " --path " + _quoted(project))
	if "%" in program:
		# GNOME looks for a first word as it is written, with its percent signs still twice.
		starts = "env " + starts
	var lines: Array[String] = ["[Desktop Entry]", "Type=Application", "Name=PicSim"]
	lines.append_array(_in_all_languages("GenericName", KIND))
	lines.append_array(_in_all_languages("Comment", ABOUT))
	lines.append_array(_in_all_languages("Keywords", SOUGHT))
	# With `TryExec`, a desktop hides it once the program is gone. `StartupWMClass` is how it knows the window.
	lines.append_array(["Exec=" + starts, "TryExec=" + _escaped(program), "Icon=" + _escaped(icon), "Terminal=false",
		"Categories=Game;Simulation;", "StartupWMClass=PicSim", PLACE + _escaped(program if project == "" else project)])
	return "\n".join(lines) + "\n"


static func _in_all_languages(key: String, words: String) -> Array[String]:
	var lines: Array[String] = ["%s=%s" % [key, words]]
	for language in TranslationServer.get_loaded_locales():
		var said: String = TranslationServer.get_translation_object(language).get_message(words)
		if said != "":
			lines.append("%s[%s]=%s" % [key, language, said])
	return lines


## A part of a command: in quotes, where some signs need a backslash, and with every percent sign twice.
static func _quoted(part: String) -> String:
	for sign: String in ["\\", "\"", "`", "$"]:
		part = part.replace(sign, "\\" + sign)
	return _escaped("\"%s\"" % part.replace("%", "%%"))


static func _escaped(value: String) -> String:
	return value.replace("\\", "\\\\")
