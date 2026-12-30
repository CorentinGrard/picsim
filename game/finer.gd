class_name FinerImages
extends Node
## Gets finer images of the ground close to the camera from the map services of the countries, while the game goes on. They
## are kept on the disk for later flights, but never more than the player allows: see crates/soaring-core/src/finer.rs.
##
## It asks nobody unless the player has turned it on. Without an answer, the ground stays as it is on the disk.

## How many images are asked for at the same time, each over a connection of its own: as many as a browser does.
const WORKERS := 6
## Milliseconds between two questions, all workers together: services are there for everybody. A glider close to the ground
## needs about ten images each second.
const SPACING := 25
## Seconds between two looks at what is wanted, how many tiles are looked at, and how long one that came is not asked for
## again: it is on its way to the disk.
const LOOK := 0.25
const MOST := 48
const SETTLES := 5.0
## Seconds without questions after something went wrong, longer each time, and after the service said that it is too much.
const RESTS: Array[float] = [2.0, 5.0, 15.0, 60.0]
const TOO_MUCH := 120.0
## Seconds without an answer, and bytes that an image may have.
const PATIENCE := 10.0
const LARGEST := 1 << 21
## What services answer where they have no image.
const NOTHING: Array[int] = [204, 400, 404, 410]
## The images of a service are half as wide as those of the game, so that four of them make one.
const FOUR: Array[Vector2i] = [Vector2i(0, 0), Vector2i(1, 0), Vector2i(0, 1), Vector2i(1, 1)]

const TITLE := "Sharper ground while you fly"
const ABOUT := "Close to the ground, finer images come from the internet"
const IN_USE := "Another game that is open uses them."
const UNUSABLE := "This folder cannot be used."

var folder := ""
## Why there are none, in English.
var why := ""
## Tiles that came since the start of the game, and how many bytes they were.
var came := 0
var bytes_came := 0
## Tells which tiles are wanted, at most so many. Tests have wishes of their own, and rest less long.
var wishes: Callable
var rests := RESTS
var _terrain: Terrain
var _settings: Settings
## The address of the images of each square, by its name.
var _services := {}
var _until_look := 0.0
var _until_room := 0.0
var _has_room := true
## Tiles that were wanted at the last look: what only flits past is not worth a question.
var _wanted_before := {}
## Tiles that came, and when, seconds.
var _settling := {}
var _threads: Array[Thread] = []
var _lock := Mutex.new()
## All threads use these, one at a time.
var _stop := false
var _queue: Array[Dictionary] = []
var _busy := {}
var _answers: Array[Dictionary] = []
## Milliseconds when the next question may be asked.
var _next_question := 0
var _failures := 0
var _reason := ""


## Without a terrain, as in tests of pages, it does nothing.
func _init(terrain: Terrain, settings: Settings) -> void:
	_terrain = terrain
	_settings = settings
	if terrain:
		wishes = terrain.finer_wishes


## Beside the downloaded land, which the player may keep on a larger disk.
static func _folder_in(shelf: Shelf) -> String:
	return shelf.own.path_join("finer") if shelf.own != "" else ""


## Whether they are where they belong. If not, `use` takes a new folder.
func is_in(shelf: Shelf) -> bool:
	return folder == _folder_in(shelf)


## Knows the land that is about to be opened. Images that are there show in any case.
func use(shelf: Shelf, catalogue: Catalogue) -> void:
	var there := _folder_in(shelf)
	if there != folder or why != "":
		if folder != "" and why == "":
			# Nobody would ever find them again.
			_terrain.clear_finer()
		folder = there
		why = ""
		if there != "":
			var failed := _terrain.keep_finer(there, _most())
			why = "" if failed == "" else IN_USE if failed == "used" else UNUSABLE
	_services.clear()
	if there != "" and why == "":
		for square: String in shelf.whole:
			var country := catalogue.country_of(square)
			if country and not country.finer.is_empty():
				_services[square] = country.finer
	follow()


## Follows the settings.
func follow() -> void:
	if _terrain == null:
		return
	var squares := {}
	if _settings.value("finer"):
		for square: String in _services:
			# The tiles of the game have the zoom of the four images that they are made of, less one.
			squares[square] = _services[square].to - 1
	_terrain.serve_finer(squares)
	_terrain.limit_finer(_most())
	if squares.is_empty():
		_end()


func _most() -> int:
	return int(_settings.value("finer_room") * 1e9)


## Bytes on the disk.
func bytes() -> int:
	return _terrain.finer_stats().bytes if _terrain else 0


