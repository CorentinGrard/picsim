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
	# Nearly from wall to wall, with a lobe between the legs.
	lobe = [Vector2(0, 0), Vector2(0.28, 0.0), Vector2(0.45, 0.03), Vector2(0.64, 0.18), Vector2(0.80, 0.32), Vector2(0.92, 0.48), Vector2(0.995, 0.61), Vector2(0.985, 0.66), Vector2(0.88, 0.675), Vector2(0.60, 0.68), Vector2(0.38, 0.69), Vector2(0.27, 0.73), Vector2(0.215, 0.81), Vector2(0.20, 0.90), Vector2(0.14, 0.985), Vector2(0.0, 1.0)],
	# With wings over the knees that reach the frame of the canopy: rounded as at Schleicher, with corners as at Schempp-Hirth, and
	# in between.
	bell = [Vector2(0, 0), Vector2(0.18, 0.006), Vector2(0.33, 0.035), Vector2(0.45, 0.095), Vector2(0.56, 0.20), Vector2(0.66, 0.35), Vector2(0.77, 0.52), Vector2(0.88, 0.66), Vector2(0.965, 0.76), Vector2(1.0, 0.86), Vector2(0.98, 0.95), Vector2(0.92, 0.99), Vector2(0.82, 0.985), Vector2(0.68, 0.94), Vector2(0.54, 0.92), Vector2(0.42, 0.97), Vector2(0.33, 1.07), Vector2(0.28, 1.2)],
	angular = [Vector2(0, 0), Vector2(0.20, 0), Vector2(0.35, 0.004), Vector2(0.42, 0.05), Vector2(0.60, 0.33), Vector2(0.80, 0.63), Vector2(0.94, 0.83), Vector2(1.0, 0.92), Vector2(0.99, 0.985), Vector2(0.92, 1.0), Vector2(0.75, 1.0), Vector2(0.58, 1.0), Vector2(0.44, 1.03), Vector2(0.34, 1.10), Vector2(0.28, 1.2)],
	# Wide above too, as in the trainers of Schleicher.
	steep = [Vector2(0, 0), Vector2(0.45, 0.0), Vector2(0.70, 0.008), Vector2(0.775, 0.05), Vector2(0.83, 0.25), Vector2(0.90, 0.53), Vector2(0.97, 0.80), Vector2(1.0, 0.93), Vector2(0.97, 0.995), Vector2(0.85, 1.0), Vector2(0.60, 1.0), Vector2(0.44, 1.03), Vector2(0.34, 1.10), Vector2(0.28, 1.2)],
	hump = [Vector2(0, 0), Vector2(0.24, 0.004), Vector2(0.44, 0.035), Vector2(0.62, 0.12), Vector2(0.76, 0.27), Vector2(0.87, 0.47), Vector2(0.95, 0.70), Vector2(1.0, 0.92), Vector2(0.985, 0.99), Vector2(0.92, 1.0), Vector2(0.78, 0.94), Vector2(0.62, 0.91), Vector2(0.47, 0.95), Vector2(0.36, 1.05), Vector2(0.30, 1.2)],
	# On a wide foot: a box as at Glaser-Dirks, and a shield.
	tee = [Vector2(0, 0), Vector2(0.55, 0.0), Vector2(0.84, 0.008), Vector2(0.96, 0.06), Vector2(1.0, 0.20), Vector2(1.0, 0.55), Vector2(1.0, 0.82), Vector2(0.965, 0.95), Vector2(0.88, 1.0), Vector2(0.72, 1.035), Vector2(0.56, 1.11), Vector2(0.48, 1.22), Vector2(0.45, 1.36)],
	shield = [Vector2(0, 0), Vector2(0.18, 0.003), Vector2(0.33, 0.03), Vector2(0.62, 0.16), Vector2(0.88, 0.285), Vector2(0.98, 0.35), Vector2(1.0, 0.44), Vector2(1.0, 0.66), Vector2(0.97, 0.78), Vector2(0.86, 0.89), Vector2(0.72, 0.98), Vector2(0.62, 1.06), Vector2(0.55, 1.18)],
	# Round above and flat below, with a foot or without.
	hood = [Vector2(0, 0), Vector2(0.28, 0.012), Vector2(0.52, 0.06), Vector2(0.72, 0.17), Vector2(0.88, 0.34), Vector2(0.97, 0.54), Vector2(1.0, 0.75), Vector2(0.975, 0.91), Vector2(0.88, 0.985), Vector2(0.72, 1.0), Vector2(0.50, 1.0), Vector2(0.38, 1.03)],
	box = [Vector2(0, 0), Vector2(0.45, 0.008), Vector2(0.74, 0.03), Vector2(0.90, 0.09), Vector2(0.97, 0.22), Vector2(1.0, 0.50), Vector2(0.995, 0.80), Vector2(0.95, 0.95), Vector2(0.84, 1.0), Vector2(0.60, 1.0), Vector2(0.40, 1.0)],
	ellipse = [Vector2(0, 0), Vector2(0.26, 0.018), Vector2(0.50, 0.067), Vector2(0.71, 0.148), Vector2(0.87, 0.254), Vector2(0.97, 0.38), Vector2(1.0, 0.50), Vector2(0.97, 0.62), Vector2(0.87, 0.746), Vector2(0.71, 0.852), Vector2(0.52, 0.93), Vector2(0.38, 1.0), Vector2(0.33, 1.1)],
	# Of older gliders: an oval with a lobe, a wide one that gets narrower below, one with six corners, and half a disc from wall to
	# wall.
	oval = [Vector2(0, 0), Vector2(0.25, 0.010), Vector2(0.50, 0.065), Vector2(0.72, 0.18), Vector2(0.90, 0.38), Vector2(0.985, 0.58), Vector2(0.985, 0.74), Vector2(0.90, 0.83), Vector2(0.72, 0.85), Vector2(0.52, 0.83), Vector2(0.37, 0.86), Vector2(0.27, 0.94), Vector2(0.14, 0.99), Vector2(0.0, 1.0)],
	trapeze = [Vector2(0, 0), Vector2(0.35, 0.0), Vector2(0.66, 0.012), Vector2(0.90, 0.12), Vector2(1.0, 0.28), Vector2(0.98, 0.42), Vector2(0.87, 0.70), Vector2(0.75, 0.93), Vector2(0.66, 1.0), Vector2(0.33, 1.0), Vector2(0.0, 1.0)],
	hexagon = [Vector2(0, 0), Vector2(0.38, 0), Vector2(0.54, 0.03), Vector2(0.80, 0.26), Vector2(0.97, 0.42), Vector2(1.0, 0.49), Vector2(0.97, 0.57), Vector2(0.72, 0.78), Vector2(0.47, 0.97), Vector2(0.36, 1.0), Vector2(0.0, 1.0)],
	disc = [Vector2(0, 0), Vector2(0.30, 0.03), Vector2(0.56, 0.13), Vector2(0.78, 0.31), Vector2(0.92, 0.54), Vector2(0.99, 0.80), Vector2(0.99, 0.96), Vector2(0.94, 1.0), Vector2(0.50, 1.0), Vector2(0.0, 1.0)],
	# From wall to wall, with room for the knees.
	arch = [Vector2(0, 0), Vector2(0.28, 0.008), Vector2(0.52, 0.045), Vector2(0.73, 0.125), Vector2(0.88, 0.25), Vector2(0.97, 0.43), Vector2(1.0, 0.64), Vector2(0.99, 0.86), Vector2(0.93, 0.985), Vector2(0.80, 1.0), Vector2(0.62, 0.93), Vector2(0.45, 0.90), Vector2(0.20, 0.96), Vector2(0.0, 0.975)],
	# Of the Blaniks: round above, with wings over the knees and a tongue between them, like a mask. And half of six corners.
	mask = [Vector2(0, 0), Vector2(0.17, 0.006), Vector2(0.345, 0.04), Vector2(0.53, 0.115), Vector2(0.76, 0.24), Vector2(0.93, 0.36), Vector2(0.995, 0.465), Vector2(0.975, 0.60), Vector2(0.88, 0.69), Vector2(0.65, 0.755), Vector2(0.40, 0.79), Vector2(0.27, 0.86), Vector2(0.18, 0.95), Vector2(0.0, 1.0)],
	roof = [Vector2(0, 0), Vector2(0.46, 0.0), Vector2(0.58, 0.05), Vector2(0.80, 0.32), Vector2(0.95, 0.58), Vector2(1.0, 0.76), Vector2(0.99, 0.94), Vector2(0.94, 1.0), Vector2(0.50, 1.0), Vector2(0.0, 1.0)],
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
	# Known from a drawing, or else fitted to the hull.
	board.exact = given.has("outline")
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
	var left: Array = []
	for size: String in ["80", "57", "80x59"]:
		# Before the small instruments, what had no room in the large holes and is made for small ones too.
		var wanted: Array = left.filter(func(kind: String) -> bool: return size in Instruments.KINDS[kind].made) + WANTED[called].get(size, [])
		var free := there.keys().filter(func(name: String) -> bool: return there[name].size == size and not there[name].kind in stays)
		# What is already there and wanted stays, as far as there is room for all that matters more.
		left = wanted.slice(free.size())
		wanted = wanted.slice(0, free.size())
		for name: String in free.duplicate():
			if there[name].kind in wanted:
				wanted.erase(there[name].kind)
				free.erase(name)
		for name: String in free:
			there[name].kind = wanted.pop_front() if not wanted.is_empty() else InstrumentPanel.BLANK
