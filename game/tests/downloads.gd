extends SceneTree
## Downloads small made-up squares from a server on this same computer that breaks off, sends wrong bytes or too many, sends
## visitors elsewhere, or has nothing. Also reads catalogues that make no sense, and finds land around places. Needs no
## display and no internet:
##
##   godot --headless --path game -s tests/downloads.gd

## What the server may do with a file, by the beginning of its name. Each is done so many times, and then all is well.
class Server:
	extends RefCounted

	## Bytes by the name of a file.
	var files := {}
	## By the name of a file: "cut", "wrong", "more", "gone", "whole" (it knows nothing of parts) or "elsewhere", and how often.
	var tricks := {}
	## What was asked for: names, each with the byte where it should begin.
	var asked: Array[String] = []
	## Bytes sent at once, and the milliseconds between them.
	var piece := 1 << 16
	var rest := 0
	var port := 0
	var _listens := TCPServer.new()
	var _thread := Thread.new()
	var _lock := Mutex.new()
	var _ends := false

	func _init() -> void:
		for tried in range(18600, 18700):
			if _listens.listen(tried, "127.0.0.1") == OK:
				port = tried
				break
		_thread.start(_serve)

	func stop() -> void:
		_ends = true
		_thread.wait_to_finish()
		_listens.stop()

	func times(name_of_it: String) -> int:
		return asked.filter(func(one: String) -> bool: return one.begins_with(name_of_it + " ")).size()

	func _serve() -> void:
		while not _ends:
			if _listens.is_connection_available():
				_answer(_listens.take_connection())
			else:
				OS.delay_msec(2)

	func _answer(peer: StreamPeerTCP) -> void:
		var heard := ""
		var until := Time.get_ticks_msec() + 3000
		while not heard.ends_with("\r\n\r\n") and Time.get_ticks_msec() < until:
			peer.poll()
			if peer.get_available_bytes() > 0:
				heard += peer.get_utf8_string(peer.get_available_bytes())
			else:
				OS.delay_msec(1)
		var name_of_it := heard.get_slice(" ", 1).get_slice("?", 0).get_file()
		var from := 0
		for line in heard.split("\r\n"):
			if line.to_lower().begins_with("range: bytes="):
				from = line.get_slice("=", 1).to_int()
		asked.append("%s %d" % [name_of_it, from])
		var trick := ""
		if tricks.has(name_of_it) and tricks[name_of_it][1] > 0:
			trick = tricks[name_of_it][0]
			tricks[name_of_it][1] -= 1
		if trick == "gone" or not files.has(name_of_it):
			_send(peer, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_utf8_buffer())
			return
		if trick == "elsewhere":
			_send(peer, ("HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:%d/other/%s?key=1\r\nContent-Length: 0\r\n\r\n" % [port, name_of_it]).to_utf8_buffer())
			return
		var bytes: PackedByteArray = files[name_of_it].duplicate()
		if trick == "whole":
			from = 0
		if trick == "wrong":
			bytes[bytes.size() / 2] ^= 1
		if trick == "more":
			bytes.append_array(PackedByteArray([1, 2, 3]))
		var sent := bytes.slice(from)
		var head := "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes %d-%d/%d\r\n" % [from, bytes.size() - 1, bytes.size()] if from > 0 else "HTTP/1.1 200 OK\r\n"
		_send(peer, (head + "Content-Length: %d\r\n\r\n" % sent.size()).to_utf8_buffer())
		_send(peer, sent.slice(0, sent.size() / 2) if trick == "cut" else sent)
		peer.disconnect_from_host()

	func _send(peer: StreamPeerTCP, bytes: PackedByteArray) -> void:
		for at in range(0, bytes.size(), piece):
			if _ends or peer.put_data(bytes.slice(at, at + piece)) != OK:
				return
			if rest > 0:
				OS.delay_msec(rest)


const HOME := [43.80, 3.78]

