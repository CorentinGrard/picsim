class_name Page
extends MarginContainer
## A page of the menu: its name at the top, what it is about in the middle, and the ways on at the bottom. What does not
## fit into a small window can be scrolled, so words never shrink for it.

## What lies behind the words: the landscape with its left side or its bottom darkened, or all of it blurred and dark.
enum Behind { LEFT, BOTTOM, COVERED }

const BESIDE := 45
const ABOVE := 37
const BELOW := 33
## Room for the frame of the keyboard, which goes over the edge of what it is around.
const ASIDE := 8
## Below this height, pages leave less room between things, pixels.
const LOW := 760.0

var menu: Menu
var top := Look.line(18)
## Fills the room between the top and the bottom.
var middle := MarginContainer.new()
var foot := Look.line(14)
## Says something beside the way on.
var note := Look.soft("")
var _behind: Control
var _spring := Look.spring()
var _scroll := ScrollContainer.new()


func _init(behind := Behind.COVERED) -> void:
	visible = false
	set_anchors_preset(Control.PRESET_FULL_RECT)
	_behind = Look.cover() if behind == Behind.COVERED else Look.shade(behind == Behind.BOTTOM)
	add_child(_behind)
	var edge := MarginContainer.new()
	for side: Array in [["left", BESIDE], ["right", BESIDE], ["top", ABOVE], ["bottom", BELOW]]:
		edge.add_theme_constant_override("margin_" + side[0], side[1])
	edge.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(edge)
	var rows := Look.column(13)
	edge.add_child(rows)
	rows.add_child(_within(top))
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll.follow_focus = true
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_scroll.custom_minimum_size.y = 260
	rows.add_child(_scroll)
	for side: Array in [["left", ASIDE], ["right", ASIDE], ["top", ASIDE], ["bottom", ASIDE]]:
		middle.add_theme_constant_override("margin_" + side[0], side[1])
	middle.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	middle.size_flags_vertical = Control.SIZE_EXPAND_FILL
	middle.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_scroll.add_child(middle)
	rows.add_child(_within(foot))
	foot.add_child(_spring)
	foot.add_child(note)
	build()


## Scrolls no farther than what the keyboard is on needs, once everything has its place.
func start_at_top() -> void:
	for i in 2:
		await get_tree().process_frame
	_scroll.scroll_vertical = 0
	var held := get_viewport().gui_get_focus_owner()
	if held and middle.is_ancestor_of(held):
		_scroll.ensure_control_visible(held)


static func _within(inside: Control) -> MarginContainer:
	var made := MarginContainer.new()
	made.add_theme_constant_override("margin_left", ASIDE)
	made.add_theme_constant_override("margin_right", ASIDE)
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	made.add_child(inside)
	return made


## Each page puts itself together here.
func build() -> void:
	pass


## Shows what is true now: before the page opens, and when the language changes.
func refresh() -> void:
	pass


## The language has changed.
func reword() -> void:
	refresh()


## Where the keyboard starts, if not on a button marked for it.
func first() -> Button:
	return null


## The page is left. Returns false to stay on it.
func leave() -> bool:
	return true


## The name of the page, with soft words after it. Returns both labels.
func title(words: String, more := "") -> Array[Label]:
	var made: Array[Label] = [Look.label(words, Look.TITLE), Look.soft(more)]
	for part in made:
		part.size_flags_vertical = Control.SIZE_SHRINK_END
		top.add_child(part)
	made[1].text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	made[1].size_flags_horizontal = Control.SIZE_EXPAND_FILL
	made[1].add_theme_font_size_override("font_size", 20)
	# On the same line of writing.
	made[1].add_theme_constant_override("line_spacing", 0)
	made[1].custom_minimum_size.y = 34
	return made


## A button at the bottom left.
func other(words: String, action: Callable, sign_beside := "", key := "") -> Button:
	var made := Look.button(foot, words, action, sign_beside, false, key)
	made.theme_type_variation = Look.GLASS_BUTTON
	made.custom_minimum_size.y = 54
	foot.move_child(made, _spring.get_index())
	return made


## The way back.
func back(words := "Back") -> Button:
	return other(words, func() -> void: menu.back(), "arrow-left", "Esc")


## The one next step, at the bottom right.
func next(words: String, action: Callable, sign_beside := "") -> Button:
	var made := Look.button(foot, words, action, sign_beside, true, "Enter")
	made.custom_minimum_size.y = 54
	return made


## What Escape does here instead of going back. Returns false if nothing.
func escape() -> bool:
	return false


## Enter does the next step wherever nothing else takes it.
func go_on() -> bool:
	for made: Button in find_children("*", "Button", true, false):
		if made.theme_type_variation == Look.NEXT_BUTTON and made.is_visible_in_tree() and not made.disabled:
			made.pressed.emit()
			return true
	return false


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and menu and is_visible_in_tree():
		reword()
