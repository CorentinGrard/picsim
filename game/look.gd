class_name Look
## How everything looks that is not the landscape: colours, letters, icons, spacing, and the pieces that pages are made
## of. Pages have no colour, letters or size of their own. See question 47 of docs/open-questions.md.
##
## Sizes are for a window 900 pixels high. They grow with it (see word_size.gd).

# The colours that handles have in a real glider (CS 22.780), with one meaning everywhere. A word or an icon always says
# the same.
## Of the cable release: the one next step on a page, and the frame around what the keyboard is on.
const NEXT := Color("ffd21f")
## Of the airbrakes: also the second of two things that are compared.
const BLUE := Color("62b4f2")
## Of the trim: also what went well.
const GREEN := Color("63d28c")
## Of the emergency release of the canopy: danger, limits and removing something. Nothing else.
const RED := Color("ff6b57")
## Of the canopy: words, and what is chosen.
const INK := Color.WHITE

const SOFT := Color(1, 1, 1, 0.76)
const FAINT := Color(1, 1, 1, 0.60)
## Words on what is yellow or white.
const DARK := Color("191f21")
## Panels over the landscape, and those over other panels: questions and lists that open.
const GLASS := Color(0.086, 0.106, 0.114, 0.80)
const QUESTION := Color(0.137, 0.165, 0.176)
## What lies on a panel, the same under the mouse, the part of a bar that is not filled, and thin lines.
const LIFT := Color(1, 1, 1, 0.09)
const OVER := Color(1, 1, 1, 0.18)
const EMPTY := Color(1, 1, 1, 0.20)
const LINE := Color(1, 1, 1, 0.16)
## Darkens the side of the landscape where words stand.
const SHADE := Color(0.055, 0.078, 0.086, 0.86)
## What covers the landscape on pages that need all of the room, and how much of it: it stays there, blurred.
const COVER := Color(0.075, 0.098, 0.110, 0.56)

## Kinds of words, each with its height. Ordinary ones have no name.
const TITLE := &"Title"
const HEADING := &"Heading"
const PART := &"Part"
const FIGURES := &"Figures"
const SMALL := &"Small"
## Large figures that are read at a glance, and the words of the first page.
const BIG := &"Big"
const FRONT := &"Front"
const STRONG_WORDS := &"Strong"
const FRONT_FIGURES := &"FrontFigures"
const HEIGHTS := {TITLE: 48, HEADING: 30, PART: 22, FIGURES: ORDINARY, SMALL: 17, BIG: 32, FRONT: 64, STRONG_WORDS: 19, FRONT_FIGURES: 38}
const ORDINARY := 18
const ICON := 20

## Kinds of buttons besides ordinary ones: the next step, what removes something, one without a background, and one in a
## row of others.
const NEXT_BUTTON := &"NextButton"
const DANGER_BUTTON := &"DangerButton"
const BARE_BUTTON := &"BareButton"
const SMALL_BUTTON := &"SmallButton"
## Those in a column that open one part of a page.
const TAB_BUTTON := &"TabButton"
## The chosen one in a column.
const WHITE_BUTTON := &"WhiteButton"
## Dark glass, on the landscape itself or on a page that covers it.
const GLASS_BUTTON := &"GlassButton"
## Round ones that choose among kinds, and the same once chosen.
const CHIP := &"Chip"
const CHOSEN_CHIP := &"ChosenChip"
## Large pieces with a picture, and the same once chosen.
const CARD := &"Card"
const CHOSEN_CARD := &"ChosenCard"

const ROUND := 8
## Corners of panels and cards.
const CORNER := 12

# Pictures that are drawn: the sky and the land in a section, and the map.
const SKY := {
	high = Color("2f6fb3"), low = Color("a9cbe4"), grey_high = Color("7d8a94"), grey_low = Color("b9c0c4"), evening_high = Color("3f6fa0"), evening_low = Color("f0c987"),
	morning_high = Color("5c8fbd"), morning_low = Color("e6dccb"), sun = Color("fff3c4"), glow = Color(1.0, 0.965, 0.847, 0.22), haze = Color.WHITE,
	cloud = Color.WHITE, below = Color("c3ced8"), grey_below = Color("8f999f"), sheet = Color("a3acb2"), wet_sheet = Color("828c93"), veil = Color("a9b2b8"),
	rain = Color("4f5d67"), fog = Color("eef0ef"), sea_fog = Color("e9ecec"), breeze = Color("7fb6d6"), land = Color("5d7355"), grey_land = Color("6d7470"), deep = Color("2c3a33"), sea = Color("2f6f97")}
