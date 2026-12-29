class_name CreditsPage
extends Page
## Whose work this is made of.

var words := Look.text("")


func build() -> void:
	title("Credits")
	var frame := PanelContainer.new()
	middle.add_child(frame)
	Look.rows(frame, 28, 0).add_child(words)
	Look.start_at(back())