var failures := 0
var folder := OS.get_temp_dir().path_join("picsim-downloads-%d" % OS.get_process_id())
var server: Server
var said := {}


func _initialize() -> void:
	run()


func check(right: bool, what: String) -> void:
	if not right:
		failures += 1
		printerr("FAILED: ", what)


func run() -> void:
	server = Server.new()
	_places()
	_make_up()
	_odd_catalogues()
	_distances()
	await _all_goes_well()
	for trick: Array in [["cut", 1, Fetcher.State.IDLE, ""], ["cut", 3, Fetcher.State.IDLE, ""], ["wrong", 1, Fetcher.State.IDLE, ""], ["more", 1, Fetcher.State.IDLE, ""], ["whole", 2, Fetcher.State.IDLE, ""],
			["elsewhere", 1, Fetcher.State.IDLE, ""], ["gone", 1, Fetcher.State.FAILED, Fetcher.MISSING], ["wrong", 9, Fetcher.State.FAILED, Fetcher.DAMAGED], ["more", 9, Fetcher.State.FAILED, Fetcher.DAMAGED],
			["elsewhere", 99, Fetcher.State.FAILED, Fetcher.UNREACHABLE], ["cut", 99, Fetcher.State.FAILED, Fetcher.UNREACHABLE]]:
		await _with(trick)
	await _stopped_and_continued()
	await _full_disk()
	await _no_server()
	_kept_and_deleted()
	server.stop()
	_delete(folder)
	print("downloads: %s" % ("ok" if failures == 0 else "%d FAILED" % failures))
	quit(mini(failures, 1))


static func _delete(there: String) -> void:
	for inside in DirAccess.get_directories_at(there):
		_delete(there.path_join(inside))
	for file in DirAccess.get_files_at(there):
		DirAccess.remove_absolute(there.path_join(file))
	DirAccess.remove_absolute(there)


# --- Made-up land -----------------------------------------------------------------------------------------------------

## The square of the home and the one east of it in full detail, and those around them as they are seen from afar.
func _make_up() -> void:
	var home := Shelf.name_at(HOME)
	var beside := Shelf.name_of(Shelf.at_of(home) + Vector2i.RIGHT)
	var squares := {}
	for name_of_it in Shelf.around_square(home, 3):
		var forms := {}
		for form: String in ["whole", "far"]:
			if form == "whole" and not name_of_it in [home, beside]:
				continue
			forms[form] = _write_square(name_of_it, form == "far")
		squares[name_of_it] = forms
	said = {form = 1, made = "2026-01-02", newer = "", countries = [{name = "France", from = "http://127.0.0.1:%d/files" % server.port, squares = squares}]}


func _write_square(name_of_it: String, far: bool) -> Dictionary:
	var files := {}
	var stem := name_of_it + (Shelf.FAR if far else "")
	for end: String in ["images.pmtiles", "relief.pmtiles"] if far else ["images.pmtiles", "relief.pmtiles", "landmarks.csv"]:
		var bytes := PackedByteArray()
		bytes.resize(300_000 if end == "images.pmtiles" and not far else 2000 + 7 * end.length())
		for i in range(0, bytes.size(), 5):
			bytes[i] = hash([stem, end, i]) & 255
		server.files["%s.%s" % [stem, end]] = bytes
		files[end] = [bytes.size(), _sum(bytes)]
	var about := {credits = ["Somebody"], files = files}
	if not far:
		about.airfields = [{title = "LFXX Test", start = {lat = HOME[0], lon = HOME[1]}, runways = []}]
	var text := JSON.stringify(about).to_utf8_buffer()
	server.files[stem + "." + Shelf.ABOUT] = text
	return files.merged({Shelf.ABOUT: [text.size(), _sum(text)]})


static func _sum(bytes: PackedByteArray) -> String:
	var sum := HashingContext.new()
	sum.start(HashingContext.HASH_SHA256)
	sum.update(bytes)
	return sum.finish().hex_encode()


