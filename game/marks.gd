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

## How some makers write their names, drawn after photographs: each letter as strokes, in a cell as high as a capital, and how wide it
## is. `SCRIPT` are the thin slanted letters of Schempp-Hirth, on a line that joins them, `WIDE` the broad ones of Grob.
const SCRIPT := {
	"A": [0.62, [[-0.26, 0.0, 0.02, 0.0, 0.02, 0.90, 0.10, 1.0, 0.36, 1.0, 0.36, 0.0], [0.02, 0.48, 0.36, 0.48]]],
	"C": [0.72, [[0.58, 1.0, 0.18, 1.0, 0.10, 0.88, 0.10, 0.12, 0.18, 0.0, 0.58, 0.0]]],
	"D": [1.00, [[-0.26, 0.0, 0.56, 0.0, 0.68, 0.10, 0.68, 0.84, 0.56, 1.0, -0.04, 1.0], [0.16, 1.0, 0.16, 0.0]]],
	"H": [0.72, [[-0.24, 0.0, 0.06, 0.0, 0.06, 1.0], [0.06, 0.48, 0.44, 0.48], [0.44, 1.0, 0.44, 0.0]]],
	"J": [0.42, [[-0.40, 0.0, 0.10, 0.0, 0.10, 1.0, -0.08, 1.0]]],
	"L": [0.66, [[-0.20, 0.0, 0.50, 0.0], [0.10, 1.0, 0.10, 0.0]]],
	"N": [0.66, [[-0.26, 0.0, 0.02, 0.0, 0.02, 1.0, 0.38, 0.0, 0.38, 1.0]]],
	"V": [0.94, [[-0.36, 1.0, 0.0, 0.0, 0.0, 0.94, 0.06, 1.0, 0.64, 1.0]]],
	"a": [0.72, [[0.12, 0.44, 0.48, 0.44, 0.54, 0.38, 0.54, 0.0], [0.54, 0.24, 0.16, 0.24, 0.10, 0.18, 0.10, 0.0]]],
	"b": [0.72, [[0.10, 0.90, 0.10, 0.0], [0.10, 0.44, 0.46, 0.44, 0.52, 0.38, 0.52, 0.0]]],
	"c": [0.64, [[0.46, 0.44, 0.16, 0.44, 0.10, 0.37, 0.10, 0.0]]],
	"e": [0.66, [[0.44, 0.24, 0.10, 0.24, 0.10, 0.38, 0.16, 0.44, 0.38, 0.44, 0.44, 0.38, 0.44, 0.24], [0.10, 0.24, 0.10, 0.0]]],
	"i": [0.50, [[0.10, 0.44, 0.10, 0.0]]],
	"l": [0.36, [[0.10, 1.0, 0.10, 0.0]]],
	"m": [1.04, [[0.10, 0.0, 0.10, 0.44, 0.78, 0.44, 0.84, 0.38, 0.84, 0.0], [0.47, 0.44, 0.47, 0.0]]],
	"n": [0.74, [[0.10, 0.0, 0.10, 0.44, 0.48, 0.44, 0.54, 0.38, 0.54, 0.0]]],
	"o": [0.74, [[0.10, 0.0, 0.10, 0.37, 0.16, 0.44, 0.48, 0.44, 0.54, 0.37, 0.54, 0.0]]],
	"r": [0.58, [[0.10, 0.0, 0.10, 0.30, 0.20, 0.44, 0.40, 0.44]]],
	"s": [0.66, [[0.48, 0.44, 0.16, 0.44, 0.10, 0.37, 0.10, 0.28, 0.42, 0.20, 0.42, 0.0]]],
	"t": [0.60, [[0.20, 0.74, 0.20, 0.0], [0.04, 0.44, 0.42, 0.44]]],
	"u": [0.76, [[0.10, 0.44, 0.10, 0.0], [0.54, 0.44, 0.54, 0.0]]],
	"2": [0.70, [[0.02, 0.84, 0.08, 1.0, 0.42, 1.0, 0.48, 0.90, 0.48, 0.66, 0.06, 0.0, 0.48, 0.0]]],
	"3": [0.70, [[0.04, 1.0, 0.48, 1.0, 0.48, 0.0, 0.02, 0.0], [0.48, 0.52, 0.16, 0.52]]],
	"-": [0.50, [[0.10, 0.34, 0.38, 0.34]]],
	# The sign of the eta.
	"η": [0.90, [[0.04, 0.72, 0.12, 0.90, 0.20, 0.96, 0.24, 0.86, 0.16, 0.10], [0.22, 0.66, 0.36, 0.90, 0.50, 0.98, 0.60, 0.90, 0.60, 0.74, 0.44, -0.30]]],
	" ": [0.36, []],
}
const WIDE := {
	"A": [0.92, [[0.06, 0.0, 0.06, 0.66, 0.20, 1.0, 0.72, 1.0, 0.72, 0.0], [0.06, 0.42, 0.72, 0.42]]],
	"B": [0.88, [[0.06, 0.0, 0.06, 1.0, 0.60, 1.0, 0.68, 0.9, 0.68, 0.62, 0.60, 0.52, 0.06, 0.52], [0.60, 0.52, 0.70, 0.42, 0.70, 0.1, 0.62, 0.0, 0.06, 0.0]]],
	"C": [0.84, [[0.68, 1.0, 0.16, 1.0, 0.06, 0.88, 0.06, 0.12, 0.16, 0.0, 0.68, 0.0]]],
	"G": [0.90, [[0.70, 1.0, 0.16, 1.0, 0.06, 0.88, 0.06, 0.12, 0.16, 0.0, 0.70, 0.0, 0.70, 0.46, 0.42, 0.46]]],
	"I": [0.30, [[0.08, 1.0, 0.08, 0.0]]],
	"L": [0.74, [[0.06, 1.0, 0.06, 0.0, 0.64, 0.0]]],
	"N": [0.88, [[0.06, 0.0, 0.06, 1.0, 0.68, 0.0, 0.68, 1.0]]],
	"O": [0.90, [[0.16, 0.0, 0.60, 0.0, 0.70, 0.12, 0.70, 0.88, 0.60, 1.0, 0.16, 1.0, 0.06, 0.88, 0.06, 0.12, 0.16, 0.0]]],
	"R": [0.90, [[0.06, 0.0, 0.06, 1.0, 0.62, 1.0, 0.70, 0.9, 0.70, 0.58, 0.62, 0.48, 0.06, 0.48], [0.42, 0.48, 0.74, 0.0]]],
	"S": [0.88, [[0.70, 1.0, 0.14, 1.0, 0.06, 0.90, 0.06, 0.62, 0.14, 0.52, 0.62, 0.52, 0.70, 0.42, 0.70, 0.10, 0.62, 0.0, 0.02, 0.0]]],
	"T": [0.90, [[0.0, 1.0, 0.84, 1.0], [0.42, 1.0, 0.42, 0.0]]],
	"U": [0.88, [[0.06, 1.0, 0.06, 0.12, 0.16, 0.0, 0.58, 0.0, 0.68, 0.12, 0.68, 1.0]]],
	"W": [1.10, [[0.02, 1.0, 0.16, 0.0, 0.48, 1.0, 0.62, 0.0, 0.94, 1.0]]],
	"0": [0.90, [[0.16, 0.0, 0.60, 0.0, 0.70, 0.12, 0.70, 0.88, 0.60, 1.0, 0.16, 1.0, 0.06, 0.88, 0.06, 0.12, 0.16, 0.0]]],
	"1": [0.42, [[0.06, 0.84, 0.20, 1.0, 0.20, 0.0]]],
	"2": [0.88, [[0.04, 1.0, 0.60, 1.0, 0.70, 0.9, 0.70, 0.62, 0.62, 0.52, 0.14, 0.52, 0.06, 0.42, 0.06, 0.0, 0.72, 0.0]]],
	"3": [0.88, [[0.04, 1.0, 0.60, 1.0, 0.70, 0.9, 0.70, 0.0, 0.02, 0.0], [0.70, 0.52, 0.22, 0.52]]],
	"-": [0.56, [[0.06, 0.5, 0.42, 0.5]]],
	" ": [0.46, []],
}
## Those of Glaser-Dirks: the D and the G hang together, and so do the noughts of the DG-800.
const DG := {
	"D": [0.58, [[-0.08, 1.0, 0.36, 1.0, 0.44, 0.90, 0.44, 0.10, 0.36, 0.0, -0.12, 0.0], [0.08, 1.0, 0.08, 0.0]]],
	"G": [0.60, [[0.48, 1.0, 0.16, 1.0, 0.08, 0.90, 0.08, 0.10, 0.16, 0.0, 0.40, 0.0, 0.48, 0.10, 0.48, 0.48, -0.36, 0.48]]],
	"S": [0.56, [[0.48, 1.0, 0.14, 1.0, 0.06, 0.90, 0.06, 0.60, 0.14, 0.50, 0.38, 0.50, 0.46, 0.40, 0.46, 0.10, 0.38, 0.0, 0.02, 0.0]]],
	"0": [0.56, [[0.14, 0.0, 0.38, 0.0, 0.46, 0.10, 0.46, 0.90, 0.38, 1.0, 0.14, 1.0, 0.06, 0.90, 0.06, 0.10, 0.14, 0.0]]],
	# A nought with a bar.
	"O": [0.56, [[0.14, 0.0, 0.38, 0.0, 0.46, 0.10, 0.46, 0.90, 0.38, 1.0, 0.14, 1.0, 0.06, 0.90, 0.06, 0.10, 0.14, 0.0], [-0.02, 0.50, 0.54, 0.50]]],
	"1": [0.34, [[0.06, 0.84, 0.18, 1.0, 0.18, 0.0]]],
	"2": [0.56, [[0.04, 0.88, 0.12, 1.0, 0.38, 1.0, 0.46, 0.90, 0.46, 0.68, 0.04, 0.0, 0.48, 0.0]]],
	"3": [0.56, [[0.04, 1.0, 0.38, 1.0, 0.46, 0.90, 0.46, 0.60, 0.38, 0.50, 0.46, 0.40, 0.46, 0.10, 0.38, 0.0, 0.02, 0.0], [0.38, 0.50, 0.16, 0.50]]],
	"4": [0.56, [[0.32, 1.0, 0.04, 0.30, 0.50, 0.30], [0.38, 0.56, 0.38, 0.0]]],
	"5": [0.56, [[0.48, 1.0, 0.10, 1.0, 0.06, 0.54, 0.38, 0.54, 0.46, 0.44, 0.46, 0.10, 0.38, 0.0, 0.02, 0.0]]],
	"6": [0.56, [[0.44, 1.0, 0.14, 1.0, 0.06, 0.90, 0.06, 0.10, 0.14, 0.0, 0.38, 0.0, 0.46, 0.10, 0.46, 0.42, 0.38, 0.52, 0.06, 0.52]]],
	"7": [0.52, [[0.04, 1.0, 0.46, 1.0, 0.16, 0.0]]],
	"8": [0.56, [[0.14, 0.0, 0.38, 0.0, 0.46, 0.10, 0.46, 0.90, 0.38, 1.0, 0.14, 1.0, 0.06, 0.90, 0.06, 0.10, 0.14, 0.0], [0.06, 0.52, 0.46, 0.52]]],
	"-": [0.40, [[0.08, 0.46, 0.26, 0.46]]],
	" ": [0.30, []],
}
## And of Rolladen-Schneider: as written with a pen, with a long foot below the L.
const LS := {
	"L": [0.56, [[0.22, 0.94, 0.16, 1.0, 0.10, 0.94, 0.06, 0.06, 0.0, 0.0, -0.10, 0.02, -0.12, 0.10], [0.0, 0.0, 0.20, 0.06, 0.34, 0.0, 0.46, 0.02]]],
	"S": [0.58, [[0.48, 0.88, 0.40, 1.0, 0.20, 1.0, 0.10, 0.88, 0.10, 0.68, 0.18, 0.56, 0.34, 0.46, 0.42, 0.34, 0.42, 0.14, 0.32, 0.0, 0.10, 0.0, 0.02, 0.12]]],
	"0": [0.58, [[0.16, 0.0, 0.34, 0.0, 0.46, 0.20, 0.46, 0.80, 0.34, 1.0, 0.18, 1.0, 0.06, 0.80, 0.06, 0.20, 0.16, 0.0]]],
	"1": [0.34, [[0.04, 0.80, 0.18, 1.0, 0.18, 0.0]]],
	"3": [0.58, [[0.06, 0.88, 0.16, 1.0, 0.34, 1.0, 0.46, 0.86, 0.44, 0.64, 0.24, 0.54, 0.46, 0.40, 0.46, 0.14, 0.34, 0.0, 0.14, 0.0, 0.04, 0.12]]],
	"4": [0.58, [[0.30, 1.0, 0.02, 0.30, 0.50, 0.30], [0.36, 0.62, 0.36, 0.0]]],
	"6": [0.58, [[0.42, 1.0, 0.22, 0.84, 0.08, 0.50, 0.08, 0.16, 0.18, 0.0, 0.34, 0.0, 0.44, 0.14, 0.44, 0.34, 0.34, 0.48, 0.20, 0.48, 0.08, 0.34]]],
	"7": [0.52, [[0.04, 1.0, 0.48, 1.0, 0.16, 0.0]]],
	"8": [0.60, [[0.26, 0.54, 0.12, 0.66, 0.12, 0.88, 0.22, 1.0, 0.36, 1.0, 0.46, 0.88, 0.46, 0.66, 0.34, 0.54, 0.22, 0.52, 0.08, 0.36, 0.08, 0.14, 0.18, 0.0, 0.36, 0.0, 0.48, 0.14, 0.48, 0.36, 0.34, 0.54]]],
	"-": [0.40, [[0.08, 0.46, 0.28, 0.46]]],
	"f": [0.40, [[0.34, 0.90, 0.26, 1.0, 0.16, 0.90, 0.10, 0.0], [0.0, 0.56, 0.28, 0.56]]],
	" ": [0.30, []],
}
## The handwriting on Polish, Czech and French gliders, in round strokes that run into each other.
const PEN := {
	"F": [0.60, [[0.24, 0.90, 0.17, 0.45, 0.08, 0.06, -0.04, 0.0, -0.12, 0.08], [-0.10, 0.76, 0.06, 0.94, 0.36, 0.90, 0.62, 0.98], [0.02, 0.48, 0.40, 0.52]]],
	"M": [0.92, [[-0.10, 0.04, 0.04, 0.04, 0.16, 0.50, 0.24, 0.96, 0.34, 0.40, 0.40, 0.10, 0.56, 0.60, 0.72, 0.96, 0.70, 0.50, 0.72, 0.06, 0.84, 0.06]]],
	"e": [0.40, [[0.0, 0.14, 0.20, 0.22, 0.28, 0.36, 0.20, 0.46, 0.08, 0.34, 0.05, 0.14, 0.13, 0.0, 0.26, 0.04, 0.38, 0.16]]],
	"h": [0.50, [[0.0, 0.14, 0.18, 0.60, 0.21, 0.92, 0.13, 0.96, 0.09, 0.60, 0.06, 0.0], [0.07, 0.16, 0.20, 0.44, 0.31, 0.40, 0.29, 0.10, 0.35, 0.0, 0.46, 0.12]]],
	"v": [0.42, [[0.0, 0.40, 0.08, 0.46, 0.12, 0.30, 0.15, 0.0, 0.28, 0.28, 0.33, 0.46, 0.42, 0.42]]],
	"B": [0.60, [[0.14, 0.90, 0.08, 0.45, 0.02, 0.10, -0.08, 0.0, -0.18, 0.06], [-0.14, 0.72, 0.0, 0.94, 0.28, 1.0, 0.46, 0.84, 0.36, 0.60, 0.16, 0.52, 0.40, 0.48, 0.48, 0.26, 0.34, 0.04, 0.10, 0.02]]],
	"S": [0.50, [[0.52, 0.82, 0.44, 0.98, 0.26, 0.96, 0.15, 0.76, 0.26, 0.52, 0.34, 0.26, 0.20, 0.02, -0.06, -0.10, -0.42, -0.26]]],
	"D": [0.74, [[0.24, 0.90, 0.17, 0.45, 0.10, 0.08, 0.02, 0.0, -0.08, 0.04, -0.06, 0.12, 0.08, 0.06, 0.28, 0.0, 0.48, 0.14, 0.60, 0.44, 0.56, 0.78, 0.36, 0.98, 0.12, 0.96, -0.08, 0.80, -0.06, 0.66]]],
	"a": [0.46, [[0.34, 0.38, 0.22, 0.46, 0.08, 0.34, 0.03, 0.14, 0.10, 0.01, 0.22, 0.10, 0.34, 0.38, 0.34, 0.10, 0.39, 0.0, 0.48, 0.14]]],
	"i": [0.30, [[0.0, 0.14, 0.12, 0.46, 0.11, 0.10, 0.16, 0.0, 0.26, 0.10, 0.32, 0.20]]],
	"j": [0.28, [[-0.06, 0.22, 0.14, 0.50, 0.13, 0.10, 0.08, -0.28, -0.04, -0.44, -0.12, -0.36, -0.02, -0.14, 0.14, 0.04], [0.17, 0.80, 0.175, 0.82]]],
	"k": [0.46, [[0.0, 0.14, 0.18, 0.60, 0.21, 0.92, 0.13, 0.96, 0.09, 0.60, 0.06, 0.0], [0.07, 0.22, 0.24, 0.46, 0.33, 0.38, 0.22, 0.26, 0.10, 0.25, 0.22, 0.10, 0.34, 0.0, 0.48, 0.10]]],
	"l": [0.28, [[0.0, 0.14, 0.18, 0.60, 0.22, 0.92, 0.14, 0.98, 0.09, 0.66, 0.08, 0.12, 0.15, 0.0, 0.28, 0.14]]],
	"n": [0.50, [[0.0, 0.14, 0.10, 0.44, 0.09, 0.0, 0.10, 0.18, 0.24, 0.46, 0.33, 0.40, 0.32, 0.10, 0.37, 0.0, 0.46, 0.08, 0.50, 0.16]]],
	"o": [0.40, [[0.28, 0.44, 0.14, 0.44, 0.04, 0.24, 0.08, 0.02, 0.20, 0.02, 0.30, 0.22, 0.28, 0.44, 0.24, 0.38, 0.34, 0.40, 0.42, 0.44]]],
	"p": [0.48, [[-0.50, 0.44, -0.20, 0.47, 0.12, 0.50, 0.10, 0.05, 0.05, -0.38], [0.10, 0.14, 0.20, 0.40, 0.32, 0.46, 0.38, 0.30, 0.32, 0.08, 0.18, 0.02, 0.10, 0.10]]],
	"r": [0.38, [[0.0, 0.40, 0.10, 0.46, 0.12, 0.34, 0.10, 0.0, 0.14, 0.26, 0.24, 0.42, 0.36, 0.42, 0.44, 0.46]]],
	"t": [0.56, [[0.14, 0.92, 0.11, 0.40, 0.11, 0.10, 0.16, 0.0, 0.28, 0.10], [-0.10, 0.60, 0.20, 0.62, 0.66, 0.66]]],
	"u": [0.50, [[0.0, 0.14, 0.10, 0.46, 0.09, 0.10, 0.16, 0.0, 0.26, 0.12, 0.34, 0.46, 0.33, 0.10, 0.38, 0.0, 0.50, 0.14]]],
	"2": [0.56, [[0.06, 0.70, 0.12, 0.92, 0.28, 0.98, 0.40, 0.84, 0.36, 0.56, 0.18, 0.24, 0.02, 0.02, 0.16, 0.08, 0.32, 0.0, 0.46, 0.08]]],
	"-": [0.34, [[0.06, 0.34, 0.24, 0.34]]],
	" ": [0.20, []],
}
## Of each kind: its letters, how much they lean, how much wider they are than in the table, half the width of a stroke as a part of
## a capital, and whether a line joins them. Of round strokes, also how far they stand up, to leave room for what hangs below.
const HANDS := {pen = [PEN, 0.17, 1.0, 0.028, false, 0.20], brush = [PEN, 0.17, 1.05, 0.052, false, 0.20], long = [PEN, 0.17, 1.9, 0.040, false, 0.20], script = [SCRIPT, 0.30, 1.85, 0.050, true], wide = [WIDE, 0.20, 1.45, 0.09, false], dg = [DG, 0.19, 1.50, 0.045, false], ls = [LS, 0.19, 1.40, 0.055, false]}
## As the gliders of France have it: invented, so a real one may have the same by chance.
var registration: String
var letters: String
var type: String
var _picture: ImageTexture
## Where each one is in the picture, pixels.
var _at := {}


