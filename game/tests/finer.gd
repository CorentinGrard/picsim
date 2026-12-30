extends SceneTree
## Gets finer images from a map service on this same computer that has some of them, breaks off, sends nonsense or has had
## enough. Where squares are prepared, it also flies low over them and sees the ground get finer. Needs no display and no
## internet:
##
##   godot --headless --path game -s tests/finer.gd

const Downloads := preload("res://tests/downloads.gd")
const SQUARE := "9-261-186"
## Far from the airfield, where the images on the disk have 1.7 m for each pixel.
const VILLAGE := [43.7905, 3.7318]

## Answers questions for images over connections that stay open.
class Service:
	extends RefCounted

	## What it does with the next questions, the first one first, and with all others: "image", "none", "last" (all but the
	## last of the four quarters), "error", "enough", "cut", "page", "close" (after each answer) or "slow".
	var next: Array[String] = []
	var always := "image"
	var image := PackedByteArray()
	## What was asked for, as [zoom, column, row].
	var asked: Array[Array] = []
	var connections := 0
	var port := 0
	var _listens := TCPServer.new()
	var _open: Array[StreamPeerTCP] = []
	var _heard := {}
	var _thread := Thread.new()
	var _ends := false

	func _init() -> void:
		var picture := Image.create_empty(256, 256, false, Image.FORMAT_RGB8)
		picture.fill(Color(0.8, 0.3, 0.2))
		image = picture.save_jpg_to_buffer(0.8)
		for tried in range(18700, 18800):
			if _listens.listen(tried, "127.0.0.1") == OK:
				port = tried
				break
		_thread.start(_serve)

	func address() -> String:
		return "http://127.0.0.1:%d/tiles/{z}/{x}/{y}.jpeg?layer=ortho&style=" % port

	func stop() -> void:
		_ends = true
		_thread.wait_to_finish()
		_listens.stop()

	func _serve() -> void:
		while not _ends:
			OS.delay_msec(1)
			if _listens.is_connection_available():
				_open.append(_listens.take_connection())
				connections += 1
			for peer: StreamPeerTCP in _open.duplicate():
				peer.poll()
				if peer.get_status() != StreamPeerTCP.STATUS_CONNECTED:
					_open.erase(peer)
				elif peer.get_available_bytes() > 0:
					_heard[peer] = _heard.get(peer, "") + peer.get_utf8_string(peer.get_available_bytes())
					if _heard[peer].ends_with("\r\n\r\n"):
						_answer(peer, _heard[peer].get_slice(" ", 1))
						_heard[peer] = ""

	func _answer(peer: StreamPeerTCP, path: String) -> void:
		var parts := path.get_slice("?", 0).split("/")
		var place := [parts[2].to_int(), parts[3].to_int(), parts[4].to_int()]
		asked.append(place)
		var how: String = next.pop_front() if not next.is_empty() else always
		var is_last: bool = place[1] % 2 == 1 and place[2] % 2 == 1
		if how == "none" or how == "last" and is_last:
			_say(peer, "404 Not Found", PackedByteArray())
		elif how == "error":
			_say(peer, "500 Internal Server Error", PackedByteArray())
		elif how == "enough":
			_say(peer, "429 Too Many Requests", PackedByteArray())
		elif how == "page":
			_say(peer, "200 OK", ("<html>%s</html>" % [place]).to_utf8_buffer())
		elif how == "cut":
			_say(peer, "200 OK", image, image.size() / 2)
			_close(peer)
		elif how == "slow":
			# It begins, and never ends.
			_say(peer, "200 OK", image, 10)
		else:
			# Four times the same would mean that there is no image.
			_say(peer, "200 OK", image + PackedByteArray([place[1] % 2, place[2] % 2]))
			if how == "close":
				_close(peer)

	func _say(peer: StreamPeerTCP, code: String, body: PackedByteArray, most := 1 << 30) -> void:
		peer.put_data(("HTTP/1.1 %s\r\nContent-Type: image/jpeg\r\nContent-Length: %d\r\n\r\n" % [code, body.size()]).to_utf8_buffer())
		peer.put_data(body.slice(0, most))

	func _close(peer: StreamPeerTCP) -> void:
		peer.disconnect_from_host()
		_open.erase(peer)