func _catalogue(change := {}) -> Catalogue:
	return Catalogue.read(JSON.stringify(said.merged(change, true)), "# names\nLFXX Test,43.80,3.78,500\nBad,abc,3,1\nToo far north,89.9,3.0,100\n")


func _new_shelf(name_of_it: String) -> Shelf:
	return Shelf.new([] as Array[String], [folder.path_join(name_of_it)] as Array[String])


func _new_fetcher(shelf: Shelf) -> Fetcher:
	var fetcher := Fetcher.new(shelf)
	fetcher.waits = [0.02, 0.02, 0.02] as Array[float]
	root.add_child(fetcher)
	return fetcher


## Waits until it has ended in some way.
func _wait_for(fetcher: Fetcher, seconds := 20.0) -> void:
	var until := Time.get_ticks_msec() + int(1000.0 * seconds)
	while fetcher.state == Fetcher.State.WORKING and Time.get_ticks_msec() < until:
		await process_frame
	check(fetcher.state != Fetcher.State.WORKING, "a download does not end")


# --- What is tried ----------------------------------------------------------------------------------------------------

func _places() -> void:
	check(Shelf.name_at(HOME) == "9-261-186", "the square of the home is %s" % Shelf.name_at(HOME))
	for name_of_it: String in ["9-0-0", "9-511-511", "9-261-186"]:
		check(Shelf.is_name(name_of_it) and Shelf.name_at(Shelf.middle_of(name_of_it)) == name_of_it, "%s is not where its middle is" % name_of_it)
	for odd: String in ["", "9-261", "9-512-1", "9--1-3", "8-1-1", "9-01-3", "9-1-1/..", "../9-1-1", "9-1-1.far", "9-a-1"]:
		check(not Shelf.is_name(odd), "'%s' is taken for the name of a square" % odd)
	check(Shelf.around_square("9-0-200", 1).has("9-511-200"), "the earth ends at the longitude 180")
	check(Shelf.around_square("9-5-0", 1).size() == 6, "there are squares north of the map")


func _odd_catalogues() -> void:
	var good := _catalogue()
	check(good != null and good.countries.size() == 1 and good.countries[0].squares.size() == 49, "a good catalogue is not read")
	check(good.airfields.size() == 1 and good.airfields[0].square == "9-261-186", "%d airfields instead of 1" % good.airfields.size())
	for text: String in ["", "[]", "{", "null", "{\"form\": 2, \"made\": \"\", \"countries\": []}", "{\"form\": 1, \"made\": 3, \"countries\": []}", "{\"form\": 1, \"made\": \"\", \"countries\": {}}"]:
		check(Catalogue.read(text, "") == null, "'%s' is taken for a catalogue" % text)
	var home := "9-261-186"
	# Each of these leaves out the square, or only what is wrong.
	for change: Array in [["../x.pmtiles", [5, "0".repeat(64)]], ["images.pmtiles", [-5, "0".repeat(64)]], ["images.pmtiles", [5e12, "0".repeat(64)]], ["images.pmtiles", [5, "zz"]], ["images.pmtiles", "x"], ["images.pmtiles", [5]],
			["run.exe", [5, "0".repeat(64)]]]:
		var other: Dictionary = said.duplicate(true)
		other.countries[0].squares[home].whole[change[0]] = change[1]
		var read := Catalogue.read(JSON.stringify(other), "")
		check(read != null and not read.offers(home), "a square with %s %s is offered" % change)
	for address: Variant in ["ftp://example.org", "http://example.org", "file:///etc", "https:/x", 5, null, "http://127.0.0.1.example.org/"]:
		var other: Dictionary = said.duplicate(true)
		other.countries[0].from = address
		var read := Catalogue.read(JSON.stringify(other), "")
		check(read.missing([home], _new_shelf("none")).is_empty(), "something would be fetched from %s" % address)
	check(Catalogue.host_of("https://example.org:80/a/b") == "example.org", "the host is said to be %s" % Catalogue.host_of("https://example.org:80/a/b"))


