class_name Places
## Summits and towns, to name them on maps. Only those that lie on the present terrain are shown.
##
## Where each one is, to about a kilometre, from general knowledge: a summit is then looked for in the relief around, which
## also gives its height.

## `over` is for languages in which the words change after "over".
const KNOWN: Array[Dictionary] = [
	{name = "Pic Saint-Loup", summit = true, at = [43.7775, 3.809], over = {fr = "au-dessus du pic Saint-Loup"}},
	{name = "Mont Aigoual", summit = true, at = [44.121, 3.581], over = {fr = "au-dessus du mont Aigoual"}},
	{name = "Montagne de la Séranne", summit = true, at = [43.885, 3.62], over = {fr = "au-dessus de la Séranne"}},
	{name = "Montpellier", at = [43.611, 3.877]},
	{name = "Nîmes", at = [43.837, 4.360]},
	{name = "Alès", at = [44.125, 4.081], over = {fr = "au-dessus d’Alès"}},
	{name = "Sète", at = [43.402, 3.697]},
	{name = "Ganges", at = [43.934, 3.708]},
	{name = "Lodève", at = [43.732, 3.318]},
	{name = "Clermont-l’Hérault", at = [43.627, 3.432]},
	{name = "Le Vigan", at = [43.990, 3.606], over = {fr = "au-dessus du Vigan"}},
	{name = "Sommières", at = [43.783, 4.090]},
	{name = "Lunel", at = [43.675, 4.136]},
]


## The nearest summit within so many metres. Empty without one.
static func summit_near(latitude: float, longitude: float, most: float) -> Dictionary:
	var found := {}
	for place in KNOWN:
		var away := metres([latitude, longitude], place.at).length()
		if place.has("summit") and away < most:
			most = away
			found = place
	return found


## "over Pic Saint-Loup", in the player's language.
static func over(place: Dictionary) -> String:
	return place.get("over", {}).get(TranslationServer.get_locale().left(2), Words.say("over %s", place.name))


## East and north from one place to another nearby.
static func metres(from: Array, to: Array) -> Vector2:
	return Vector2((to[1] - from[1]) * cos(deg_to_rad(from[0])), to[0] - from[0]) * 111200.0