## Heights above the sea, metres, with the colour of the land there.
const LAND := {0.0: Color("dfe3cf"), 150.0: Color("e6e3c8"), 400.0: Color("ddcfa9"), 800.0: Color("c9ae86"), 1500.0: Color("b08f73")}
const MAP := {sea = Color("9cc3d8"), ink = Color("182024"), paper = Color("f6f5f0"), soft = Color("3d3324"), way = Color("d6402c"), elsewhere = Color("e3e1d8"), coast = Color("6f93a5"), border = Color("a59f91")}
## Behind the picture of a glider on a card.
const AIR := [Color("7fa7cc"), Color("cfdfe9")]
const ROUNDED: Shader = preload("res://rounded.gdshader")
const RELIEF: Shader = preload("res://relief.gdshader")
const PLAIN: FontFile = preload("res://fonts/Barlow-Medium.ttf")
const STRONG: FontFile = preload("res://fonts/Barlow-SemiBold.ttf")
const NARROW: FontFile = preload("res://fonts/BarlowSemiCondensed-SemiBold.ttf")
const BLUR: Shader = preload("res://glass.gdshader")


# --- Pieces ---------------------------------------------------------------------------------------------------------

## `kind` is one of those above, or nothing for ordinary words.
static func label(words: String, kind := &"") -> Label:
	var made := Label.new()
	made.text = words
	made.theme_type_variation = kind
	return made


## Words that go on in the next line.
static func text(words: String) -> Label:
	var made := label(words)
	made.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return made


## One of the files in the folder `icons`. It takes the colour of the words beside it. For a `size` above the usual one, it
## is drawn again, so that it stays sharp.
static func icon(name_of_file: String, size := 0.0) -> Texture2D:
	var made: DPITexture = load("res://icons/%s.svg" % name_of_file)
	if size > 24.0:
		made = made.duplicate()
		made.base_scale = size / 24.0
	return made


## The one that is `next` is yellow, and the keyboard is on it when the page opens. `key` is one that does the same, drawn
## beside the words.
static func button(parent: Control, words: String, action: Callable, sign_beside := "", next := false, key := "") -> Button:
	var made := KeyButton.new()
	made.key = key
	made.text = words
	made.custom_minimum_size.y = 48
	# As wide as its words: in a wider one, the engine would leave the icon at the edge.
	made.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	if sign_beside != "":
		made.icon = icon(sign_beside)
	if next:
		made.theme_type_variation = NEXT_BUTTON
		start_at(made)
	made.pressed.connect(action)
	parent.add_child(made)
	return made


## Other words, less important than those beside them.
static func soft(words: String, kind := &"") -> Label:
	var made := label(words, kind)
	made.modulate = SOFT
	return made


## The same, on lines as long as there is room.
static func soft_text(words: String, kind := &"") -> Label:
	var made := soft(words, kind)
	made.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return made


static func picture(sign_shown: String, size: float) -> TextureRect:
	var made := TextureRect.new()
	made.texture = icon(sign_shown, size)
	made.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	made.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	made.custom_minimum_size = Vector2(size, size)
	made.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return made


static func column(separation: int) -> VBoxContainer:
	var made := VBoxContainer.new()
	made.add_theme_constant_override("separation", separation)
	return made


static func line(separation: int) -> HBoxContainer:
	var made := HBoxContainer.new()
	made.add_theme_constant_override("separation", separation)
	return made


## Takes the room that is left.
static func spring() -> Control:
	var made := Control.new()
	made.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	made.size_flags_vertical = Control.SIZE_EXPAND_FILL
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return made


static func rule() -> ColorRect:
	var made := ColorRect.new()
	made.color = LINE
	made.custom_minimum_size.y = 1
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return made


## A large figure with what it is below.
static func figure(under: String, kind := BIG) -> Array[Label]:
	var made: Array[Label] = [label("", kind), soft(under, SMALL)]
	return made