func _distances() -> void:
	var catalogue := _catalogue()
	check(catalogue.around(HOME, 0.0) == ["9-261-186"], "more than one square is 0 m away")
	check(catalogue.around(HOME, 50000.0).size() == 2, "not both squares are within 50 km")
	var shelf := _new_shelf("none")
	var jobs := catalogue.missing(["9-261-186"], shelf)
	check(jobs.size() == 25 and not jobs[0].far and jobs[1].far, "%d squares to fetch instead of 1 and the 24 around" % jobs.size())
	check(catalogue.missing(["9-261-186", "9-262-186"], shelf).size() == 30, "not 2 squares and the 28 around both")
	check(catalogue.wanted(["9-261-186", "9-261-185.far", "../x", 5, "9-1-1"], shelf).size() == 2, "names that make no sense are fetched")


func _all_goes_well() -> void:
	var shelf := _new_shelf("well")
	var catalogue := _catalogue()
	var fetcher := _new_fetcher(shelf)
	var came: Array[String] = []
	fetcher.arrived.connect(func(name_of_it: String) -> void: came.append(name_of_it))
	var jobs := catalogue.missing(["9-261-186"], shelf)
	fetcher.fetch(jobs)
	check(fetcher.total == Catalogue.bytes_of(jobs) and fetcher.is_wanted("9-261-186", false), "it does not know what it fetches")
	await _wait_for(fetcher)
	check(fetcher.state == Fetcher.State.IDLE and came.size() == 25 and came[0] == "9-261-186", "%d squares came, and it ends with '%s'" % [came.size(), fetcher.why])
	check(shelf.whole.size() == 1 and shelf.coarse.size() == 24, "%d and %d squares are there" % [shelf.whole.size(), shelf.coarse.size()])
	check(catalogue.missing(["9-261-186"], shelf).is_empty(), "something is still missing")
	var land := shelf.at(HOME)
	check(land.paths.size() == 25 and land.paths[0].ends_with("9-261-186") and land.credits == ["Somebody"], "the land around the home is %s" % land.get("paths", []))
	check(shelf.at([0.0, 0.0]).get("paths", []) == shelf.at(HOME).paths, "without land there, the game opens none at all")
	check(not Array(DirAccess.get_files_at(shelf.own)).any(func(file: String) -> bool: return file.ends_with(Fetcher.PART) or file.ends_with(Shelf.NEW)), "parts are left over")
	# A newer catalogue: only the file that is new is fetched again.
	var name_of_it := "9-261-186.landmarks.csv"
	var newer: Dictionary = said.duplicate(true)
	var changed: PackedByteArray = "something else".to_utf8_buffer()
	var before: PackedByteArray = server.files[name_of_it]
	server.files[name_of_it] = changed
	var files: Dictionary = newer.countries[0].squares["9-261-186"].whole
	files["landmarks.csv"] = [changed.size(), _sum(changed)]
	var about: Dictionary = JSON.parse_string(server.files["9-261-186.about.json"].get_string_from_utf8())
	about.files["landmarks.csv"] = files["landmarks.csv"]
	var text := JSON.stringify(about).to_utf8_buffer()
	var about_before: PackedByteArray = server.files["9-261-186.about.json"]
	server.files["9-261-186.about.json"] = text
	files[Shelf.ABOUT] = [text.size(), _sum(text)]
	var next := Catalogue.read(JSON.stringify(newer), "").missing(["9-261-186"], shelf)
	check(next.size() == 1 and next[0].files.size() == 2, "a newer square is not fetched in part")
	fetcher.fetch(next)
	await _wait_for(fetcher)
	check(FileAccess.get_file_as_string(shelf.own.path_join(name_of_it)) == "something else" and shelf.whole.size() == 1, "a newer square does not take the place of the old one")
	server.files[name_of_it] = before
	server.files["9-261-186.about.json"] = about_before
	fetcher.free()


