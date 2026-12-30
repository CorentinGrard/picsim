class_name SkySection
extends Control
## Draws a day as a cut through the air, from the lowest side of the land to its highest one: clouds, thermals, waves, wind
## and sun, all from the numbers of that day. Nothing here is where it will be in the air: only heights, amounts and strengths are.

## Up to the first height, metres, the section takes this part of the picture, on small and large ones. The rest shows the
## sky up to the second, squeezed.
const LOW := 3500.0
const TOP := 11500.0
const PART := [0.74, 0.70]
## Lines of height that are drawn on a large one.
const LINES := [1000, 2000, 3000, 5000, 10000]
## Where the second drawing of a day that changes begins, at the top and at the bottom: weather that comes from the high side
## of the land is on the right.
const SPLIT := {high = [0.66, 0.58], low = [0.42, 0.34]}

## Large ones have words, heights and more detail.
var large := false
## The day: see `Weather.at`, with the `base` of its cumulus, and `threat` from 0 to 2, see `GliderFlight.threat`.
var day := {}
var land := {}
var _second: SkySection
var _dice := 1


func _init(is_large := false, corners := Vector4(Look.CORNER, Look.CORNER, 0, 0)) -> void:
	large = is_large
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	Look.rounded(self, corners)
	resized.connect(_cut)


## Shows a day as it starts, and what it becomes later beside it, if anything. Or `only` one of them.
func show_day(weather: Weather, flight: GliderFlight, section: Dictionary, only := -1) -> void:
	land = section
	day = _numbers(weather, flight, 0 if only < 0 else only)
	var later: bool = only < 0 and not weather.later.is_empty() and weather.real_day.is_empty()
	if later and _second == null:
		_second = SkySection.new(large, (material as ShaderMaterial).get_shader_parameter("corners"))
		_second.set_anchors_preset(Control.PRESET_FULL_RECT)
		add_child(_second)
	if _second:
		_second.visible = later
	if later:
		_second.land = section
		# One sun for both.
		_second.day = _numbers(weather, flight, 1).merged({sun = day.sun}, true)
		_second.queue_redraw()
	_cut()
	queue_redraw()


## The day's numbers, with its clouds, and with the hour that its `sun` shows.
static func _numbers(weather: Weather, flight: GliderFlight, part: int) -> Dictionary:
	var numbers := weather.at(part > 0)
	return numbers.merged({base = flight.cloud_base(numbers), threat = flight.threat(numbers), sun = weather.by_the_sun(numbers.hour)})


## Cuts the second drawing along the line where the weather changes.
func _cut() -> void:
	if _second == null or not _second.visible:
		return
	var from_high := _from_high(_second.day)
	var ends: Array = SPLIT.high if from_high else SPLIT.low
	var top := Vector2(ends[0] * size.x, 0)
	var foot := Vector2(ends[1] * size.x, size.y)
	var across := (foot - top).orthogonal().normalized() * (-1.0 if from_high else 1.0)
	# `orthogonal` of the way down points to the left or to the right, depending on the engine's axes.
	if (across.x > 0.0) != from_high:
		across = -across
	(_second.material as ShaderMaterial).set_shader_parameter("cut", Vector3(across.x, across.y, -across.dot(top)))


## Whether the wind comes from the high side of the land.
func _from_high(of_day: Dictionary) -> bool:
	return cos(deg_to_rad(of_day.wind_from - land.bearing)) > 0.0


func _draw() -> void:
	if day.is_empty() or land.is_empty() or size.x < 10.0:
		return
	# The same day always looks the same.
	_dice = 7 + int(day.mixed_to) + int(day.temperature) * 31 + int(day.wind_from)
	var grey := maxf(maxf(0.75 if day.low > 0.4 else 0.0, 0.9 if day.rain > 0.0 else 0.0), 0.35 if day.threat >= 2 else 0.0)
	_draw_air(grey)
	_draw_high_clouds()
	_draw_waves(grey)
	var fog: bool = day.base < minf(day.station + Weather.DAMP, day.mixed_to)
	if not fog and day.rain <= 0.0:
		_draw_thermals(grey)
	if day.low > 0.3:
		_draw_sheet()
	if day.rain > 0.0:
		_draw_rain()
	if fog:
		_draw_fog()
	if _is_breezy():
		_draw_breeze()
	_draw_land(grey)
	if large:
		_draw_slopes()
		_draw_words()


