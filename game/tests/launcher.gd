extends SceneTree
## Puts the game among the applications, in a folder of its own, and takes it away again.
##
##   godot --headless --path game -s tests/launcher.gd

var failures := 0


func check(right: bool, what: String) -> void:
	if not right:
		failures += 1
		printerr("FAILED: ", what)


func _initialize() -> void:
	var folder := OS.get_cache_dir().path_join("picsim-launcher-%d" % OS.get_process_id())
	Launcher.file = folder.path_join("applications/PicSim.desktop")
	Launcher.icon = folder.path_join("icon.png")
	DirAccess.make_dir_recursive_absolute(folder)
	check(not Launcher.is_there(), "there is one before it is made")
	check(Launcher.add() and Launcher.is_there(), "it cannot be made")
	var kept := FileAccess.get_file_as_string(Launcher.file)
	check(Image.load_from_file(Launcher.icon).get_width() >= 256, "its icon is too small")
	check("Icon=%s\n" % Launcher.icon in kept, "it has another icon")
	check("--path" in kept and "GenericName[fr]=" in kept, "it lacks something:\n" + kept)
	_check_desktop()

	# A folder may have any name.
	for name: String in ["/games/Pic Sim/picsim", "/it's 100% \"mine\"/$HOME/`x`/back\\slash/picsim"]:
		var said := Launcher.text(name, "")
		var starts := ["env", name] if "%" in name else [name]
		check(_read_command(said) == starts, "%s became %s" % [name, _read_command(said)])
		check(_read_command(Launcher.text(name, "/a b")) == starts + ["--path", "/a b"], "the project of %s is wrong" % name)

	# It follows a game that has moved, but not another that is still there.
	_say(Launcher.text(Launcher.icon, ""))
	Launcher.follow()
	check(FileAccess.get_file_as_string(Launcher.file) != kept, "it left a game that is still there")
	_say(Launcher.text("/gone/picsim", ""))
	Launcher.follow()
	check(FileAccess.get_file_as_string(Launcher.file) == kept, "it does not follow a game that has moved")

	check(Launcher.remove() and not Launcher.is_there() and not FileAccess.file_exists(Launcher.icon), "it cannot be taken away")
	Launcher.follow()
	check(not Launcher.is_there(), "it came back by itself")
	DirAccess.remove_absolute(folder.path_join("applications"))
	DirAccess.remove_absolute(folder)
	print("launcher: %s" % ("ok" if failures == 0 else "%d FAILED" % failures))
	quit(mini(failures, 1))


func _say(text: String) -> void:
	FileAccess.open(Launcher.file, FileAccess.WRITE).store_string(text)


## What a desktop would run: first the backslashes of the file, then quotes and what they hold, then percent signs.
func _read_command(text: String) -> Array:
	var command := ""
	for line in text.split("\n"):
		if line.begins_with("Exec="):
			command = line.trim_prefix("Exec=").replace("\\\\", "\\")
	var parts := [""]
	var inside := false
	var i := 0
	while i < command.length():
		if inside and command[i] == "\\":
			i += 1
			parts[-1] += command[i]
		elif command[i] == "\"":
			inside = not inside
		elif command[i] == " " and not inside:
			parts.append("")
		else:
			parts[-1] += command[i]
		i += 1
	return parts.map(func(part: String) -> String: return part.replace("%%", "%"))


## The desktops have their own test, if it is installed.
func _check_desktop() -> void:
	var said := []
	if OS.execute("which", ["desktop-file-validate"]) == 0:
		check(OS.execute("desktop-file-validate", [Launcher.file], said, true) == 0, "desktops do not take it: %s" % "".join(said))
