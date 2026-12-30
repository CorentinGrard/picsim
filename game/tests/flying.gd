extends SceneTree
## Plays: flies in several kinds of weather, from each kind of start, changes views, pauses, watches a flight again and
## flies on from the middle of it, starts in still air, and begins every lesson. Needs about eight minutes, and no display. Without the real
## terrain, it makes some up:
##
##   godot --headless --path game -s tests/flying.gd
##   godot --headless --path game -s tests/flying.gd -- --all         in all the ready-made days, which takes longer
##   godot --headless --path game -s tests/flying.gd -- --made-up     over made-up terrain in any case
##   godot --headless --path game -s tests/flying.gd -- --patience=4  waits four times as long for everything, on a slow computer
##   godot --headless --path game -s tests/flying.gd -- --part=1/3    only the first third: the others can run at the same time

const MadeUpLand := preload("res://tests/made_up_land.gd")
## Wide cells, so that the air is soon ready.
const DETAIL := 100.0
## Time passes so many times faster, where nobody looks closely.
const FAST := 5.0
## Between them, they have all kinds of cloud, waves, storms, fog and the rain of a front.
const DAYS: Array[String] = ["Cumulus", "Storms", "Wave and rotor", "Fog in the valleys", "Grey sky", "A front comes near"]

## Counts what goes wrong in any script, which Godot only writes to its log.
class Faults extends Logger:
	var count := 0

	func _log_error(_function: String, _file: String, _line: int, _code: String, _why: String, _editor: bool, type: int, traces: Array[ScriptBacktrace]) -> void:
		if type != ERROR_TYPE_WARNING:
			count += 1
			# Which script was running, for faults that the engine itself reports.
			print("after %.1f s in thread %d:" % [Time.get_ticks_msec() / 1000.0, OS.get_thread_caller_id()])
			for trace in traces:
				if not trace.is_empty():
					print(trace.format(2))


var faults := Faults.new()
var main: Node3D
var flight: GliderFlight
var failures := 0
var patience := 1.0
## Which part of all there is to try, from 0 on, and how many parts there are.
var part := 0
var parts := 1
var _faults_before := 0
var _done_at := 0


func _initialize() -> void:
	if main_options().is_empty():
		_start_apart()
	else:
		run()


## What the game was asked to use instead of the player's own settings, air and flights.
static func main_options() -> Array:
	return Array(OS.get_cmdline_user_args()).filter(func(a: String) -> bool: return a.begins_with("--settings="))


## Runs this again as another program that keeps everything in a folder of its own.
func _start_apart() -> void:
	var folder := OS.get_temp_dir().path_join("picsim-flying-%d" % OS.get_process_id())
	DirAccess.make_dir_recursive_absolute(folder)
	var arguments := ["--headless", "--path", ProjectSettings.globalize_path("res://"), "-s", "tests/flying.gd", "--", "--fly", "--day=" + DAYS[0], "--detail=%d" % DETAIL]
	for what: String in ["settings", "air", "flights", "weather"]:
		arguments.append("--%s=%s" % [what, folder.path_join(what)])
	arguments.append_array(OS.get_cmdline_user_args())
	if "--made-up" in OS.get_cmdline_user_args() or Shelf.new(Shelf.usual()).at(null).is_empty():
		var began := Time.get_ticks_msec()
		MadeUpLand.write(folder.path_join("terrain"))
		print("made terrain up in %.1f s" % ((Time.get_ticks_msec() - began) / 1000.0))
		arguments.append("--terrain=" + folder.path_join("terrain"))
	var said := []
	var code := OS.execute(OS.get_executable_path(), arguments, said, true)
	print(said[0])
	_delete(folder)
	quit(code)


static func _delete(folder: String) -> void:
	for inside in DirAccess.get_directories_at(folder):
		_delete(folder.path_join(inside))
	for file in DirAccess.get_files_at(folder):
		DirAccess.remove_absolute(folder.path_join(file))
	DirAccess.remove_absolute(folder)


func check(right: bool, what: String) -> void:
	if not right:
		failures += 1
		printerr("FAILED: ", what)


## Waits until something is true. Returns whether it became so in time, seconds.
func until(what: Callable, most: float) -> bool:
	var end := Time.get_ticks_msec() + 1000.0 * most * patience
	while not what.call():
		if Time.get_ticks_msec() > end:
			return false
		await process_frame
	return true


## Lets the flight go on for so many of its seconds.
func fly(seconds: float) -> void:
	var from: float = flight.readings().time
	check(await until(func() -> bool: return flight.readings().time > from + seconds, 20.0 + seconds), "%.0f s of flight took too long" % seconds)


