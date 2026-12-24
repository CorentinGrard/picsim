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


## Numbers as they are written in this language.
static func decimals(text: String) -> String:
	if TranslationServer.get_locale().begins_with("en"):
		return text
	var point := RegEx.create_from_string("(\\d)\\.(\\d)")
	return point.sub(text, "$1,$2", true)
