class_name WordSize
## How much words, buttons and marks are enlarged, so that they can be read on any screen.

## The pages were drawn for a window this high, in pixels, on a desktop screen of this many dots per inch.
const DRAWN_FOR := 900.0
const DRAWN_AT := 96.0
## Room that must be left while flying, once words are enlarged.
const FLYING := Vector2(1200, 675)
## Room in which nearly all pages show without scrolling.
const WHOLE := Vector2(1360, 765)


## `density` is in dots per inch, `chosen` what the player prefers, and `farther` how much smaller things look
## than on a screen on a desk. `needed` is the room that the page takes before it is enlarged.
static func enlarged(window: Vector2, density: float, chosen: float, farther: float, needed: Vector2) -> float:
	var usual := maxf(window.y / DRAWN_FOR, density / DRAWN_AT)
	var most := minf(window.x / needed.x, window.y / needed.y)
	return maxf(minf(usual * chosen * farther, most), 0.5)


## How much smaller things look on this screen, in inches and metres, than on the usual one.
static func farther(screen: float, distance: float) -> float:
	var usual: float = Settings.USUAL.screen / Settings.USUAL.distance
	return clampf(usual / (screen / distance), 1.0, 2.0)