func press(key: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = key
		event.keycode = key
		event.pressed = down
		Input.parse_input_event(event)
	await process_frame
	await process_frame


## Waits for the air. If it was `kept` from an earlier flight, that must be quick.
func ready(what: String, kept := false) -> bool:
	var most := 30.0 if kept else 600.0
	var all_right: bool = await until(func() -> bool: return main.flying and not main.waiting, most)
	check(all_right, "%s: the air is not ready after %.0f s" % [what, most * patience])
	return all_right or kept and await ready(what)


## Says what has been tried, for how long, and whether scripts complained meanwhile.
func done(what: String) -> void:
	check(faults.count == _faults_before, "%s: %d errors in scripts, see above" % [what, faults.count - _faults_before])
	_faults_before = faults.count
	var now := Time.get_ticks_msec()
	print("tried: %s, %.0f s" % [what, (now - _done_at) / 1000.0])
	_done_at = now


func run() -> void:
	OS.add_logger(faults)
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with("--patience="):
			patience = argument.trim_prefix("--patience=").to_float()
		elif argument.begins_with("--part="):
			var numbers := argument.trim_prefix("--part=").split_floats("/")
			if numbers.size() != 2 or numbers[0] < 1.0 or numbers[0] > numbers[1]:
				printerr("FAILED: %s is not a part, such as --part=1/3" % argument)
				quit(1)
				return
			part = int(numbers[0]) - 1
			parts = int(numbers[1])
	# Lessons take the cells of the weather page: the widest ones.
	Settings.new(main_options()[0].trim_prefix("--settings=")).store("detail", 60.0)
	main = load("res://main.tscn").instantiate()
	root.add_child(main)
	flight = main.flight
	await process_frame
	if main.start == null or main.start.is_empty():
		print("flying: no terrain, nothing tried")
		quit(0)
		return
	if await ready(DAYS[0]):
		done("air for " + DAYS[0])
		var all: Array[Callable] = [_flight, _beginnings, _lessons, _still_air, _in_the_sky]
		var days: Array = Weather.DAYS.keys() if "--all" in OS.get_cmdline_user_args() else DAYS.slice(1)
		for day: String in days:
			all.append(_day.bind(day))
		for i in range(part, all.size(), parts):
			await all[i].call()
	OS.remove_logger(faults)
	print("flying: %s" % ("ok" if failures == 0 else "%d FAILED" % failures))
	quit(mini(failures, 1))


func _flight() -> void:
	await _views()
	await _again()


func _views() -> void:
	var first := flight.readings()
	check(absf(first.clearance - 900.0) < 300.0, "the flight begins %.0f m above the ground" % first.clearance)
	check(first.droplets == 0.0, "the flight begins in a cloud")
	await fly(20.0)
	var later := flight.readings()
	check(later.airspeed > 60.0 and later.airspeed < 180.0, "without a hand on the stick, it flies at %.0f km/h" % later.airspeed)
	for key: Key in [KEY_C, KEY_F, KEY_F, KEY_C]:
		var before: int = main.view
		await press(key)
		check(main.view != before, "%s does not change the view" % OS.get_keycode_string(key))
		await create_timer(0.5).timeout
	for key: Key in [KEY_V, KEY_M, KEY_P]:
		var named: String = {KEY_V: "wind", KEY_M: "vario_sound", KEY_P: "automatic_pedals"}[key]
		var before: Variant = main.settings.value(named)
		await press(key)
		check(main.settings.value(named) != before, "%s changes nothing" % OS.get_keycode_string(key))
		await press(key)
		check(main.settings.value(named) == before, "%s twice is not as before" % OS.get_keycode_string(key))
	await press(KEY_H)
	check(main.messages.shows_all(), "H does not show all keys")
	await press(KEY_ESCAPE)
	check(not main.messages.shows_all() and not main.menu.is_open(), "Escape does not only hide the keys")
	await press(KEY_SPACE)
	var still: float = flight.readings().time
	await create_timer(0.5).timeout
	check(flight.readings().time == still, "time goes on during a pause")
	await press(KEY_SPACE)
	await _look_around()
	await press(KEY_ESCAPE)
	check(main.menu.is_open() and main.paused, "Escape does not open the menu")
	await press(KEY_ESCAPE)
	check(not main.menu.is_open() and not main.paused, "Escape does not close the menu")
	await fly(1.0)
	done("views and keys")


## With the free camera, time stands still, however far and fast it goes, and the glider flies on at once afterwards.
func _look_around() -> void:
	await press(KEY_F)
	var before := flight.readings()
	for i in 40:
		main.camera.global_position += Vector3(700, 0, 300)
		await create_timer(0.05).timeout
	var after := flight.readings()
	check(after.hour == before.hour and after.time == before.time, "with the free camera, %.1f s pass" % ((after.hour - before.hour) * 3600.0))
	await press(KEY_F)
	await process_frame
	check(not flight.waits_for_air(), "the glider waits for the air after a look around")
	await fly(1.0)
	var now := flight.readings()
	check(now.hour - before.hour < 5.0 / 3600.0, "after a look around, it is %.1f s later" % ((now.hour - before.hour) * 3600.0))


func _again() -> void:
	var at: float = flight.readings().time
	await press(KEY_ESCAPE)
	check(main.menu.can_watch, "a flight of %.0f s cannot be watched" % at)
	main.menu.watched.emit()
	if not await ready("the flight again", true):
		return
	check(flight.is_replay(), "it is not the kept flight that shows")
	await create_timer(2.0).timeout
	main.replay.go_to(at / 2.0)
	await create_timer(1.0).timeout
	var shown := flight.readings()
	check(absf(shown.time - at / 2.0) < 10.0, "the middle of the flight, %.0f s, shows %.0f s" % [at / 2.0, shown.time])
	main.replay.taken_over.emit()
	check(not flight.is_replay(), "the player cannot fly on")
	await fly(5.0)
	var now := flight.readings()
	check(absf(now.height - shown.height) < 60.0, "flying on, the height went from %.0f to %.0f m" % [shown.height, now.height])
	var before := [main.weather, main.detail]
	main.menu.left.emit()
	await process_frame
	check(main.menu.page() == "home" and not main.flying, "the first page does not open")
	check(main.work.progress() < 1.0, "the air of the last flight is not prepared behind the first page")
	check(not main.logbook.flights(flight).is_empty(), "no flight was kept")
	main.menu.close()
	# The next ones fly in the air that was there before.
	main.weather = before[0]
	main.detail = before[1]
	done("a flight again, and on from the middle of it")


func _begin(from: String) -> bool:
	main.begin = from
	main._same_again()
	return await ready(from, true)


func _beginnings() -> void:
	for from: String in StartPage.BEGINNINGS:
		if not await _begin(from):
			continue
		var start: float = flight.readings().height
		Engine.time_scale = FAST
		if StartPage.BEGINNINGS[from].has("by"):
			check(flight.launch().get("phase") == "stands", "%s: the glider is not ready for a launch" % from)
			await press(KEY_L)
			await fly(25.0)
			check(flight.readings().ground_speed > 10.0, "%s: the launch does not begin" % from)
			await press(KEY_L)
			await fly(5.0)
			check(flight.launch().get("phase") != "stands", "%s: the cable holds on" % from)
		elif from == "final":
			# With nobody at the stick, it comes down somewhere, well or not.
			check(await until(func() -> bool: return flight.readings().wheels > 0.0 or flight.readings().ground_speed < 1.0, 90.0), "it does not reach the ground")
			check(await until(func() -> bool: return main.menu.page() == "landed", 60.0), "the page of the landing does not open")
		else:
			await fly(20.0)
			check(absf(flight.readings().height - start) < 400.0, "%s: from %.0f to %.0f m" % [from, start, flight.readings().height])
		Engine.time_scale = 1.0
		done("start: " + from)


## Starts over a place without an airfield, chosen on the map: as high as asked, over a summit and below one.
func _in_the_sky() -> void:
	var menu: Menu = main.menu
	var before: Plan = menu.plan.copy()
	var home: Array = menu.plan.home()
	var top := menu.land.summit(home, 8000.0)
	# Low beside the summit, it stands in the way of whoever flies on without looking.
	for start: Array in [[top.slice(0, 2), 3000.0], [Land.moved(top, Vector2(-900, 900)), 200.0]]:
		main._open_menu("home")
		menu.go("flight")
		menu.go("start")
		var page := menu.starts
		page._map.chosen.emit(start[0], {})
		page._above.value = start[1]
		check(not page._go.disabled and not page._ways.winch.visible, "one can start on the ground without an airfield")
		page._go.pressed.emit()
		check(menu.page() == "flight" and menu.plan.spot == start[0] and menu.plan.begin == "high", "the start is not taken over: %s, %s" % [menu.page(), menu.plan.spot])
		menu.fly_plan()
		check(await until(func() -> bool: return main.flying or menu.page() == "waiting", 30.0), "nothing says that the air is being prepared")
		if not main.flying:
			main._fly_in_still_air()
		check(await until(func() -> bool: return flight.readings().time > 0.5, 20.0), "time stands still")
		var now := flight.readings()
		check(absf(now.clearance - start[1]) < 40.0, "%.0f m above the ground, the flight begins at %.0f m" % [start[1], now.clearance])
		check(absf(now.height - now.clearance - flight.ground_height(start[0][0], start[0][1])) < 40.0 and main._home() == start[0], "the flight begins elsewhere: %s" % [main._home()])
		Engine.time_scale = FAST
		await fly(25.0)
		Engine.time_scale = 1.0
		check(flight.landing().is_empty() and flight.readings().clearance > 20.0, "it flies into the hill")
		var again := Plan.new()
		again.is_land = menu.plan.is_land
		again.use(main.settings, flight, menu.plan.service, menu.plan.place, menu.plan.station, main.runways)
		check(Places.metres(again.home(), start[0]).length() < 1.0 and again.above == start[1] and again.title().length() > 5, "the start is forgotten: %s, %s" % [again.home(), again.above])
	# Lessons begin at an airfield all the same.
	check(main.runways.is_empty() or menu.plan.from_airfield().runway.has("ends"), "there is no airfield for a lesson")
	menu.last.take(before)
	menu.last.remember()
	menu.plan.take(before)
	main._take_plan(before)
	done("starts in the sky")


func _day(day: String) -> void:
	main.begin = "high"
	var chosen := Weather.of(day, main.menu.plan.ground(), main.menu.plan.home())
	# What the day would bring after hours is there from the start.
	if chosen.has("later"):
		chosen = chosen.later[0]
	chosen.day = chosen.month * 30.4 - 15.0
	main._prepare_air(chosen, DETAIL)
	if not await ready(day):
		return
	check(flight.readings().droplets == 0.0, "%s: the flight begins in a cloud" % day)
	Engine.time_scale = FAST
	await fly(20.0)
	main._show(main.View.FREE)
	await create_timer(2.0).timeout
	main._show(main.View.COCKPIT)
	Engine.time_scale = 1.0
	done("day: " + day)


## The flight begins before the air is ready. The wind comes later.
## A flight can be watched, and flown on, while its air is still being prepared: that goes on meanwhile.
func _watch_in_still_air() -> void:
	await fly(12.0)
	var before: float = main.work.progress()
	main._open_menu("pause")
	main.menu.watched.emit()
	check(main.work.progress() >= before, "the air is prepared from the beginning again")
	if main.waiting:
		check(await until(func() -> bool: return main.menu.page() == "waiting", 20.0), "nothing says that the air is being prepared")
		main.menu.waiting.hurried.emit()
	check(main.flying and flight.is_replay() and not main.menu.is_open(), "a flight cannot be watched without clouds")
	await create_timer(1.0).timeout
	main.replay.taken_over.emit()
	check(not flight.is_replay() and main.flying, "the player cannot fly on in still air")
	await fly(3.0)


func _still_air() -> void:
	main.begin = "high"
	main._prepare_air(main.menu.plan.bring(Weather.called("Strong wind on the ridges")).for_air(), DETAIL)
	check(await until(func() -> bool: return main.menu.page() == "waiting", 20.0), "nothing says that the air is being prepared")
	main.menu.waiting.hurried.emit()
	check(main.flying and not main.waiting and not main.menu.is_open(), "the flight does not begin in still air")
	await fly(3.0)
	check(flight.readings().wind_speed < 1.0 and main.messages.is_saying(), "still air blows at %.0f km/h" % flight.readings().wind_speed)
	await _watch_in_still_air()
	# Without a pilot, the glider would meet a mountain meanwhile.
	main._open_menu("pause")
	var came := await until(func() -> bool: return not main._still_air, 600.0)
	main._resume()
	if not came:
		check(false, "the air never comes")
		return
	await fly(40.0)
	check(flight.readings().wind_speed > 20.0, "the wind came with only %.0f km/h" % flight.readings().wind_speed)
	done("start in still air")


func _lessons() -> void:
	var known := []
	for lesson: Dictionary in main.menu.lessons.lessons:
		main.menu.taught.emit(lesson)
		if main.menu.is_open():
			# In a narrow valley there is no field for it, and the game says so.
			var from: Array = main._home() if main.runway.is_empty() else main.runway.ends[0]
			var no_field: bool = lesson.begin == "fields" and flight.open_country(from[0], from[1], 0.0).is_empty()
			check(no_field and main.menu._question != null, "%s: the lesson does not begin" % lesson.title)
			main.menu.close()
			continue
		var air := [lesson.calm, main._home()]
		if not await ready(lesson.title, air in known):
			continue
		known.append(air)
		await fly(3.0)
		check(flight.lesson().get("state") == "flying", "%s: it is over before it begins" % lesson.title)
		check(main.messages.is_saying(), "%s: the instructor says nothing" % lesson.title)
		done("lesson: " + lesson.title)
