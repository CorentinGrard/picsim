class_name Fetcher
extends Node
## Downloads squares of land while the game goes on, one file after the other. It can be stopped at any time and goes on where
## it was, also after the game was closed. A file only gets its name once all of it is there and its checksum is right.
##
## It never begins by itself: only once the player has asked for it.

## Something has begun or ended, or a square has `arrived`.
signal changed
signal arrived(name: String)

enum State { IDLE, WORKING, STOPPED, FAILED }

## Files on their way have the beginning of their checksum in their names, so that a part of an old one is never continued.
const PART := ".part"
## Seconds between tries after something went wrong. They begin anew with every byte that comes.
const WAITS: Array[float] = [1.0, 4.0, 15.0, 30.0]
## Seconds without an answer.
const PATIENCE := 25.0
const REDIRECTS := 6
const CHUNK := 1 << 18
## Bytes that must stay free on the disk.
const SPARE := 500_000_000

const UNREACHABLE := "The server cannot be reached."
const MISSING := "The server does not have this scenery any more."
const FULL := "The disk is full."
const DAMAGED := "What arrives is not what the catalogue says."

var shelf: Shelf
var state := State.IDLE
## Why it has stopped, in English.
var why := ""
## Bytes of all that was asked for, how many of them are there, and how many come each second.
var total := 0
var done := 0
var speed := 0.0
## The tests wait less long.
var waits := WAITS
var _jobs: Array[Catalogue.Job] = []
var _thread: Thread
var _lock := Mutex.new()
## Both threads use these, one at a time.
var _stop := false
var _got := 0
var _finished: Array[String] = []
var _reason := ""
## Only the thread uses these.
var _failure := ""
var _tried := 0
## Bytes when the speed was last measured, and when, milliseconds.
var _measured := Vector2i.ZERO


func _init(new_shelf: Shelf) -> void:
	shelf = new_shelf


## Adds squares to what is wanted, and begins.
func fetch(jobs: Array[Catalogue.Job]) -> void:
	halt()
	for job in jobs:
		if not is_wanted(job.name, job.far):
			_jobs.append(job)
	go_on()


## Remembers what was asked for another time, without beginning.
func keep(jobs: Array[Catalogue.Job]) -> void:
	_jobs = jobs
	total = Catalogue.bytes_of(_jobs)
	done = _there(_jobs)
	_end(State.IDLE if _jobs.is_empty() else State.STOPPED)


## What is still wanted, each as the names of its files begin.
func names() -> Array:
	return _jobs.map(func(job: Catalogue.Job) -> String: return job.name + (Shelf.FAR if job.far else ""))


## Whether a square is on its way or waits for its turn, in one form or in any.
func is_wanted(name_of_it: String, far: Variant = null) -> bool:
	return _jobs.any(func(job: Catalogue.Job) -> bool: return job.name == name_of_it and (far == null or job.far == far))


func left() -> int:
	return _jobs.size()


## Goes on with what is left.
func go_on() -> void:
	if _thread or _jobs.is_empty():
		return
	total = Catalogue.bytes_of(_jobs)
	_got = _there(_jobs)
	done = _got
	why = ""
	# What was there before counts for nothing any more, once all of it is.
	if total - done + SPARE > shelf.room():
		_end(State.FAILED, FULL)
		return
	_stop = false
	_reason = ""
	_measured = Vector2i(done, Time.get_ticks_msec())
	speed = 0.0
	state = State.WORKING
	_thread = Thread.new()
	_thread.start(_run.bind(_jobs.duplicate()))
	changed.emit()


## Stops for now, and keeps what has come.
func halt() -> void:
	if _thread == null:
		return
	_lock.lock()
	_stop = true
	_lock.unlock()
	_thread.wait_to_finish()
	_thread = null
	done = _got
	_take_finished()
	_end(State.IDLE if _jobs.is_empty() else State.STOPPED)


## Gives up what has not arrived, and deletes its parts.
func give_up() -> void:
	halt()
	_jobs.clear()
	clean()
	_end(State.IDLE)


## Deletes parts of files that nobody waits for.
func clean() -> void:
	if not DirAccess.dir_exists_absolute(shelf.own):
		return
	var wanted := {}
	for job in _jobs:
		for file in job.files:
			wanted[_part_of(file).get_file()] = true
			wanted[file.name + Shelf.NEW] = true
	for file in DirAccess.get_files_at(shelf.own):
		if (file.ends_with(PART) or file.ends_with(Shelf.NEW)) and not wanted.has(file) and Shelf.is_name(file.get_slice(".", 0)):
			DirAccess.remove_absolute(shelf.own.path_join(file))