func clear() -> void:
	if _terrain:
		_terrain.clear_finer()


## Whether somebody has finer images of a square, and the game can show them.
func serves(square: String) -> bool:
	return _services.has(square)


## Who may be asked about the land that is here, with the names of their computers.
func services() -> Array[String]:
	var found: Array[String] = []
	for service: Dictionary in _services.values():
		var words := "%s (%s)" % [service.by, Catalogue.host_of(service.address)]
		if not words in found:
			found.append(words)
	return found


## What the player should know before turning it on, or why none come, in the player's language.
func says() -> String:
	if trouble() != "":
		return Words.say(trouble())
	if _services.is_empty():
		return Words.say("Nobody has finer images of the scenery on this computer.")
	return Words.say("Whoever sends them then sees the internet address of this computer and where you fly: %s.", ", ".join(services()))


## Who made the images that may show.
func credits() -> Array[String]:
	var found: Array[String] = []
	for service: Dictionary in _services.values():
		if not service.credit in found:
			found.append(service.credit)
	return found


## Why none come at the moment, in English. Nothing if all is well.
func trouble() -> String:
	if why != "":
		return why
	if not _has_room or _terrain and _terrain.finer_stats().why != "":
		return Fetcher.FULL
	_lock.lock()
	var reason := _reason
	_lock.unlock()
	return reason


func _process(delta: float) -> void:
	_until_look -= delta
	if _until_look > 0.0 or _services.is_empty() or not _settings.value("finer"):
		return
	_until_look = LOOK
	_take_answers()
	_until_room -= LOOK
	if _until_room <= 0.0:
		_until_room = 5.0
		var disk := DirAccess.open(folder)
		_has_room = disk != null and disk.get_space_left() > Fetcher.SPARE
	var wanted := {}
	var queue: Array[Dictionary] = []
	if _has_room:
		for tile: Vector3i in wishes.call(MOST):
			wanted[tile] = true
			var service: Dictionary = _services.get(_square_of(tile), {})
			if _wanted_before.has(tile) and not _settling.has(tile) and not service.is_empty():
				queue.append({tile = tile, address = service.address})
	_wanted_before = wanted
	_lock.lock()
	_queue = queue.filter(func(job: Dictionary) -> bool: return not _busy.has(job.tile))
	_lock.unlock()
	if _threads.is_empty() and not queue.is_empty():
		_stop = false
		for i in WORKERS:
			var thread := Thread.new()
			_threads.append(thread)
			thread.start(_work)


static func _square_of(tile: Vector3i) -> String:
	var up := tile.z - Shelf.ZOOM
	return "%d-%d-%d" % [Shelf.ZOOM, tile.x >> up, tile.y >> up]


func _take_answers() -> void:
	var now := Time.get_ticks_msec() / 1000.0
	for tile: Vector3i in _settling.keys():
		if now - _settling[tile] > SETTLES:
			_settling.erase(tile)
	_lock.lock()
	var answers := _answers
	_answers = []
	for answer in answers:
		_busy.erase(answer.tile)
	_lock.unlock()
	for answer in answers:
		if answer.has("quarters"):
			var quarters: Array[PackedByteArray] = answer.quarters
			_terrain.take_finer(answer.tile, quarters)
			_settling[answer.tile] = now
			came += 1
			for quarter in quarters:
				bytes_came += quarter.size()


func _end() -> void:
	_lock.lock()
	_stop = true
	_queue = []
	_reason = ""
	_failures = 0
	_lock.unlock()
	for thread in _threads:
		thread.wait_to_finish()
	_threads.clear()
	_take_answers()
	_wanted_before.clear()


func _exit_tree() -> void:
	_end()


# --- In threads of their own ------------------------------------------------------------------------------------------

func _work() -> void:
	var line := Line.new(_is_stopped)
	while not _is_stopped():
		var job := {}
		_lock.lock()
		if not _queue.is_empty() and Time.get_ticks_msec() >= _next_question:
			job = _queue.pop_front()
			_busy[job.tile] = true
		_lock.unlock()
		if job.is_empty():
			OS.delay_msec(15)
			continue
		var answer := {tile = job.tile}
		var quarters := _bring(line, job)
		if quarters.size() == FOUR.size():
			answer.quarters = quarters
		_lock.lock()
		_answers.append(answer)
		_lock.unlock()


func _is_stopped() -> bool:
	_lock.lock()
	var stop := _stop
	_lock.unlock()
	return stop