# --- Where things are -------------------------------------------------------------------------------------------------

func _y(height: float) -> float:
	var part: float = PART[int(large)]
	if height <= LOW:
		return size.y * (1.0 - height / LOW * part)
	return size.y * (1.0 - part - (height - LOW) / (TOP - LOW) * (1.0 - part))


func _ground(x: float) -> float:
	var known: PackedFloat32Array = land.heights
	return known[clampi(roundi(x / size.x * (known.size() - 1)), 0, known.size() - 1)]


## Thickness of lines.
func _unit() -> float:
	return size.y / (467.0 if large else 125.0)


## The same numbers for the same day, from 0 to 1.
func _roll() -> float:
	_dice = (_dice * 16807 + 11) % 2147483647
	return _dice / 2147483647.0


static func _quadratic(a: Vector2, b: Vector2, c: Vector2, count := 12) -> PackedVector2Array:
	var made := PackedVector2Array()
	for i in count + 1:
		var t := float(i) / count
		made.append(a.lerp(b, t).lerp(b.lerp(c, t), t))
	return made


static func _cubic(a: Vector2, b: Vector2, c: Vector2, d: Vector2, count := 14) -> PackedVector2Array:
	var made := PackedVector2Array()
	for i in count + 1:
		made.append(a.bezier_interpolate(b, c, d, float(i) / count))
	return made


## Fills everything between two lines with as many points each.
func _between(first: PackedVector2Array, second: PackedVector2Array, tint: Callable) -> void:
	var points := PackedVector2Array()
	var colors := PackedColorArray()
	var indices := PackedInt32Array()
	for i in first.size():
		points.append_array([first[i], second[i]])
		colors.append_array([tint.call(first[i]), tint.call(second[i])])
		if i > 0:
			indices.append_array([2 * i - 2, 2 * i - 1, 2 * i, 2 * i - 1, 2 * i + 1, 2 * i])
	RenderingServer.canvas_item_add_triangle_array(get_canvas_item(), indices, points, colors)


## Fills a closed line around a point that sees all of it, with smooth edges.
func _around(middle: Vector2, line: PackedVector2Array, tint: Callable) -> void:
	var points := PackedVector2Array([middle])
	points.append_array(line)
	var colors := PackedColorArray()
	for p in points:
		colors.append(tint.call(p))
	var indices := PackedInt32Array()
	for i in range(1, points.size()):
		indices.append_array([0, i, i % line.size() + 1])
	RenderingServer.canvas_item_add_triangle_array(get_canvas_item(), indices, points, colors)
	points.remove_at(0)
	colors.remove_at(0)
	points.append(line[0])
	colors.append(colors[0])
	draw_polyline_colors(points, colors, 1.4, true)


func _oval(middle: Vector2, radius: Vector2, color: Color) -> void:
	var line := PackedVector2Array()
	for i in 24:
		line.append(middle + Vector2.from_angle(TAU * i / 24.0) * radius)
	_around(middle, line, func(_p: Vector2) -> Color: return color)


## From one colour at a height of the picture to another one further down.
static func _fade(from: Color, to: Color, top: float, foot: float) -> Callable:
	return func(p: Vector2) -> Color: return from.lerp(to, clampf((p.y - top) / maxf(foot - top, 0.01), 0.0, 1.0))


# --- What is drawn ----------------------------------------------------------------------------------------------------

func _draw_air(grey: float) -> void:
	var part := "evening_" if day.sun >= 17.0 else "morning_" if day.sun < 9.0 else ""
	var high: Color = Look.SKY[part + "high"].lerp(Look.SKY.grey_high, grey)
	var low: Color = Look.SKY[part + "low"].lerp(Look.SKY.grey_low, grey)
	var all := PackedVector2Array([Vector2.ZERO, Vector2(size.x, 0), size, Vector2(0, size.y)])
	draw_polygon(all, [high, high, low, low])
	if grey < 0.7:
		# About where it stands at that hour.
		var angle: float = (day.sun - 6.2) / 12.6 * PI
		var sun := Vector2(size.x * (0.5 - 0.46 * cos(angle)), size.y * (0.62 - 0.54 * sin(angle)))
		draw_circle(sun, size.y * 0.10, Look.SKY.glow, true, -1.0, true)
		draw_circle(sun, size.y * 0.036, Look.SKY.sun, true, -1.0, true)
	# Haze, up to where the thermals stop.
	var clear := minf(day.visibility, 110.0) / 110.0
	draw_rect(Rect2(0, _y(day.mixed_to), size.x, size.y), Color(Look.SKY.haze, 0.05 + 0.16 * (1.0 - clear)))


