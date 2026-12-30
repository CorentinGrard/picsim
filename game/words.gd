class_name Words
## Says things in the player's language. English is written in the code, and `languages/*.po` translate it.
##
## Buttons and labels translate a fixed text by themselves. This is for sentences with numbers in them.
## `tools/words.py` lists what a language still lacks.

## Those with a file, by code, under their own name.
const LANGUAGES := {en = "English", fr = "Français"}


## Uses this language, or that of the computer if it is empty.
static func speak(language: String) -> void:
	if language == "":
		language = OS.get_locale_language()
	TranslationServer.set_locale(language if LANGUAGES.has(language) else "en")


## `context` tells apart things that English calls the same.
static func say(words: String, values: Variant = [], context := "") -> String:
	var said := String(TranslationServer.translate(words, context))
	# Without numbers, a "2.0" is part of a name.
	return said if values is Array and values.is_empty() else decimals(said % values)


## Numbers as they are written in this language. An address such as 192.0.2.1 is no number.
static func decimals(text: String) -> String:
	if TranslationServer.get_locale().begins_with("en"):
		return text
	var point := RegEx.create_from_string("(?<![\\d.])(\\d+)\\.(\\d+)(?!\\d|\\.\\d)")
	return point.sub(text, "$1,$2", true)


## A whole number, with its thousands apart.
static func number(value: float) -> String:
	var whole := str(absi(roundi(value)))
	var parts: Array[String] = []
	while whole.length() > 3:
		parts.push_front(whole.right(3))
		whole = whole.left(-3)
	parts.push_front(whole)
	return ("−" if roundi(value) < 0 else "") + ("," if TranslationServer.get_locale().begins_with("en") else "\u202f").join(parts)


static func metres(value: float) -> String:
	return number(value) + " m"


## Hours as they are read on a clock.
static func clock(hour: float) -> String:
	var minutes := roundi(fposmod(hour, 24.0) * 60.0) % 1440
	return "%02d:%02d" % [minutes / 60, minutes % 60]


## A length of time, seconds.
static func time(seconds: float) -> String:
	return "%d h %02d" % [int(seconds) / 3600, int(seconds) / 60 % 60] if seconds >= 3600.0 else "%d min" % maxi(roundi(seconds / 60.0), 1)