## One of a few choices, side by side: the chosen one is white. `options` hold words and a value each.
static func choices(parent: Control, options: Array, now: Variant, action: Callable) -> Choices:
	var made := Choices.new()
	parent.add_child(made)
	made.offer(options, now, action)
	return made


## Rounds the corners of what a piece draws. Tell it the size with `fit_round`.
static func rounded(piece: Control, corners: Vector4, shader := ROUNDED) -> ShaderMaterial:
	var made := ShaderMaterial.new()
	made.shader = shader
	made.set_shader_parameter("corners", corners)
	piece.material = made
	piece.resized.connect(func() -> void: made.set_shader_parameter("room", piece.size))
	return made


## The keyboard is on this button when its page opens, unless another comes before it.
static func start_at(made: Button) -> void:
	made.set_meta("first", true)


## The button of a page where the keyboard starts, or none.
static func first_button(page: Control) -> Button:
	for made: Button in page.find_children("*", "Button", true, false):
		if made.has_meta("first") and not made.disabled and made.is_visible_in_tree():
			return made
	return null


## Things one below the other in a panel.
static func rows(frame: PanelContainer, margin: int, separation: int) -> VBoxContainer:
	var space := around(margin, margin)
	frame.add_child(space)
	var made := VBoxContainer.new()
	made.add_theme_constant_override("separation", separation)
	space.add_child(made)
	return made


static func around(beside: int, above: int) -> MarginContainer:
	var space := MarginContainer.new()
	for side in ["left", "right"]:
		space.add_theme_constant_override("margin_" + side, beside)
	for side in ["top", "bottom"]:
		space.add_theme_constant_override("margin_" + side, above)
	return space


## Lets something reach over its edge, for what must have room around it but stand in line with the rest.
static func outwards(inside: Control, beside: int, above := 0) -> MarginContainer:
	var made := around(-beside, -above)
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	made.add_child(inside)
	return made


static func gap(height: float) -> Control:
	var made := Control.new()
	made.custom_minimum_size.y = height
	return made


## For what a small window cannot show whole.
static func scrolled(inside: Control) -> Control:
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.custom_minimum_size.y = 440
	# Room for the frame of the keyboard, which would be cut, and beside the bar.
	var space := around(8, 6)
	space.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	inside.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	space.add_child(inside)
	scroll.add_child(space)
	return scroll


## A labelled row, for pages with a list of choices.
static func row(parent: Control, words: String, width := 190.0) -> HBoxContainer:
	var line := HBoxContainer.new()
	line.add_theme_constant_override("separation", 12)
	var what := label(words)
	what.custom_minimum_size.x = width
	line.add_child(what)
	parent.add_child(line)
	return line


## A slider in a labelled row. `shown` turns its value into words.
static func slider(parent: Control, words: String, limits: Array, value: float, shown: Callable, action: Callable, width := 215.0) -> HSlider:
	return slider_in(row(parent, words, width), limits, value, shown, action)


## The slider alone, with what it stands at.
static func slider_in(line: Control, limits: Array, value: float, shown: Callable, action: Callable) -> HSlider:
	var bar := HSlider.new()
	bar.min_value = limits[0]
	bar.max_value = limits[1]
	bar.step = limits[2]
	bar.value = value
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	bar.custom_minimum_size.x = 200
	# The engine draws no frame around a slider.
	bar.draw.connect(func() -> void:
		if bar.has_focus():
			bar.draw_style_box(bar.get_theme_stylebox("focus", "Button"), Rect2(Vector2.ZERO, bar.size)))
	bar.focus_entered.connect(bar.queue_redraw)
	bar.focus_exited.connect(bar.queue_redraw)
	var at := label(shown.call(bar.value), FIGURES)
	at.custom_minimum_size.x = 110
	bar.value_changed.connect(func(v: float) -> void:
		at.text = shown.call(v)
		action.call(v))
	line.add_child(bar)
	line.add_child(at)
	bar.set_meta("label", at)
	bar.set_meta("shown", shown)
	return bar