## Streaks of ice, and below them fields of small puffs or a grey veil.
func _draw_high_clouds() -> void:
	var unit := _unit()
	for i in int((46 if large else 16) * day.high * (1.6 if day.high > 0.9 else 1.1)):
		var from := Vector2(size.x * (_roll() * 1.1 - 0.05), _y(9000.0 + 1400.0 * _roll()))
		var wide := size.x * (0.05 + 0.09 * _roll())
		var streak := _quadratic(from, from + Vector2(wide * 0.5, -0.025 * size.y), from + Vector2(wide, -0.012 * size.y * _roll()))
		draw_polyline(streak, Color(1, 1, 1, 0.35 + 0.35 * _roll()), (1.0 + 1.6 * _roll()) * unit, true)
	var veil: bool = day.middle > 0.9
	for i in int((70 if large else 22) * minf(day.middle * 2.2, 1.0)):
		var at := Vector2(size.x * (_roll() if veil else 0.15 + 0.7 * _roll()), _y(4800.0 + 350.0 * _roll()))
		_oval(at, Vector2((26.0 if veil else 9.0) * unit * (1.0 + _roll()), (6.0 if veil else 2.6) * unit), Color(Look.SKY.veil if veil else Color.WHITE, 0.72))


func _has_waves() -> bool:
	return day.wind_speed >= 30.0 and day.wind_aloft >= 0.9 * day.wind_speed


## Behind the hills, seen with the wind: smooth lines, lens clouds on their crests, and rotors below.
func _draw_waves(grey: float) -> void:
	if not _has_waves():
		return
	var unit := _unit()
	# The hills that make them stand on the high side of the land.
	for h: float in ([2300, 2800, 3300, 4300, 6000] if large else [2400, 3300, 5500]):
		var line := PackedVector2Array()
		for i in 121:
			var x := size.x * i / 120.0
			var strong := 0.0
			if x < size.x * 0.80:
				strong = size.y * 0.032 * exp(-pow(h - 2800.0, 2.0) / 9e6) * minf(1.0, (size.x * 0.80 - x) / (size.x * 0.12))
			line.append(Vector2(x, _y(h) + strong * sin(x / size.x * TAU * 7.0)))
		draw_polyline(line, Color(1, 1, 1, 0.45), 1.2 * unit, true)
	if day.moist_at > 0.0:
		for k in range(int(large), 5 if large else 4):
			var at := Vector2(size.x * (0.203 + 0.1429 * k), _y(day.moist_at + 450.0) - size.y * 0.01)
			var wide := size.x * 0.05
			var over := _quadratic(at - Vector2(wide, 0), at - Vector2(0, size.y * 0.075), at + Vector2(wide, 0))
			var under := _quadratic(at - Vector2(wide, 0), at + Vector2(0, size.y * 0.012), at + Vector2(wide, 0))
			_between(over, under, _fade(Look.SKY.cloud, Look.SKY.below.lerp(Look.SKY.grey_below, grey), at.y - size.y * 0.04, at.y))
			draw_polyline(over, Color.WHITE, 1.2, true)
	if day.mixed_to - day.station <= Weather.ROTORS_BELOW and day.wind_aloft >= 1.5 * day.wind_speed:
		for k in 3:
			var at := Vector2(size.x * (0.27 + 0.143 * k), _y(day.station + 970.0) - size.y * 0.02)
			var round_it := size.y * 0.030
			draw_arc(at, round_it, -PI, 0.75 * PI, 24, Color(1, 1, 1, 0.85), 1.6 * unit, true)
			var tip := at + Vector2.from_angle(0.75 * PI) * round_it
			draw_polyline([tip + Vector2(round_it * 0.10, round_it * 0.75), tip, tip + Vector2(round_it * 0.75, round_it * 0.05)], Color(1, 1, 1, 0.85), 1.6 * unit, true)