## `hand`: how the type is written, one of `HANDS`, or else in the letters of the registration. `words`: what is written, if it is not
## the type.
func _init(id: String, full_name: String, hand := "", words := "") -> void:
	var number := id.md5_text().left(8).hex_to_int()
	for i in 3:
		letters += ALPHABET[number % ALPHABET.length()]
		number /= ALPHABET.length()
	registration = "F-C" + letters
	letters = letters.right(2)
	type = words if words else type_of(full_name)
	_draw(HANDS.get(hand.get_slice("+", 0), []))


## "ASW 27" of "Schleicher ASW 27", and without the span that some have after it.
static func type_of(full_name: String) -> String:
	var found := full_name
	for maker in MAKERS:
		found = found.trim_prefix(maker + " ")
	var words := found.split(" ")
	if words.size() > 2 and words[-1] == "m":
		words.resize(words.size() - 2)
	return " ".join(words)


func _draw(hand: Array) -> void:
	var sheet := Image.create_empty(SIZE.x, SIZE.y, false, Image.FORMAT_RGBA8)
	# White, also where it is clear, so that no dark rim shows from afar.
	sheet.fill(Color(1, 1, 1, 0))
	var right := _write(sheet, "letters", letters, Vector2i(MARGIN, MARGIN))
	_write(sheet, "registration", registration, Vector2i(right + 2 * MARGIN, MARGIN))
	var below := (_at.letters as Rect2i).end.y + 2 * MARGIN
	right = _write_by_hand(sheet, "type", type, Vector2i(MARGIN, below), hand) if hand else _write(sheet, "type", type, Vector2i(MARGIN, below))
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


