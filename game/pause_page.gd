class_name PausePage
extends Page
## The flight stands still.

var story := StoryBar.new(80)
var _watch: Button


func _init() -> void:
	super(Behind.LEFT)


func build() -> void:
	title("Paused")
	var rows := Look.column(10)
	rows.alignment = BoxContainer.ALIGNMENT_CENTER
	rows.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	rows.custom_minimum_size.x = 358
	middle.add_child(rows)
	var on := _line(rows, "Fly on", func() -> void: menu.resumed.emit(), "play", true)
	on.key = "Esc"
	on.custom_minimum_size.y = 63
	on.add_theme_font_size_override("font_size", 23)
	_watch = _line(rows, "Watch this flight", func() -> void: menu.watched.emit(), "eye")
	_line(rows, "Same flight again", func() -> void: menu.restarted.emit(), "rotate-ccw")
	_line(rows, "Another flight", func() -> void: menu.go("flight"), "cloud-sun")
	_line(rows, "Settings", func() -> void: menu.go("settings"), "settings")
	_line(rows, "Controls", func() -> void: menu.go("controls"), "gamepad-2")
	_line(rows, "End the flight", func() -> void: menu.left.emit(), "log-out")
	foot.visible = false
	foot.get_parent().get_parent().add_child(_within(story))


static func _line(parent: Control, words: String, action: Callable, sign_beside: String, is_next := false) -> KeyButton:
	var made: KeyButton = Look.button(parent, words, action, sign_beside, is_next)
	if not is_next:
		made.theme_type_variation = Look.GLASS_BUTTON
		made.custom_minimum_size.y = 52
	made.alignment = HORIZONTAL_ALIGNMENT_LEFT
	made.size_flags_horizontal = Control.SIZE_FILL
	return made


func refresh() -> void:
	_watch.visible = menu.can_watch
	var last := menu.last
	var is_replay := menu.flight.is_replay()
	story.visible = menu.can_watch and not is_replay
	if story.visible:
		story.tell(menu.flight.story_so_far(160), menu.highest, "So far", "%s · %s" % [Plan.short(menu.flown.get("name", last.glider.name)), menu.flown.get("title", "")])


func first() -> Button:
	return Look.first_button(self)