func _draw_thermals(grey: float) -> void:
	var dry: bool = day.base >= day.mixed_to
	var count := 9 if large else 5
	# Air that comes from the sea holds them down.
	# On a large one, the arrows of the wind stand at the left.
	var from: float = 0.44 if _is_breezy() else maxf(land.sea + 0.05, 0.20 if large else 0.12)
	var weak: float = (0.4 if day.sun > 17.0 else 1.0) * (0.5 if day.low > 0.4 else 1.0)
	for i in count:
		var x: float = size.x * (from + (0.98 - from) * (i + 0.25 + 0.5 * _roll()) / count)
		var foot := _ground(x)
		var base: float = day.base + maxf(0.0, day.mixed_to - day.base) * 0.5 * _roll() + (150.0 if foot > 700.0 else 0.0)
		var top: float = day.mixed_to * (0.9 + 0.1 * _roll()) if dry else base
		var wide := size.x * 0.0105
		if top > foot + 150.0:
			var left := _quadratic(Vector2(x - wide * 0.6, _y(foot)), Vector2(x - wide * 0.5, _y((foot + top) / 2.0)), Vector2(x - wide, _y(top)))
			var right := _quadratic(Vector2(x + wide * 0.6, _y(foot)), Vector2(x + wide * 0.5, _y((foot + top) / 2.0)), Vector2(x + wide, _y(top)))
			_between(left, right, _fade(Color(1, 1, 1, 0.36 * weak), Color(1, 1, 1, 0.0), _y(top), _y(foot)))
		if dry:
			continue
		var tall: bool = day.threat >= 2 and i == count / 2
		var half := size.x * (0.05 if tall else 0.030 if large else 0.036) * (0.8 + 0.6 * _roll())
		var at := Vector2(x, _y(base))
		if tall:
			_draw_storm(at, half, foot, grey)
		else:
			var most := maxf(size.y * 0.045, (at.y - _y(maxf(day.mixed_to, base + 160.0))) * 1.05)
			_draw_cumulus(at, half, minf(half * 1.15, most), grey)


## A flat base, and round towers on it.
func _draw_cumulus(at: Vector2, half: float, tall: float, grey: float) -> void:
	var bumps := 6 if large else 4
	var line := PackedVector2Array([at - Vector2(half, 0)])
	var before := line[0]
	for k in range(1, bumps + 1):
		var angle := PI * (1.0 - float(k) / bumps)
		var to := at + Vector2(half, 0)
		if k < bumps:
			to = at + Vector2(half * 0.86 * cos(angle) * (0.92 + 0.16 * _roll()), -tall * sin(angle) * (0.82 + 0.36 * _roll()))
		line.append_array(_bow(before, to, before.distance_to(to) * (0.54 + 0.08 * _roll())))
		before = to
	_around(at - Vector2(0, tall * 0.3), line, _fade(Look.SKY.cloud, Look.SKY.below.lerp(Look.SKY.grey_below, grey), at.y - tall, at.y))


## Part of a circle from one point to another, bent to the left of the way there.
static func _bow(from: Vector2, to: Vector2, radius: float) -> PackedVector2Array:
	var half := (to - from) / 2.0
	radius = maxf(radius, half.length() + 0.001)
	var middle := from + half + Vector2(-half.y, half.x).normalized() * sqrt(radius * radius - half.length_squared())
	var first := (from - middle).angle()
	var turn := fposmod((to - middle).angle() - first, TAU)
	var made := PackedVector2Array()
	for i in range(1, 9):
		made.append(middle + Vector2.from_angle(first + turn * i / 8.0) * radius)
	return made