## The same with its name at the left and what it stands at on the right, both above it.
static func wide_slider(parent: Control, words: String, limits: Array, value: float, shown: Callable, action: Callable) -> HSlider:
	var rows_in := column(4)
	parent.add_child(rows_in)
	var above := line(12)
	rows_in.add_child(above)
	var what := label(words)
	what.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	above.add_child(what)
	var bar := slider_in(rows_in, limits, value, shown, action)
	bar.size_flags_vertical = Control.SIZE_FILL
	var at: Label = bar.get_meta("label")
	at.reparent(above, false)
	at.custom_minimum_size.x = 0
	at.theme_type_variation = PART
	return bar


## A panel that blurs the landscape behind it. This costs time on the graphics card: not for what is seen in flight.
static func glass(frame: PanelContainer) -> PanelContainer:
	var blurred := ShaderMaterial.new()
	blurred.shader = BLUR
	blurred.set_shader_parameter("covers", GLASS.a)
	frame.material = blurred
	frame.set_meta("blurred", blurred)
	return frame


## Whether all glass in there blurs what is behind it. It costs time on the graphics card.
static func blur(root: Node, on: bool) -> void:
	for piece: Control in root.find_children("*", "Control", true, false):
		if piece.has_meta("blurred"):
			piece.material = piece.get_meta("blurred") if on else null
			if piece is ColorRect:
				# Without the blur, only darkness keeps the landscape away from the words.
				piece.color.a = COVER.a if on else 0.84


## Darkens the left side of the picture for the words that stand there, or its bottom.
static func shade(from_below := false) -> TextureRect:
	var fades := Gradient.new()
	fades.offsets = [0.0, 0.16, 0.42] if from_below else [0.0, 0.3, 0.62]
	fades.colors = [SHADE, Color(SHADE, 0.66), Color(SHADE, 0.0)]
	var made := TextureRect.new()
	made.texture = GradientTexture2D.new()
	made.texture.gradient = fades
	if from_below:
		made.texture.fill_from = Vector2(0, 1)
		made.texture.fill_to = Vector2(0, 0)
	made.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	made.set_anchors_preset(Control.PRESET_FULL_RECT)
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return made


## Darkens the top of the picture a little, for a name that stands there alone.
static func shade_above() -> TextureRect:
	var made := shade(true)
	made.texture.fill_from = Vector2(0, 0)
	made.texture.fill_to = Vector2(0, 1)
	made.texture.gradient.offsets = [0.0, 0.13, 0.30]
	made.texture.gradient.colors = [Color(SHADE, 0.62), Color(SHADE, 0.45), Color(SHADE, 0.0)]
	return made


## Covers the whole landscape, which stays there, blurred and dark.
static func cover() -> ColorRect:
	var made := ColorRect.new()
	made.color = COVER
	made.set_anchors_preset(Control.PRESET_FULL_RECT)
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var blurred := ShaderMaterial.new()
	blurred.shader = BLUR
	blurred.set_shader_parameter("covers", COVER.a)
	blurred.set_shader_parameter("blur", 4.6)
	made.material = blurred
	made.set_meta("blurred", blurred)
	return made


static func box(color: Color, corner: int, beside := 0.0, above := 0.0) -> StyleBoxFlat:
	var made := StyleBoxFlat.new()
	made.bg_color = color
	made.set_corner_radius_all(corner)
	made.set_content_margin_all(above)
	made.content_margin_left = beside
	made.content_margin_right = beside
	return made


## Around what the keyboard is on, some pixels `outside` of it, unless it cuts what goes over its edge.
static func frame_of_keyboard(outside := 4.0) -> StyleBoxFlat:
	var made := box(Color.TRANSPARENT, ROUND + int(outside))
	made.draw_center = false
	made.border_color = NEXT
	made.set_border_width_all(3)
	made.set_expand_margin_all(outside)
	return made


# --- What the engine's own pieces look like ---------------------------------------------------------------------------

static func theme() -> Theme:
	var look := Theme.new()
	look.default_font = PLAIN
	look.default_font_size = ORDINARY
	_dress_words(look)
	_dress_buttons(look)
	_dress_switches(look)
	_dress_lists(look)
	_dress_bars(look)
	_dress_windows(look)
	return look


## Figures of one width, so that a number that changes doesn't shake.
static func _even_figures(font: Font) -> Font:
	var even := FontVariation.new()
	even.base_font = font
	even.opentype_features = {TextServerManager.get_primary_interface().name_to_tag("tnum"): 1}
	return even