var failures := 0
var folder := OS.get_temp_dir().path_join("picsim-finer-%d" % OS.get_process_id())
var service: Service
var settings: Settings
var shelf: Shelf
var terrain: Terrain
var finer: FinerImages
## Tiles that somebody would like to see.
var wanted: Array[Vector3i] = []
## Which tile `_with` asked for last.
var _turn := 0


func _initialize() -> void:
	run()


func check(right: bool, what: String) -> void:
	if not right:
		failures += 1
		printerr("FAILED: ", what)


func run() -> void:
	service = Service.new()
	for sub: String in ["land", "other"]:
		DirAccess.make_dir_recursive_absolute(folder.path_join(sub))
	settings = Settings.new(folder.path_join("settings.cfg"))
	settings.store("finer_room", 1.0)
	_odd_services()
	shelf = Shelf.new([] as Array[String], [folder.path_join("land")] as Array[String])
	shelf.whole = {SQUARE: null}
	terrain = Terrain.new()
	root.add_child(terrain)
	finer = _images(terrain)
	finer.use(shelf, _catalogue(service.address()))
	check(finer.folder == folder.path_join("land/finer") and finer.trouble() == "" and finer.services() == ["Somebody (127.0.0.1)"] and finer.credits() == ["Nobody"], "nothing is known of the service")
	check(finer.serves(SQUARE) and not finer.serves("9-0-0"), "it does not know which squares are served")
	await _asks_nobody_before_it_may()
	await _all_goes_well()
	for how: Array in [["last", 4, 1, ""], ["none", 4, 1, ""], ["close", 4, 1, ""], ["page", 4, 1, ""], ["cut", 0, 0, Fetcher.UNREACHABLE], ["error", 0, 0, Fetcher.UNREACHABLE]]:
		await _with(how)
	await _comes_back()
	await _enough()
	await _another_game()
	await _another_folder()
	await _ends_at_once()
	await _over_real_land()
	service.stop()
	terrain.queue_free()
	await process_frame
	Downloads._delete(folder)
	print("finer: %s" % ("ok" if failures == 0 else "%d FAILED" % failures))
	quit(mini(failures, 1))


func _images(ground: Terrain) -> FinerImages:
	var made := FinerImages.new(ground, settings)
	made.rests = [0.3, 0.3, 0.3] as Array[float]
	made.wishes = func(most: int) -> Array[Vector3i]: return wanted.slice(0, most)
	root.add_child(made)
	return made


func _catalogue(address: String, squares := [SQUARE]) -> Catalogue:
	var known := {}
	for square: String in squares:
		known[square] = {whole = {"about.json": [1, "0".repeat(64)]}}
	return Catalogue.read(JSON.stringify({form = 1, made = "2026-12-30", newer = "", countries = [
		{name = "France", from = "", squares = known, finer = {by = "Somebody", address = address, to = 19, credit = "Nobody"}}]}), "")


## A tile of zoom 17 in the square, so many to the east and to the south.
static func tile(east: int, south := 0) -> Vector3i:
	assert(east < 200 and south < 200)
	return Vector3i((261 << 8) + 40 + east, (186 << 8) + 40 + south, 17)


## Waits until something is right, at most so many seconds.
func until(right: Callable, seconds := 5.0) -> bool:
	var ends := Time.get_ticks_msec() + int(seconds * 1000.0)
	while not right.call() and Time.get_ticks_msec() < ends:
		await create_timer(0.02).timeout
	return right.call()


func wait(seconds: float) -> void:
	await create_timer(seconds).timeout


func _odd_services() -> void:
	for address: Variant in ["http://example.org/{z}/{x}/{y}", "https://example.org/{z}/{x}", "https://example.org/{z}/{x}/{y}/{y}", "", 7, null, {}]:
		var said := JSON.stringify({form = 1, made = "x", countries = [{name = "France", squares = {}, finer = {by = "x", address = address, to = 19, credit = "x"}}]})
		check(Catalogue.read(said, "").countries[0].finer.is_empty(), "a service at '%s' is trusted" % [address])
	var right := {by = "x", address = "https://example.org/{z}/{x}/{y}", to = 40, credit = "x"}
	for lacks: String in ["by", "address", "to", "credit"]:
		var part := right.duplicate()
		part.erase(lacks)
		check(Catalogue._service(part).is_empty(), "a service without its %s is trusted" % lacks)
	check(Catalogue._service(right).to == Catalogue.FINEST, "a service may go as deep as it likes")