## A cloud that grew to the top of the sky, and its rain.
func _draw_storm(at: Vector2, half: float, foot: float, grey: float) -> void:
	for k in 26:
		var x := at.x - half + k * half / 13.0
		draw_line(Vector2(x, at.y), Vector2(x - size.y * 0.03, _y(foot)), Color(Look.SKY.rain, 0.5), 1.4 * _unit(), true)
	var top := _y(10200.0)
	var h := size.y
	var left := _cubic(at - Vector2(half, 0), at + Vector2(-half * 1.4, -h * 0.2), at + Vector2(-half * 0.7, -h * 0.3), Vector2(at.x - half * 0.8, top + h * 0.09))
	var right := _cubic(at + Vector2(half, 0), at + Vector2(half * 1.4, -h * 0.12), at + Vector2(half * 1.1, -h * 0.25), Vector2(at.x + half * 0.8, top + h * 0.11))
	left.append_array(_cubic(left[-1], Vector2(at.x - half * 2.2, top + h * 0.05), Vector2(at.x - half * 2.4, top), Vector2(at.x - half, top)))
	right.append_array(_cubic(right[-1], Vector2(at.x + half, top + h * 0.06), Vector2(at.x + half * 2.4, top + h * 0.05), Vector2(at.x + half * 2.6, top + h * 0.01)))
	var tint := _fade(Look.SKY.cloud, Look.SKY.below.lerp(Look.SKY.grey_below, grey), top, at.y)
	_between(left, right, tint)
	for edge: PackedVector2Array in [left, right]:
		var colors := PackedColorArray()
		for p in edge:
			colors.append(tint.call(p))
		draw_polyline_colors(edge, colors, 1.4, true)


func _draw_sheet() -> void:
	var base := maxf(day.base, 900.0)
	var x := -0.04
	while x < 1.0:
		if _roll() <= day.low + 0.08:
			_oval(Vector2(size.x * (x + 0.03), _y(base + 130.0) - _roll() * size.y * 0.012), Vector2(size.x * 0.045, size.y * 0.045), Look.SKY.wet_sheet if day.rain > 0.0 else Look.SKY.sheet)
		x += 0.055


func _draw_rain() -> void:
	for i in 90 if large else 34:
		var x := size.x * _roll()
		draw_line(Vector2(x, _y(1500.0)), Vector2(x - size.y * 0.05, _y(200.0)), Color(Look.SKY.rain, 0.45), 1.1 * _unit(), true)


## Fog lies in the valleys. With wind from the sea, low cloud leans on the land.
func _draw_fog() -> void:
	if land.sea > 0.0 and not _from_high(day) and day.wind_speed >= 15.0:
		var top := _quadratic(Vector2(0, _y(600.0)), Vector2(size.x * 0.5, _y(780.0)), Vector2(size.x, _y(640.0)))
		var under := _quadratic(Vector2(0, _y(330.0)), Vector2(size.x * 0.5, _y(380.0)), Vector2(size.x, _y(430.0)))
		_between(top, under, func(_p: Vector2) -> Color: return Color(Look.SKY.sea_fog, 0.93))
		draw_polyline(top, Color(Look.SKY.sea_fog, 0.93), 1.4, true)
	else:
		var top := _y(maxf(land.airfield, day.station) + 250.0)
		draw_rect(Rect2(0, top, size.x, size.y - top), Color(Look.SKY.fog, 0.9))


## Whether cooler air comes inland from the sea: on warm days with hardly any other wind.
func _is_breezy() -> bool:
	return land.sea > 0.0 and day.wind_speed <= 7.5 and day.temperature >= 25.0 and day.sun >= 11.0 and day.sun < 17.0


func _draw_breeze() -> void:
	var far := size.x * 0.40
	var top := _cubic(Vector2(0, _y(560.0)), Vector2(far * 0.6, _y(620.0)), Vector2(far * 0.9, _y(760.0)), Vector2(far, _y(180.0)))
	var foot := PackedVector2Array()
	for p in top:
		foot.append(Vector2(p.x, size.y))
	_between(top, foot, func(_p: Vector2) -> Color: return Color(Look.SKY.breeze, 0.38))