static func _dress_words(look: Theme) -> void:
	var fonts := {TITLE: NARROW, HEADING: NARROW, PART: NARROW, FIGURES: _even_figures(PLAIN), SMALL: PLAIN, BIG: _even_figures(NARROW), FRONT: NARROW, STRONG_WORDS: STRONG, FRONT_FIGURES: _even_figures(NARROW)}
	for kind: StringName in HEIGHTS:
		look.set_type_variation(kind, "Label")
		look.set_font("font", kind, fonts[kind])
		look.set_font_size("font_size", kind, HEIGHTS[kind])
	# Lines of a large title stand close.
	for kind: StringName in [TITLE, FRONT, HEADING]:
		look.set_constant("line_spacing", kind, -6 if kind == FRONT else -3)


static func _dress_buttons(look: Theme) -> void:
	# Background, the same under the mouse and pressed, and words.
	var kinds := {&"Button": [LIFT, OVER, Color(1, 1, 1, 0.28), INK, 20.0], NEXT_BUTTON: [NEXT, Color("ffe05c"), Color("e6bb0f"), DARK, 32.0],
		DANGER_BUTTON: [RED, Color("ff8a7a"), Color("e5533f"), DARK, 20.0], BARE_BUTTON: [Color.TRANSPARENT, LIFT, OVER, SOFT, 0.0], TAB_BUTTON: [Color.TRANSPARENT, LIFT, OVER, SOFT, 14.0], SMALL_BUTTON: [LIFT, OVER, Color(1, 1, 1, 0.28), INK, 14.0],
		WHITE_BUTTON: [INK, INK, INK, DARK, 14.0], GLASS_BUTTON: [GLASS, Color(0.19, 0.22, 0.23, 0.9), Color(0.27, 0.30, 0.31, 0.95), INK, 20.0], CHIP: [GLASS, Color(0.19, 0.22, 0.23, 0.9), Color(0.27, 0.30, 0.31, 0.95), INK, 15.0], CHOSEN_CHIP: [INK, INK, INK, DARK, 15.0],
		CARD: [GLASS, Color(0.188, 0.220, 0.231, 0.90), Color(0.24, 0.27, 0.28, 0.95), INK, 0.0], CHOSEN_CARD: [Color(0.235, 0.275, 0.290, 0.92), Color(0.27, 0.31, 0.325, 0.94), Color(0.27, 0.31, 0.325, 0.94), INK, 0.0]}
	for kind: StringName in kinds:
		var how: Array = kinds[kind]
		if kind != &"Button":
			look.set_type_variation(kind, "Button")
		var states := {normal = how[0], hover = how[1], pressed = how[2], hover_pressed = how[2], disabled = Color(1, 1, 1, 0.05)}
		var corner := 19 if kind in [CHIP, CHOSEN_CHIP] else CORNER if kind in [CARD, CHOSEN_CARD] else ROUND
		for state: String in states:
			var filled := box(states[state], corner, how[4], 0.0 if corner == CORNER else 6.0)
			if kind == CHOSEN_CARD:
				filled.border_color = INK
				filled.set_border_width_all(3)
				filled.set_expand_margin_all(2.0)
				filled.set_corner_radius_all(corner + 2)
			if kind == BARE_BUTTON:
				# Its words stand in line with what is above them.
				filled.expand_margin_left = 12.0
				filled.expand_margin_right = 12.0
			look.set_stylebox(state, kind, filled)
		var frame := frame_of_keyboard(6.0 if kind == CHOSEN_CARD else 4.0)
		if kind == BARE_BUTTON:
			frame.expand_margin_left = 16.0
			frame.expand_margin_right = 16.0
		frame.set_corner_radius_all(corner + (6 if kind == CHOSEN_CARD else 4))
		look.set_stylebox("focus", kind, frame)
		for part: String in ["font", "icon"]:
			for state: String in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
				# Words have no name for their usual state.
				look.set_color("%s%s_color" % [part, "" if part == "font" and state == "normal" else "_" + state], kind, how[3])
			look.set_color("%s_disabled_color" % part, kind, Color(1, 1, 1, 0.38))
		look.set_font("font", kind, STRONG)
		look.set_constant("icon_max_width", kind, ICON)
		look.set_constant("h_separation", kind, 10)
	look.set_font_size("font_size", NEXT_BUTTON, 21)
	for kind: StringName in [CHIP, CHOSEN_CHIP]:
		look.set_font_size("font_size", kind, HEIGHTS[SMALL])
	# Side by side, on something light already.
	for kind: StringName in [&"Choice", &"ChosenChoice"]:
		var chosen := kind == &"ChosenChoice"
		look.set_type_variation(kind, "Button")
		for state: String in ["normal", "hover", "pressed", "hover_pressed"]:
			look.set_stylebox(state, kind, box(INK if chosen else Color.TRANSPARENT if state == "normal" else LIFT, 6, 15.0, 4.0))
			look.set_color("font%s_color" % ("" if state == "normal" else "_" + state), kind, DARK if chosen else SOFT if state == "normal" else INK)
		look.set_color("font_focus_color", kind, DARK if chosen else INK)
		look.set_stylebox("focus", kind, frame_of_keyboard(2.0))
		look.set_font("font", kind, STRONG)
		look.set_font_size("font_size", kind, HEIGHTS[SMALL])
	look.set_icon("arrow", "OptionButton", icon("chevron-down"))
	look.set_constant("arrow_margin", "OptionButton", 14)
	look.set_constant("modulate_arrow", "OptionButton", 1)