func _with(trick: Array) -> void:
	var shelf := _new_shelf("%s-%d" % [trick[0], trick[1]])
	var fetcher := _new_fetcher(shelf)
	var file := "9-261-186.images.pmtiles"
	server.tricks = {file: [trick[0], trick[1]]}
	fetcher.fetch(_catalogue().wanted(["9-261-186"], shelf))
	await _wait_for(fetcher)
	var what := "a server that does '%s' %d times" % [trick[0], trick[1]]
	check(fetcher.state == trick[2] and fetcher.why == trick[3], "%s: it ends in state %d, '%s'" % [what, fetcher.state, fetcher.why])
	check(shelf.whole.size() == int(trick[2] == Fetcher.State.IDLE), "%s: %d squares are there" % [what, shelf.whole.size()])
	check(fetcher.done <= fetcher.total and fetcher.done >= 0, "%s: %d of %d bytes" % [what, fetcher.done, fetcher.total])
	if trick[0] == "cut" and trick[1] == 1:
		check(server.asked.has(file + " 150000"), "it begins anew instead of going on")
	if fetcher.state == Fetcher.State.FAILED:
		check(fetcher.left() == 1, "%s: it forgets what is missing" % what)
		# Later, all is well again.
		server.tricks = {}
		fetcher.go_on()
		await _wait_for(fetcher)
		check(fetcher.state == Fetcher.State.IDLE and shelf.whole.size() == 1, "%s: it does not go on afterwards" % what)
	server.tricks = {}
	fetcher.free()


func _stopped_and_continued() -> void:
	var shelf := _new_shelf("stopped")
	var fetcher := _new_fetcher(shelf)
	var file := "9-261-186.images.pmtiles"
	server.piece = 10_000
	server.rest = 10
	fetcher.fetch(_catalogue().wanted(["9-261-186"], shelf))
	while fetcher.done < 60_000 and fetcher.state == Fetcher.State.WORKING:
		await process_frame
	fetcher.halt()
	var had := fetcher.done
	check(fetcher.state == Fetcher.State.STOPPED and fetcher.left() == 1 and had >= 60_000 and had < 290_000, "stopped at %d bytes, in state %d" % [had, fetcher.state])
	check(shelf.whole.is_empty(), "half a square is taken for a whole one")
	var names := fetcher.names()
	fetcher.free()
	# As if the game had been closed meanwhile.
	server.piece = 1 << 16
	server.rest = 0
	shelf = _new_shelf("stopped")
	fetcher = _new_fetcher(shelf)
	fetcher.keep(_catalogue().wanted(names, shelf))
	check(fetcher.state == Fetcher.State.STOPPED and fetcher.done == had, "%d bytes are left of %d" % [fetcher.done, had])
	server.asked.clear()
	fetcher.go_on()
	await _wait_for(fetcher)
	check(fetcher.state == Fetcher.State.IDLE and shelf.whole.size() == 1, "it does not go on after a new start")
	check(server.times(file) == 1 and not server.asked.has(file + " 0"), "it begins anew after a new start: %s" % [server.asked])
	fetcher.free()
	# Given up: nothing is left.
	shelf = _new_shelf("given up")
	fetcher = _new_fetcher(shelf)
	server.piece = 10_000
	server.rest = 10
	fetcher.fetch(_catalogue().wanted(["9-261-186"], shelf))
	while fetcher.done < 60_000 and fetcher.state == Fetcher.State.WORKING:
		await process_frame
	fetcher.give_up()
	server.piece = 1 << 16
	server.rest = 0
	check(fetcher.state == Fetcher.State.IDLE and fetcher.left() == 0 and DirAccess.get_files_at(shelf.own).is_empty(), "something is left of what was given up: %s" % [DirAccess.get_files_at(shelf.own)])
	fetcher.free()