func _end(new_state: State, reason := "") -> void:
	state = new_state
	why = reason
	speed = 0.0
	if _jobs.is_empty():
		total = 0
		done = 0
	changed.emit()


func _process(_delta: float) -> void:
	if _thread == null:
		return
	_lock.lock()
	done = _got
	_lock.unlock()
	var now := Time.get_ticks_msec()
	if now - _measured.y > 500:
		var measured := maxf(done - _measured.x, 0.0) * 1000.0 / (now - _measured.y)
		speed = measured if speed == 0.0 else lerpf(speed, measured, 0.2)
		_measured = Vector2i(done, now)
	_take_finished()
	if not _thread.is_alive():
		_thread.wait_to_finish()
		_thread = null
		_take_finished()
		_end(State.IDLE if _reason == "" and _jobs.is_empty() else State.FAILED, _reason)


## Squares that the thread has put into place.
func _take_finished() -> void:
	_lock.lock()
	var names := _finished.duplicate()
	_finished.clear()
	_lock.unlock()
	if names.is_empty():
		return
	for stem: String in names:
		var far := stem.ends_with(Shelf.FAR)
		_jobs = _jobs.filter(func(job: Catalogue.Job) -> bool: return job.name != stem.trim_suffix(Shelf.FAR) or job.far != far)
	shelf.read()
	for stem: String in names:
		arrived.emit(stem.trim_suffix(Shelf.FAR))
	changed.emit()


func _exit_tree() -> void:
	halt()


# --- In a thread of its own -------------------------------------------------------------------------------------------

func _is_stopped() -> bool:
	_lock.lock()
	var stop := _stop
	_lock.unlock()
	return stop


func _count(bytes: int) -> void:
	_lock.lock()
	_got += bytes
	_lock.unlock()


func _part_of(file: Dictionary) -> String:
	return shelf.own.path_join("%s.%s%s" % [file.name, file.sha.left(12), PART])


## Bytes that are already there from another time.
func _there(jobs: Array[Catalogue.Job]) -> int:
	var sum := 0
	for job in jobs:
		for file in job.files:
			var ready := Shelf.length_of(shelf.own.path_join(file.name) + Shelf.NEW)
			sum += file.size if ready == file.size else mini(maxi(Shelf.length_of(_part_of(file)), 0), file.size)
	return sum


func _run(jobs: Array[Catalogue.Job]) -> void:
	DirAccess.make_dir_recursive_absolute(shelf.own)
	for job in jobs:
		for file in job.files:
			_failure = ""
			if not _bring(file):
				_lock.lock()
				_reason = _failure
				_lock.unlock()
				return
		var stem: String = job.name + (Shelf.FAR if job.far else "")
		# Where another program holds an old file, the new ones wait for the next start of the game.
		Shelf.put_into_place(shelf.own.path_join(stem))
		_lock.lock()
		_finished.append(stem)
		_lock.unlock()


## Gets one file, however long it takes. Returns false if that is not possible, or if it should stop.
func _bring(file: Dictionary) -> bool:
	var ready: String = shelf.own.path_join(file.name) + Shelf.NEW
	if Shelf.length_of(ready) == file.size:
		if _sum_of(ready) == file.sha:
			return true
		if _is_stopped():
			return false
		DirAccess.remove_absolute(ready)
		_count(-file.size)
	_tried = 0
	var damaged := 0
	while not _is_stopped():
		_failure = _load(file)
		if _failure == "":
			if DirAccess.rename_absolute(_part_of(file), ready) == OK:
				return true
			_failure = FULL
		if _failure == DAMAGED:
			damaged += 1
		if _failure in [FULL, MISSING] or damaged > 1 or _tried >= waits.size():
			return false
		var until := Time.get_ticks_msec() + int(1000.0 * waits[_tried])
		_tried += 1
		while Time.get_ticks_msec() < until and not _is_stopped():
			OS.delay_msec(20)
	return false


## The checksum of a file, or nothing if it should stop meanwhile.
func _sum_of(path: String) -> String:
	var file := FileAccess.open(path, FileAccess.READ)
	var sum := HashingContext.new()
	sum.start(HashingContext.HASH_SHA256)
	while file and file.get_position() < file.get_length():
		if _is_stopped():
			return ""
		sum.update(file.get_buffer(1 << 22))
	return sum.finish().hex_encode()