func _asks_nobody_before_it_may() -> void:
	wanted = [tile(0)]
	await wait(1.0)
	check(service.asked.is_empty() and finer._threads.is_empty(), "%d images are asked for although nobody allowed it" % service.asked.size())
	settings.store("finer", true)
	finer.follow()
	# What only flits past is not worth a question.
	for i in 12:
		wanted = [tile(100 + i)]
		await wait(0.1)
	wanted = []
	await wait(0.6)
	check(service.asked.is_empty(), "%d images are asked for that nobody could have seen" % service.asked.size())


func _all_goes_well() -> void:
	wanted = [tile(0), tile(1), tile(0, 1)]
	check(await until(func() -> bool: return finer.came == 3), "only %d of 3 images come" % finer.came)
	check(await until(func() -> bool: return finer.bytes() > 3 * 4 * service.image.size()), "the images are not kept: %d bytes" % finer.bytes())
	await wait(0.6)
	check(service.asked.size() == 12, "%d questions for 12 images" % service.asked.size())
	var first := tile(0)
	for place: Array in [[18, first.x * 2, first.y * 2], [18, first.x * 2 + 1, first.y * 2 + 1]]:
		check(place in service.asked, "%s was not asked for" % [place])
	check(service.connections <= FinerImages.WORKERS, "%d connections for 12 questions" % service.connections)
	check(finer.trouble() == "", "all went well, but: %s" % finer.trouble())
	wanted = []
	await wait(0.3)


## `how` the service behaves with one tile, how many questions that takes at least, whether it counts as answered, and
## what the player reads.
func _with(how: Array) -> void:
	service.asked.clear()
	service.always = how[0]
	var before := finer.came
	_turn += 1
	wanted = [tile(50, _turn)]
	await wait(1.0)
	check(service.asked.size() >= maxi(how[1], 1) and (how[1] == 0 or service.asked.size() == how[1]), "with '%s', %d questions" % [how[0], service.asked.size()])
	check(finer.came - before == how[2], "with '%s', %d images come" % [how[0], finer.came - before])
	check(finer.trouble() == how[3], "with '%s', the player reads '%s'" % [how[0], finer.trouble()])
	wanted = []
	service.always = "image"
	await wait(0.4)


func _comes_back() -> void:
	var before := finer.came
	service.next.assign(["error", "cut", "image", "error"])
	wanted = [tile(60)]
	check(await until(func() -> bool: return finer.came == before + 1, 8.0), "one bad answer is enough to give up")
	check(await until(func() -> bool: return finer.trouble() == ""), "all is well again, but: %s" % finer.trouble())
	wanted = []
	await wait(0.4)


func _enough() -> void:
	service.asked.clear()
	service.next.assign(["enough"])
	wanted = [tile(80), tile(81)]
	await wait(1.5)
	# All four may have been asking.
	check(service.asked.size() <= 2 * FinerImages.WORKERS, "the service has had enough, and hears %d more questions" % service.asked.size())
	check(finer.trouble() != "", "the player is not told that nothing comes")
	settings.store("finer", false)
	finer.follow()
	check(finer._threads.is_empty() and finer.trouble() == "", "it goes on although it was turned off")
	service.asked.clear()
	finer._next_question = 0
	await wait(0.6)
	check(service.asked.is_empty(), "it still asks although it was turned off")
	settings.store("finer", true)
	finer.follow()
	wanted = []


func _another_game() -> void:
	var ground := Terrain.new()
	root.add_child(ground)
	var other := _images(ground)
	other.use(shelf, _catalogue(service.address()))
	check(other.trouble() == FinerImages.IN_USE and other.bytes() == 0, "two games write into the same files")
	wanted = [tile(90)]
	await wait(1.0)
	check(other.came == 0, "a game asks for images that it cannot keep")
	wanted = []
	other.queue_free()
	ground.queue_free()
	await process_frame