## The same in the strokes of a maker. Small letters of a kind that only has capitals are smaller ones.
func _write_by_hand(sheet: Image, kind: String, word: String, at: Vector2i, hand: Array) -> int:
	const CAPITAL := 60.0
	var table: Dictionary = hand[0]
	var wide_as: float = CAPITAL * hand[2]
	var thin: float = CAPITAL * hand[3]
	var tall := CAPITAL / CAPITALS
	var round_strokes := hand.size() > 5
	var raised: float = CAPITAL * hand[5] if round_strokes else 0.0
	var foot := at.y + (tall + CAPITAL) / 2.0 - raised
	var pen := at.x + 0.28 * wide_as
	var place := func(from: float, x: float, y: float) -> Vector2: return Vector2(from + (x + hand[1] * y / hand[2] * 1.85) * wide_as, foot - y * CAPITAL)
	# Some letters begin with a stroke that reaches back.
	for stroke: Array in table.get(word.left(1), [0.0, []])[1]:
		for i in range(0, stroke.size(), 2):
			pen += maxf(at.x + thin + 2.0 - (place.call(pen, stroke[i], stroke[i + 1]) as Vector2).x, 0.0)
	var lines: Array[Vector2] = []
	var joined := -1.0
	for letter in word:
		var size := 1.0
		if letter not in table:
			size = 0.62
			letter = letter.to_upper()
		for stroke: Array in table[letter][1]:
			if round_strokes:
				stroke = _rounded(stroke)
			for i in range(2, stroke.size(), 2):
				lines.append_array([place.call(pen, size * stroke[i - 2], size * stroke[i - 1]), place.call(pen, size * stroke[i], size * stroke[i + 1])])
		if letter in " -23C" or not hand[4]:
			joined = -1.0
		else:
			if joined >= 0.0:
				lines.append_array([Vector2(joined, foot), Vector2(pen + 0.1 * wide_as, foot)])
			joined = pen
		pen += size * table[letter][0] * wide_as
	for i in range(0, lines.size(), 2):
		var a := lines[i]
		var b := lines[i + 1]
		var way := b - a
		var box := Rect2(a, Vector2.ZERO).expand(b).grow(thin + 2.0)
		for y in range(floori(box.position.y), ceili(box.end.y)):
			for x in range(floori(box.position.x), ceili(box.end.x)):
				var off := Vector2(x + 0.5, y + 0.5) - a
				var far := (off - way * clampf(off.dot(way) / way.length_squared(), 0.0, 1.0)).length()
				var ink := clampf(thin + 0.5 - far, 0.0, 1.0)
				if ink > sheet.get_pixel(x, y).a:
					sheet.set_pixel(x, y, Color(1, 1, 1, ink))
	# The top of the last letter leans beyond its foot.
	var ends := ceili(lines.reduce(func(most: float, p: Vector2) -> float: return maxf(most, p.x + thin + 2.0), pen))
	_at[kind] = Rect2i(at, Vector2i(ends - at.x, roundi(tall)))
	return ends


## A stroke through the same places, without corners.
func _rounded(stroke: Array) -> Array:
	const PARTS := 6
	var found := []
	var at := func(i: int) -> Vector2:
		i = clampi(i, 0, stroke.size() / 2 - 1)
		return Vector2(stroke[2 * i], stroke[2 * i + 1])
	for i in stroke.size() / 2 - 1:
		for part in PARTS:
			var p: Vector2 = at.call(i).cubic_interpolate(at.call(i + 1), at.call(i - 1), at.call(i + 2), part / float(PARTS))
			found.append_array([p.x, p.y])
	found.append_array(stroke.slice(-2))
	return found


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
