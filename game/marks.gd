class_name Marks
extends RefCounted
## What is written on a glider: its registration, its last two letters, its type and a small flag. They are drawn once, side by
## side in one picture, which the paint lays on hull, fin and wing, so that they follow every curve.

const FONT: FontFile = preload("res://fonts/BarlowSemiCondensed-SemiBold.ttf")
## As many marks fit on one part: see glider.gdshader.
const MOST := 2
const SIZE := Vector2i(1024, 512)
const MARGIN := 10
## Capital letters, as a part of the height of their strip, in the middle of which they are.
const CAPITALS := 0.655
## Size of the letters in the picture, pixels.
const DRAWN := {letters = 200, registration = 104, type = 78}
## Without those that look like a figure or like another letter.
const ALPHABET := "ABCDEFGHJKLMNPRSTUVWXYZ"
## Makers, whose name is not on the hull.
const MAKERS: Array[String] = ["Schleicher", "Schempp-Hirth", "Rolladen-Schneider", "Glaser-Dirks", "DG", "Glasflügel", "Grob", "Centrair", "LET", "Scheibe", "DFS",
	"Schneider", "Slingsby", "Breguet", "Wassmer", "Siren", "CVT", "Bölkow", "Caproni Vizzola", "Eiri", "Pilatus", "Schweizer", "Windward", "Lange", "Binder", "Jonker"]

## Names that a maker writes in thin slanted letters on one line: each one as strokes, in a cell as high as a capital, and how wide
## it is. Drawn after photographs of such gliders.
const SCRIPT := {
	"D": [1.00, [[-0.26, 0.0, 0.56, 0.0, 0.68, 0.10, 0.68, 0.84, 0.56, 1.0, -0.04, 1.0], [0.16, 1.0, 0.16, 0.0]]],
	"u": [0.76, [[0.10, 0.34, 0.10, 0.0], [0.54, 0.34, 0.54, 0.0]]],
	"o": [0.74, [[0.10, 0.0, 0.10, 0.28, 0.16, 0.34, 0.48, 0.34, 0.54, 0.28, 0.54, 0.0]]],
	"i": [0.50, [[0.10, 0.34, 0.10, 0.0]]],
	"s": [0.66, [[0.48, 0.34, 0.16, 0.34, 0.10, 0.28, 0.10, 0.22, 0.42, 0.15, 0.42, 0.0]]],
	"c": [0.64, [[0.46, 0.34, 0.16, 0.34, 0.10, 0.28, 0.10, 0.0]]],
	" ": [0.36, []],
}
const SLANT := 0.30
## They are this much wider than in the table.
const STRETCH := 1.85
## As the gliders of France have it: invented, so a real one may have the same by chance.
var registration: String
var letters: String
var type: String
var _picture: ImageTexture
## Where each one is in the picture, pixels.
var _at := {}


func _init(id: String, full_name: String, in_script := false) -> void:
	var number := id.md5_text().left(8).hex_to_int()
	for i in 3:
		letters += ALPHABET[number % ALPHABET.length()]
		number /= ALPHABET.length()
	registration = "F-C" + letters
	letters = letters.right(2)
	type = type_of(full_name)
	for letter in type:
		in_script = in_script and letter in SCRIPT
	_draw(in_script)


## "ASW 27" of "Schleicher ASW 27", and without the span that some have after it.
static func type_of(full_name: String) -> String:
	var found := full_name
	for maker in MAKERS:
		found = found.trim_prefix(maker + " ")
	var words := found.split(" ")
	if words.size() > 2 and words[-1] == "m":
		words.resize(words.size() - 2)
	return " ".join(words)


func _draw(in_script: bool) -> void:
	var sheet := Image.create_empty(SIZE.x, SIZE.y, false, Image.FORMAT_RGBA8)
	# White, also where it is clear, so that no dark rim shows from afar.
	sheet.fill(Color(1, 1, 1, 0))
	var right := _write(sheet, "letters", letters, Vector2i(MARGIN, MARGIN))
	_write(sheet, "registration", registration, Vector2i(right + 2 * MARGIN, MARGIN))
	var below := (_at.letters as Rect2i).end.y + 2 * MARGIN
	right = (_write_script if in_script else _write).call(sheet, "type", type, Vector2i(MARGIN, below))
	var flag := Rect2i(right + 2 * MARGIN, below, 126, 84)
	for i in 3:
		sheet.fill_rect(Rect2i(flag.position.x + i * 42, below, 42, 84), [Color(0.0, 0.13, 0.45), Color(0.92, 0.92, 0.92), Color(0.80, 0.05, 0.09)][i])
	_at.flag = flag
	sheet.generate_mipmaps()
	_picture = ImageTexture.create_from_image(sheet)