func _another_folder() -> void:
	var before := finer.folder
	check(finer.bytes() > 0, "nothing was kept")
	shelf.use([folder.path_join("other")] as Array[String])
	shelf.whole = {SQUARE: null}
	check(not finer.is_in(shelf), "another folder makes no difference")
	finer.use(shelf, _catalogue(service.address()))
	check(finer.is_in(shelf) and finer.bytes() == 0 and finer.trouble() == "", "the new folder is not used")
	check(await until(func() -> bool: return Array(DirAccess.get_files_at(before)).all(func(file: String) -> bool: return not file.ends_with(".images"))), "images stay in a folder where nobody finds them again")
	wanted = [tile(0)]
	check(await until(func() -> bool: return finer.bytes() > 0), "nothing is kept in the new folder")
	finer.clear()
	check(await until(func() -> bool: return finer.bytes() == 0), "the images cannot be deleted")
	wanted = []
	await wait(0.4)


func _ends_at_once() -> void:
	service.always = "slow"
	service.asked.clear()
	wanted = [tile(100), tile(101), tile(102), tile(103)]
	await until(func() -> bool: return service.asked.size() >= FinerImages.WORKERS)
	var began := Time.get_ticks_msec()
	finer._end()
	check(Time.get_ticks_msec() - began < 500, "leaving takes %d ms while answers are on their way" % (Time.get_ticks_msec() - began))
	service.always = "image"
	wanted = []


## The ground in the real squares, if they are on this computer: it gets finer and stays whole.
func _over_real_land() -> void:
	var real := Shelf.new(Shelf.usual(), [folder.path_join("other")] as Array[String])
	var land := real.at(VILLAGE)
	if land.is_empty() or not real.whole.has(SQUARE):
		print("finer: no squares, so nothing seen from low down")
		return
	finer.queue_free()
	await process_frame
	service.asked.clear()
	finer = _images(terrain)
	finer.wishes = terrain.finer_wishes
	finer.use(real, _catalogue(service.address(), real.whole.keys()))
	check(finer.trouble() == "", "a folder that was used before: %s" % finer.trouble())
	check(terrain.open(land.paths, VILLAGE[0], VILLAGE[1], land.runways), "the land does not open")
	var eye := Transform3D(Basis.from_euler(Vector3(-0.6, 0.0, 0.0)), Vector3.ZERO)
	var look := func() -> Dictionary:
		var height := terrain.ground_height(eye.origin)
		eye.origin = terrain.position_at(VILLAGE[0], VILLAGE[1], (height if is_finite(height) else 200.0) + 80.0)
		eye = terrain.update_view(eye, Vector2(1.0, 0.6), 900.0) * eye
		return terrain.stats()
	var began := Time.get_ticks_msec()
	settings.store("finer", false)
	finer.follow()
	var quiet := 0
	while quiet < 30 and Time.get_ticks_msec() - began < 20000:
		quiet = quiet + 1 if look.call().missing == 0 else 0
		await process_frame
	var before: Dictionary = look.call()
	check(before.missing == 0 and before.finest <= 16 and service.asked.is_empty(), "before, the ground is %s" % before)
	settings.store("finer", true)
	finer.follow()
	began = Time.get_ticks_msec()
	quiet = 0
	while quiet < 60 and Time.get_ticks_msec() - began < 60000:
		quiet = quiet + 1 if look.call().missing == 0 and terrain.finer_stats().wished == 0 and finer._settling.is_empty() else 0
		await process_frame
	var after: Dictionary = look.call()
	check(after.finest == 18 and after.missing == 0 and after.failed == 0, "afterwards, the ground is %s, with %s" % [after, terrain.finer_stats()])
	var deepest := 0
	var once := {}
	for place in service.asked:
		deepest = maxi(deepest, place[0])
		once[place] = true
	check(deepest == 19 and once.size() == service.asked.size(), "%d questions for %d images down to zoom %d" % [service.asked.size(), once.size(), deepest])
	print("finer: %d images for a look from 80 m, %.1f s" % [finer.came, (Time.get_ticks_msec() - began) / 1000.0])