func _draw_land(grey: float) -> void:
	var known: PackedFloat32Array = land.heights
	var line := PackedVector2Array()
	var foot := PackedVector2Array()
	var top := size.y
	for i in known.size():
		var p := Vector2(size.x * i / (known.size() - 1), _y(known[i]))
		line.append(p)
		foot.append(Vector2(p.x, size.y))
		top = minf(top, p.y)
	var high: Color = Look.SKY.land.lerp(Look.SKY.grey_land, grey)
	_between(line, foot, _fade(high, Look.SKY.deep, top, size.y))
	draw_polyline_colors(line, Array(line).map(_fade(high, Look.SKY.deep, top, size.y)), 1.6, true)
	if land.sea > 0.0:
		draw_rect(Rect2(0, _y(0.0) - size.y * 0.012, size.x * land.sea * 0.98, size.y * 0.05), Look.SKY.sea)


## Slopes that face the wind lift.
func _draw_slopes() -> void:
	if day.wind_speed < 25.0:
		return
	var from := 1.0 if _from_high(day) else -1.0
	# The two steepest places that face it, not too close to each other.
	var known: PackedFloat32Array = land.heights
	var found: Array[int] = []
	for again in 2:
		var best := 90.0
		var at := -1
		for i in range(known.size() / 6, known.size() - 14):
			var rises: float = (known[i] - known[i + 8]) * from
			if rises > best and found.all(func(j: int) -> bool: return absi(i - j) > known.size() / 8):
				best = rises
				at = i + 4
		if at >= 0:
			found.append(at)
	for i in found:
		var foot := Vector2(size.x * i / (known.size() - 1), _y(known[i])) + Vector2(from * 0.045, -0.014) * size.y
		var tip := foot + Vector2(-from * 0.042, -0.062) * size.y
		draw_polyline(_quadratic(foot, foot + Vector2(-from * 0.030, -0.012) * size.y, tip), Color.WHITE, 2.4, true)
		draw_polyline([tip + Vector2(-from * 0.011, 0.02) * size.y, tip, tip + Vector2(from * 0.015, 0.015) * size.y], Color.WHITE, 2.4, true)


func _draw_words() -> void:
	var said := func(at: Vector2, words: String, side := HORIZONTAL_ALIGNMENT_LEFT, faint := 1.0) -> void:
		var wide := Look.STRONG.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 15).x
		var x: float = at.x - (wide if side == HORIZONTAL_ALIGNMENT_RIGHT else wide / 2.0 if side == HORIZONTAL_ALIGNMENT_CENTER else 0.0)
		draw_string(Look.STRONG, Vector2(x, at.y), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 15, Color(1, 1, 1, faint))
	for h: int in LINES:
		var y := _y(h)
		draw_line(Vector2(0, y), Vector2(size.x, y), Color(1, 1, 1, 0.20))
		said.call(Vector2(12, y - 5.0 if y > 22.0 else y + 16.0), Words.metres(h) if h == LINES[0] else Words.number(h), HORIZONTAL_ALIGNMENT_LEFT, 0.88)
	var field := Vector2(size.x * 0.5, _y(land.airfield))
	draw_line(field, field - Vector2(0, 48), Look.NEXT, 2.5)
	draw_colored_polygon([field - Vector2(0, 48), field + Vector2(20, -41), field - Vector2(0, 34)], Look.NEXT)
	said.call(field + Vector2(26, -36), Words.say("Your airfield"))
	if land.sea > 0.03:
		said.call(Vector2(13, size.y - 12.0), Words.say("Sea"))
	if land.summit != "":
		said.call(Vector2(size.x - 12.0, size.y - 12.0), land.summit, HORIZONTAL_ALIGNMENT_RIGHT)
	var from := 1.0 if _from_high(day) else -1.0
	for wind: Array in [[1500.0, day.wind_speed], [5000.0, day.wind_aloft]]:
		if wind[1] < 2.5:
			continue
		var at := Vector2(maxf(size.x * 0.15, 90.0), _y(wind[0]))
		var half: float = (22.0 + wind[1] * 0.62) / 2.0
		draw_line(at + Vector2(from * half, 0), at - Vector2(from * half, 0), Color.WHITE, 3.0, true)
		draw_polyline([at + Vector2(-from * (half - 9.0), -7), at - Vector2(from * half, 0), at + Vector2(-from * (half - 9.0), 7)], Color.WHITE, 3.0, true)
		said.call(at - Vector2(0, 13), "%d km/h" % roundi(wind[1]), HORIZONTAL_ALIGNMENT_CENTER)