## Writes a word there. Returns where it ends.
func _write(sheet: Image, kind: String, word: String, at: Vector2i) -> int:
	var server := TextServerManager.get_primary_interface()
	var size: int = DRAWN[kind]
	var line := TextLine.new()
	line.add_string(word, FONT, size)
	var pen := float(at.x)
	var foot := at.y + roundi(size * 0.91)
	for glyph: Dictionary in server.shaped_text_get_glyphs(line.get_rid()):
		var key := Vector2i(glyph.font_size, 0)
		server.font_render_glyph(glyph.font_rid, key, glyph.index)
		var page := server.font_get_glyph_texture_idx(glyph.font_rid, key, glyph.index)
		if page >= 0:
			var from := Rect2i(server.font_get_glyph_uv_rect(glyph.font_rid, key, glyph.index))
			var shape := server.font_get_texture_image(glyph.font_rid, key, page).get_region(from)
			shape.convert(Image.FORMAT_RGBA8)
			var off: Vector2 = server.font_get_glyph_offset(glyph.font_rid, key, glyph.index) + glyph.offset
			sheet.blend_rect(shape, Rect2i(Vector2i.ZERO, from.size), Vector2i(roundi(pen + off.x), foot + roundi(off.y)))
		pen += glyph.advance
	_at[kind] = Rect2i(at, Vector2i(ceili(pen) - at.x, roundi(size * 1.1)))
	return ceili(pen)


## The same in the letters of `SCRIPT`, which stand on a line that joins them.
func _write_script(sheet: Image, kind: String, word: String, at: Vector2i) -> int:
	const CAPITAL := 60.0
	const WIDE := CAPITAL * STRETCH
	const THIN := 2.3
	var tall := CAPITAL / CAPITALS
	var foot := at.y + (tall + CAPITAL) / 2.0
	var pen := at.x + 0.28 * WIDE
	var place := func(from: float, x: float, y: float) -> Vector2: return Vector2(from + (x + SLANT * y) * WIDE, foot - y * CAPITAL)
	var lines: Array[Vector2] = []
	var joined := -1.0
	for letter in word:
		for stroke: Array in SCRIPT[letter][1]:
			for i in range(2, stroke.size(), 2):
				lines.append_array([place.call(pen, stroke[i - 2], stroke[i - 1]), place.call(pen, stroke[i], stroke[i + 1])])
		if letter == " ":
			joined = -1.0
		else:
			if joined >= 0.0:
				lines.append_array([Vector2(joined, foot), Vector2(pen + 0.1 * WIDE, foot)])
			joined = pen
		pen += SCRIPT[letter][0] * WIDE
	for i in range(0, lines.size(), 2):
		var a := lines[i]
		var b := lines[i + 1]
		var way := b - a
		var box := Rect2(a, Vector2.ZERO).expand(b).grow(THIN + 2.0)
		for y in range(floori(box.position.y), ceili(box.end.y)):
			for x in range(floori(box.position.x), ceili(box.end.x)):
				var off := Vector2(x + 0.5, y + 0.5) - a
				var far := (off - way * clampf(off.dot(way) / way.length_squared(), 0.0, 1.0)).length()
				var ink := clampf(THIN + 0.5 - far, 0.0, 1.0)
				if ink > sheet.get_pixel(x, y).a:
					sheet.set_pixel(x, y, Color(1, 1, 1, ink))
	var ends := ceili(pen)
	_at[kind] = Rect2i(at, Vector2i(ends - at.x, roundi(tall)))
	return ends


## How wide it is on the glider if its strip is so high, metres.
func wide(kind: String, high: float) -> float:
	var at: Rect2i = _at[kind]
	return high * at.size.x / at.size.y


## Lays marks on a part. Each is [kind, start, middle, slope, height of the strip, ink], in metres. On hull and fin, `start` is the
## end at the front, aft of the datum, `middle` the height there, and `slope` how much it rises aft. Below a wing, `start` is how
## far out it begins, `middle` how far aft its middle is there, and `slope` how much that moves aft on the way out.
func lay(material: ShaderMaterial, marks: Array, below := false) -> void:
	var places: Array[Vector4] = []
	var parts: Array[Vector4] = []
	var sizes: Array[Vector4] = []
	for mark: Array in marks:
		var at := Rect2(_at[mark[0]])
		places.append(Vector4(mark[1], mark[2], mark[3], mark[4]))
		parts.append(Vector4(at.position.x / SIZE.x, at.position.y / SIZE.y, at.size.x / SIZE.x, at.size.y / SIZE.y))
		var ink: Color = (mark[5] as Color).srgb_to_linear()
		sizes.append(Vector4(ink.r, ink.g, ink.b, wide(mark[0], mark[4])))
	while places.size() < MOST:
		for list: Array[Vector4] in [places, parts, sizes]:
			list.append(Vector4.ZERO)
	material.set_shader_parameter("marks", _picture)
	material.set_shader_parameter("mark_at", places)
	material.set_shader_parameter("mark_part", parts)
	material.set_shader_parameter("mark_ink", sizes)
	material.set_shader_parameter("marks_below", below)