## Gets what is still missing of a file, and compares its checksum. Returns nothing, or what went wrong.
func _load(file: Dictionary) -> String:
	var path := _part_of(file)
	var part := FileAccess.open(path, FileAccess.READ_WRITE if FileAccess.file_exists(path) else FileAccess.WRITE_READ)
	if part == null:
		return FULL
	var sum := HashingContext.new()
	sum.start(HashingContext.HASH_SHA256)
	while part.get_position() < part.get_length():
		if _is_stopped():
			return UNREACHABLE
		sum.update(part.get_buffer(1 << 22))
	var have := part.get_length()
	if have > file.size:
		return _damaged(part, path, file.size)
	if have < file.size:
		var answer: Variant = _ask(file.address, have)
		if answer is String:
			return _damaged(part, path, have) if answer == DAMAGED else answer
		var client: HTTPClient = answer[0]
		if answer[1] != have:
			# This server only sends whole files.
			_count(-have)
			have = 0
			part.resize(0)
			sum = HashingContext.new()
			sum.start(HashingContext.HASH_SHA256)
		part.seek(have)
		var heard := Time.get_ticks_msec()
		while client.get_status() == HTTPClient.STATUS_BODY:
			if _is_stopped():
				return UNREACHABLE
			client.poll()
			if client.get_status() != HTTPClient.STATUS_BODY:
				break
			var bytes := client.read_response_body_chunk()
			if bytes.is_empty():
				if Time.get_ticks_msec() - heard > PATIENCE * 1000.0:
					break
				OS.delay_msec(3)
				continue
			heard = Time.get_ticks_msec()
			_tried = 0
			if have + bytes.size() > file.size:
				return _damaged(part, path, have)
			if not part.store_buffer(bytes):
				return FULL
			sum.update(bytes)
			have += bytes.size()
			_count(bytes.size())
		if have < file.size:
			return UNREACHABLE
	if sum.finish().hex_encode() != file.sha:
		return _damaged(part, path, have)
	part.close()
	return ""


## Deletes a part that is of no use, of which so many bytes had been counted.
func _damaged(part: FileAccess, path: String, counted: int) -> String:
	part.close()
	DirAccess.remove_absolute(path)
	_count(-counted)
	return DAMAGED


## Asks for a file from a byte on. Returns the open connection and the byte with which it begins, or what went wrong.
func _ask(address: String, from: int) -> Variant:
	for turn in REDIRECTS:
		if not Catalogue.is_address(address):
			return UNREACHABLE
		var secure := address.begins_with("https://")
		var rest := address.get_slice("://", 1)
		var host := rest.get_slice("/", 0)
		var client := HTTPClient.new()
		client.read_chunk_size = CHUNK
		var port := host.get_slice(":", 1).to_int() if ":" in host else -1
		if client.connect_to_host(host.get_slice(":", 0), port, TLSOptions.client() if secure else null) != OK:
			return UNREACHABLE
		if not _wait(client, [HTTPClient.STATUS_RESOLVING, HTTPClient.STATUS_CONNECTING]) or client.get_status() != HTTPClient.STATUS_CONNECTED:
			return UNREACHABLE
		var wanted := PackedStringArray(["Range: bytes=%d-" % from] if from > 0 else [])
		if client.request(HTTPClient.METHOD_GET, rest.trim_prefix(host) if "/" in rest else "/", wanted) != OK:
			return UNREACHABLE
		if not _wait(client, [HTTPClient.STATUS_REQUESTING]) or not client.has_response():
			return UNREACHABLE
		match client.get_response_code():
			200:
				return [client, 0]
			206:
				return [client, from]
			301, 302, 303, 307, 308:
				var next := _header(client, "location")
				# From a safe address only to another one.
				if secure and next.begins_with("http://"):
					return UNREACHABLE
				address = next if "://" in next else address.get_slice("://", 0) + "://" + host + next
			404, 410:
				return MISSING
			416:
				return DAMAGED
			_:
				return UNREACHABLE
	return UNREACHABLE


static func _header(client: HTTPClient, wanted: String) -> String:
	for line in client.get_response_headers():
		if line.get_slice(":", 0).strip_edges().to_lower() == wanted:
			return line.substr(line.find(":") + 1).strip_edges()
	return ""


## Waits while the connection is in one of these states. Returns false if that takes too long, or if it should stop.
func _wait(client: HTTPClient, states: Array) -> bool:
	var until := Time.get_ticks_msec() + int(PATIENCE * 1000.0)
	while client.get_status() in states:
		if Time.get_ticks_msec() > until or _is_stopped():
			return false
		client.poll()
		OS.delay_msec(5)
	return true