## A disk without room.
class SmallShelf:
	extends Shelf

	func room() -> int:
		return Fetcher.SPARE + 1000


func _full_disk() -> void:
	var shelf := SmallShelf.new([] as Array[String], [folder.path_join("full")] as Array[String])
	var fetcher := _new_fetcher(shelf)
	server.asked.clear()
	fetcher.fetch(_catalogue().wanted(["9-261-186"], shelf))
	await process_frame
	check(fetcher.state == Fetcher.State.FAILED and fetcher.why == Fetcher.FULL and server.asked.is_empty(), "a full disk does not stop it: %s" % fetcher.why)
	fetcher.free()
	# Without a folder for downloads, nothing can come.
	var none := Shelf.new()
	fetcher = _new_fetcher(none)
	check(none.room() == 0 and none.at(HOME).is_empty(), "there is land without any folder")
	fetcher.fetch(_catalogue().wanted(["9-261-186"], none))
	check(fetcher.state == Fetcher.State.FAILED, "it downloads into no folder")
	fetcher.free()


func _no_server() -> void:
	var shelf := _new_shelf("nobody")
	var fetcher := _new_fetcher(shelf)
	var other: Dictionary = said.duplicate(true)
	other.countries[0].from = "http://127.0.0.1:9/files"
	fetcher.fetch(Catalogue.read(JSON.stringify(other), "").wanted(["9-261-186"], shelf))
	await _wait_for(fetcher)
	check(fetcher.state == Fetcher.State.FAILED and fetcher.why == Fetcher.UNREACHABLE, "without a server: '%s'" % fetcher.why)
	fetcher.free()


## Damaged squares are not taken, those that came while the old ones were in use are put into place at the next start, and
## only what was downloaded is ever deleted.
func _kept_and_deleted() -> void:
	var there := folder.path_join("well")
	var with_game: Array[String] = [there]
	var shelf := Shelf.new(with_game)
	shelf.remove(["9-261-186"])
	check(shelf.whole.size() == 1 and shelf.taken() == 0, "land that came with the game is deleted")
	var about := there.path_join("9-261-186.about.json")
	DirAccess.rename_absolute(about, about + Shelf.NEW)
	shelf = _new_shelf("well")
	check(shelf.whole.size() == 1, "a square that waited for the next start is forgotten")
	check(shelf.taken() > 300_000 and shelf.taken(["9-261-186"]) < shelf.taken(), "%d bytes are taken" % shelf.taken())
	var beside := there.path_join("notes.txt")
	FileAccess.open(beside, FileAccess.WRITE).store_string("mine")
	shelf.remove(["9-261-186"])
	check(shelf.whole.is_empty() and shelf.coarse.is_empty() and Array(DirAccess.get_files_at(there)) == ["notes.txt"], "deleting leaves %s" % [DirAccess.get_files_at(there)])
	# A file that has become shorter.
	there = folder.path_join("cut-1")
	var file := FileAccess.open(there.path_join("9-261-186.relief.pmtiles"), FileAccess.READ_WRITE)
	file.resize(100)
	file.close()
	shelf = _new_shelf("cut-1")
	check(shelf.whole.is_empty(), "a damaged square is taken")
	# One that says that files elsewhere belong to it.
	there = folder.path_join("odd")
	DirAccess.make_dir_recursive_absolute(there)
	FileAccess.open(folder.path_join("other.txt"), FileAccess.WRITE).store_string("12345")
	FileAccess.open(there.path_join("9-261-186.about.json"), FileAccess.WRITE).store_string(JSON.stringify({files = {"/../../other.txt" = [5, "x"], "../other.txt" = [5, "x"]}}))
	shelf = _new_shelf("odd")
	shelf.remove(["9-261-186"])
	check(FileAccess.file_exists(folder.path_join("other.txt")), "a file outside of the folder is deleted")