## The four images of a tile, empty ones where the service has none. Fewer than four if something went wrong.
func _bring(line: Line, job: Dictionary) -> Array[PackedByteArray]:
	var found: Array[PackedByteArray] = []
	for quarter in FOUR:
		if not _wait_for_turn():
			return []
		var address: String = job.address.replace("{z}", str(job.tile.z + 1)).replace("{x}", str(job.tile.x * 2 + quarter.x)).replace("{y}", str(job.tile.y * 2 + quarter.y))
		var code := line.ask(address)
		if code == 200 and line.body.size() > 0:
			found.append(line.body)
		elif code in NOTHING:
			found.append(PackedByteArray())
		else:
			_rest(code)
			return []
	_lock.lock()
	# Unless another one has heard meanwhile that something is wrong.
	if _next_question <= Time.get_ticks_msec() + SPACING:
		_failures = 0
		_reason = ""
	_lock.unlock()
	return found


## Keeps some time between any two questions. Returns false if it should stop.
func _wait_for_turn() -> bool:
	while not _is_stopped():
		var now := Time.get_ticks_msec()
		_lock.lock()
		var turn := now >= _next_question
		if turn:
			_next_question = now + SPACING
		_lock.unlock()
		if turn:
			return true
		OS.delay_msec(5)
	return false


## Something went wrong: nobody asks for a while.
func _rest(code: int) -> void:
	if _is_stopped():
		return
	_lock.lock()
	var now := Time.get_ticks_msec()
	# The others may have noticed it too.
	if _next_question <= now + SPACING:
		var seconds := TOO_MUCH if code in [403, 429] else rests[mini(_failures, rests.size() - 1)]
		_next_question = now + int(seconds * 1000.0)
		_failures += 1
	_reason = Fetcher.UNREACHABLE
	_lock.unlock()


## A connection that stays open from one question to the next.
class Line:
	extends RefCounted

	var body := PackedByteArray()
	var _client: HTTPClient
	## Where it leads to.
	var _to := ""
	var _is_stopped: Callable

	func _init(is_stopped: Callable) -> void:
		_is_stopped = is_stopped

	## Asks for an address. Returns the code of the answer, whose `body` is then there, or 0 if there was none.
	func ask(address: String) -> int:
		var begins := address.get_slice("/", 0) + "//" + address.get_slice("://", 1).get_slice("/", 0)
		if _client and _to == begins:
			var code := _try(address.trim_prefix(begins))
			if code != 0:
				return code
			# The other side may have closed it meanwhile.
		if not _connect_to(begins):
			_client = null
			return 0
		return _try(address.trim_prefix(begins))

	func _connect_to(begins: String) -> bool:
		_to = begins
		_client = HTTPClient.new()
		_client.read_chunk_size = 1 << 16
		var host := begins.get_slice("://", 1)
		var port := host.get_slice(":", 1).to_int() if ":" in host else -1
		var safe := TLSOptions.client() if begins.begins_with("https://") else null
		return _client.connect_to_host(host.get_slice(":", 0), port, safe) == OK and _wait([HTTPClient.STATUS_RESOLVING, HTTPClient.STATUS_CONNECTING]) \
			and _client.get_status() == HTTPClient.STATUS_CONNECTED

	func _try(path: String) -> int:
		body = PackedByteArray()
		_client.poll()
		if _client.get_status() != HTTPClient.STATUS_CONNECTED or _client.request(HTTPClient.METHOD_GET, path, []) != OK \
				or not _wait([HTTPClient.STATUS_REQUESTING]) or not _client.has_response():
			return 0
		var code := _client.get_response_code()
		var length := _client.get_response_body_length()
		var until := Time.get_ticks_msec() + int(PATIENCE * 1000.0)
		while _client.get_status() == HTTPClient.STATUS_BODY:
			_client.poll()
			var bytes := _client.read_response_body_chunk() if _client.get_status() == HTTPClient.STATUS_BODY else PackedByteArray()
			body.append_array(bytes)
			if body.size() > LARGEST or Time.get_ticks_msec() > until or _is_stopped.call():
				_client = null
				return 0
			if bytes.is_empty():
				OS.delay_msec(2)
		return code if length < 0 or body.size() == length else 0

	## Waits while the connection is in one of these states. Returns false if that takes too long, or if it should stop.
	func _wait(states: Array) -> bool:
		var until := Time.get_ticks_msec() + int(PATIENCE * 1000.0)
		while _client.get_status() in states:
			if Time.get_ticks_msec() > until or _is_stopped.call():
				return false
			_client.poll()
			OS.delay_msec(2)
		return true