static func _dress_switches(look: Theme) -> void:
	for state: String in ["normal", "hover", "pressed", "hover_pressed", "disabled"]:
		look.set_stylebox(state, "CheckBox", box(Color.TRANSPARENT, 15, 0.0, 4.0))
	var around_it := frame_of_keyboard()
	around_it.set_corner_radius_all(19)
	look.set_stylebox("focus", "CheckBox", around_it)
	# As large as drawn, unlike icons beside words.
	look.set_constant("icon_max_width", "CheckBox", 0)
	for state: String in ["checked", "unchecked"]:
		for more: String in ["", "_disabled"]:
			look.set_icon(state + more, "CheckBox", icon("on" if state == "checked" else "off"))


static func _dress_lists(look: Theme) -> void:
	look.set_stylebox("panel", "ItemList", box(Color(0, 0, 0, 0.22), ROUND, 6.0, 6.0))
	look.set_stylebox("focus", "ItemList", frame_of_keyboard(0.0))
	look.set_stylebox("hovered", "ItemList", box(LIFT, 6))
	for state: String in ["selected", "selected_focus", "hovered_selected", "hovered_selected_focus"]:
		look.set_stylebox(state, "ItemList", box(INK, 6))
	for state: String in ["cursor", "cursor_unfocused"]:
		look.set_stylebox(state, "ItemList", StyleBoxEmpty.new())
	for state: String in ["font_color", "font_hovered_color"]:
		look.set_color(state, "ItemList", INK)
	for state: String in ["font_selected_color", "font_hovered_selected_color"]:
		look.set_color(state, "ItemList", DARK)
	look.set_color("guide_color", "ItemList", Color(1, 1, 1, 0.06))
	look.set_font("font", "ItemList", _even_figures(PLAIN))
	look.set_constant("v_separation", "ItemList", 8)
	look.set_constant("h_separation", "ItemList", 12)

	look.set_stylebox("panel", "TabContainer", box(Color.TRANSPARENT, 0, 0.0, 14.0))
	look.set_stylebox("tabbar_background", "TabContainer", StyleBoxEmpty.new())
	var tabs := {tab_selected = INK, tab_unselected = LIFT, tab_hovered = OVER, tab_disabled = LIFT}
	for state: String in tabs:
		look.set_stylebox(state, "TabContainer", box(tabs[state], ROUND, 22.0, 9.0))
	look.set_stylebox("tab_focus", "TabContainer", frame_of_keyboard(0.0))
	for part: String in ["font", "icon"]:
		look.set_color(part + "_selected_color", "TabContainer", DARK)
		look.set_color(part + "_unselected_color", "TabContainer", SOFT)
		look.set_color(part + "_hovered_color", "TabContainer", INK)
	look.set_font("font", "TabContainer", STRONG)
	look.set_font_size("font_size", "TabContainer", 19)
	look.set_constant("side_margin", "TabContainer", 0)
	look.set_constant("tab_separation", "TabContainer", 6)
	look.set_constant("icon_max_width", "TabContainer", ICON)
	look.set_constant("icon_separation", "TabContainer", 10)

	look.set_stylebox("panel", "PopupMenu", box(QUESTION, ROUND, 6.0, 6.0))
	look.set_stylebox("hover", "PopupMenu", box(OVER, 6))
	look.set_color("font_color", "PopupMenu", INK)
	look.set_color("font_hover_color", "PopupMenu", INK)
	look.set_constant("v_separation", "PopupMenu", 12)
	look.set_constant("item_start_padding", "PopupMenu", 8)
	look.set_constant("item_end_padding", "PopupMenu", 14)
	look.set_constant("icon_max_width", "PopupMenu", ICON)
	for kind: String in ["radio_checked", "checked"]:
		look.set_icon(kind, "PopupMenu", icon("check"))
	for kind: String in ["radio_unchecked", "unchecked"]:
		look.set_icon(kind, "PopupMenu", icon("nothing"))


