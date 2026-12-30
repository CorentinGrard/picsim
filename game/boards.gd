class_name Boards
## The board of each glider and what else is its own in the cockpit, from `boards.json`.
##
## There, lengths are millimetres: holes are to the right of the middle and down from the upper edge of the board, with the size
## that instruments are made for, and the instrument that the glider was delivered with. A glider is `like` another one, or like a
## family, except for what it says itself. `seats` are "one" unless it says "tandem" or "beside".

const FILE := "res://boards.json"
## Half the outline of each kind of board, as parts of half its width and of its height, down from the middle of the upper edge.
const SHAPES := {
	# On a foot between the legs, round like a mushroom.
	mushroom = [Vector2(0, 0), Vector2(0.32, 0), Vector2(0.55, 0.004), Vector2(0.72, 0.03), Vector2(0.86, 0.08), Vector2(0.95, 0.155), Vector2(0.997, 0.26), Vector2(1.0, 0.385), Vector2(0.975, 0.52), Vector2(0.92, 0.66), Vector2(0.82, 0.795), Vector2(0.68, 0.90), Vector2(0.535, 0.962), Vector2(0.44, 1.0)],
	# The same with corners.
	stem = [Vector2(0, 0), Vector2(0.45, 0.0), Vector2(0.74, 0.012), Vector2(0.90, 0.05), Vector2(0.985, 0.13), Vector2(1.0, 0.25), Vector2(1.0, 0.45), Vector2(0.99, 0.62), Vector2(0.94, 0.75), Vector2(0.82, 0.87), Vector2(0.66, 0.95), Vector2(0.44, 1.0)],
	# From wall to wall, with room for the knees.
	arch = [Vector2(0, 0), Vector2(0.28, 0.008), Vector2(0.52, 0.045), Vector2(0.73, 0.125), Vector2(0.88, 0.25), Vector2(0.97, 0.43), Vector2(1.0, 0.64), Vector2(0.99, 0.86), Vector2(0.93, 0.985), Vector2(0.80, 1.0), Vector2(0.62, 0.93), Vector2(0.45, 0.90), Vector2(0.20, 0.96), Vector2(0.0, 0.975)],
	# A plank with round corners.
	plank = [Vector2(0, 0), Vector2(0.45, 0.0), Vector2(0.80, 0.01), Vector2(0.95, 0.07), Vector2(1.0, 0.24), Vector2(1.0, 0.50), Vector2(1.0, 0.76), Vector2(0.95, 0.93), Vector2(0.80, 0.99), Vector2(0.45, 1.0), Vector2(0.0, 1.0)],
}
static var _all := {}
static var _made := {}


## What `Interior` needs.
static func of(id: String) -> Dictionary:
	if _made.has(id):
		return _made[id]
	var spec := _entry(id)
	spec.boards = []
	spec.seats = spec.get("seats", "one")
	for seat: String in ["front", "back"]:
		if spec.has(seat) and (seat == "front" or spec.seats == "tandem"):
			spec.boards.append(_board(seat, spec[seat]))
	_made[id] = spec
	return spec


static func known() -> Array:
	if _all.is_empty():
		_all = (load(FILE) as JSON).data
	return _all.keys()


static func _entry(id: String) -> Dictionary:
	known()
	var given: Dictionary = _all[id].duplicate(true)
	if not given.has("like"):
		return given
	var whole := _entry(given.like)
	for key: String in given:
		if key in ["front", "back", "colours"] and whole.has(key):
			whole[key].merge(given[key], true)
		elif key != "like":
			whole[key] = given[key]
	return whole


static func _board(seat: String, given: Dictionary) -> Dictionary:
	var board := given.duplicate(true)
	board.seat = seat
	board.outline = []
	var points: Array = given.get("outline", [])
	if points.is_empty():
		for p: Vector2 in SHAPES[given.shape]:
			points.append([p.x * given.wide / 2.0, p.y * given.high])
	for p: Array in points:
		board.outline.append(Vector2(p[0], p[1]) / 1000.0)
	board.neck = given.get("neck", 0.0) / 1000.0
	if board.neck > 0.0:
		board.outline[-1].x = maxf(board.outline[-1].x, board.neck + 0.0025)
	board.wide = given.wide / 2000.0
	for name: String in ["ahead", "below", "cowl", "lip"]:
		if given.has(name):
			board[name] = given[name] / 1000.0
	return board


## The panel that a glider was delivered with, or what is made of it: "school", "cross-country" or "vintage". The altimeter, the
## airspeed indicator and the slip ball stay where they are.
static func panel(id: String, called: String) -> InstrumentPanel:
	var made := InstrumentPanel.new()
	made.board = id
	for board: Dictionary in of(id).boards:
		var there := {}
		for name: String in board.holes:
			var hole: Array = board.holes[name]
			there[name] = {kind = str(hole[3]).get_slice("@", 0), size = hole[2]}
		var knots: bool = board.holes.values().any(func(hole: Array) -> bool: return hole[3] == "airspeed@kt")
		if called != "delivered":
			_change(there, called)
		for name: String in there:
			var place := {kind = there[name].kind}
			if knots and Instruments.units_of(place.kind).size() > 1:
				place.unit = "ft" if place.kind == "altimeter" else "kt"
			made.places[board.seat + "_" + name] = place
	made.places.front_arm = {kind = "computer", screen = FlightComputer.USUAL.screen, side = FlightComputer.USUAL.side} if called == "cross-country" else {kind = InstrumentPanel.BLANK}
	return made


## What each kind of panel has besides what stays, in the order of what matters most.
const WANTED := {
	"school" = {"80" = ["vane", "averager"], "57" = ["clock", "radio"]},
	"cross-country" = {"80" = ["electronic", "vane", "averager", "indicator"], "57" = ["radio", "clock", "thermometer", "load"], "80x59" = ["logger"]},
	"vintage" = {"80" = ["vane"]},
}


static func _change(there: Dictionary, called: String) -> void:
	var stays := ["altimeter", "airspeed", "ball"]
	for size: String in ["80", "57", "80x59"]:
		var wanted: Array = WANTED[called].get(size, []).duplicate()
		var free := there.keys().filter(func(name: String) -> bool: return there[name].size == size and not there[name].kind in stays)
		# What is already there and wanted stays, as far as there is room for all that matters more.
		wanted = wanted.slice(0, free.size())
		for name: String in free.duplicate():
			if there[name].kind in wanted:
				wanted.erase(there[name].kind)
				free.erase(name)
		for name: String in free:
			there[name].kind = wanted.pop_front() if not wanted.is_empty() else InstrumentPanel.BLANK