static func _dress_bars(look: Theme) -> void:
	look.set_stylebox("slider", "HSlider", box(EMPTY, 4, 0.0, 3.5))
	for state: String in ["grabber_area", "grabber_area_highlight"]:
		look.set_stylebox(state, "HSlider", box(INK, 4, 0.0, 3.5))
	for state: String in ["grabber", "grabber_highlight"]:
		look.set_icon(state, "HSlider", icon("knob"))
	look.set_icon("grabber_disabled", "HSlider", icon("knob-off"))
	look.set_stylebox("background", "ProgressBar", box(EMPTY, 8))
	look.set_stylebox("fill", "ProgressBar", box(NEXT, 8))
	for kind: String in ["VScrollBar", "HScrollBar"]:
		look.set_stylebox("scroll", kind, box(Color(1, 1, 1, 0.05), 4, 4.0, 4.0))
		look.set_stylebox("grabber", kind, box(Color(1, 1, 1, 0.30), 4, 4.0, 4.0))
		for state: String in ["grabber_highlight", "grabber_pressed"]:
			look.set_stylebox(state, kind, box(Color(1, 1, 1, 0.55), 4, 4.0, 4.0))


static func _dress_windows(look: Theme) -> void:
	look.set_stylebox("panel", "PanelContainer", box(GLASS, CORNER))

	look.set_stylebox("normal", "LineEdit", box(LIFT, ROUND, 14.0, 9.0))
	look.set_stylebox("read_only", "LineEdit", box(LIFT, ROUND, 14.0, 9.0))
	look.set_stylebox("focus", "LineEdit", frame_of_keyboard(0.0))
	look.set_color("font_color", "LineEdit", INK)
	look.set_color("font_placeholder_color", "LineEdit", FAINT)
	look.set_color("caret_color", "LineEdit", NEXT)
	look.set_color("selection_color", "LineEdit", Color(BLUE, 0.45))
	look.set_icon("clear", "LineEdit", icon("x"))

	# Its title stands above the rest, in the same panel.
	for state: String in ["embedded_border", "embedded_unfocused_border"]:
		var edge := box(QUESTION, 12)
		edge.set_expand_margin_all(8.0)
		edge.expand_margin_top = 56.0
		edge.shadow_color = Color(0, 0, 0, 0.35)
		edge.shadow_size = 18
		look.set_stylebox(state, "Window", edge)
	look.set_font("title_font", "Window", NARROW)
	look.set_font_size("title_font_size", "Window", HEIGHTS[PART])
	look.set_color("title_color", "Window", INK)
	look.set_constant("title_height", "Window", 48)
	look.set_icon("close", "Window", icon("x"))
	look.set_icon("close_pressed", "Window", icon("x"))
	look.set_constant("close_h_offset", "Window", 34)
	look.set_constant("close_v_offset", "Window", 36)
	look.set_stylebox("panel", "AcceptDialog", box(QUESTION, 0, 20.0, 14.0))
	look.set_constant("buttons_separation", "AcceptDialog", 12)
	look.set_constant("buttons_min_height", "AcceptDialog", 46)
	look.set_constant("buttons_min_width", "AcceptDialog", 120)
