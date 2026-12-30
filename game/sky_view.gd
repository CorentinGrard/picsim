class_name SkyView
extends Node3D
## Draws the sky, the sun, the haze, the simulated clouds and their shadows.
##
## The clouds are drawn in a picture smaller than the screen, then put in the scene at their
## distance, so that hills hide them sharply.

const NOON := 1.1
## Aerial images are taken under a blue sky, and already corrected for it: more blue would tint them twice.
const SHADE := Color(0.80, 0.78, 0.73)
## Part of the light around that is left in the shade of a storm. By eye: one's eyes get used to it.
const DARKEST := 0.45
## From this part of the light of a summer noon down, when the sun is about 2° high, eyes get used to the dark: things then
## look only as much darker as the light to this power. By eye: half an hour after sunset, one still sees well outside.
const DUSK := 0.02
const DARKENS := 0.25
## When layers of cloud leave less than this part of the light, eyes get used to it: everything then looks brighter by the
## light to the power of the second number. By eye.
const GREY := 0.6
const ADAPTS := 0.25
## Aerial images show land brighter than it is, so the sky must be too. By eye: clouds must stay brighter than it.
const IMAGES := 1.6
## From which size of the picture of the clouds: places where their light is looked at, and length of the steps
## through them. See clouds.gdshader.
const CARE := {0.0: [0, 1.4], 0.5: [2, 1.1], 0.75: [3, 0.9], 1.0: [5, 0.7]}
## Sunlight is worked out for clouds up to this height, metres: `SHINE_STEP` in cloud_layer.gdshader for each step.
const SHINES := 12500.0
## Clouds are soft: on screens with more lines than this, their picture grows no more. By eye.
const LINES := 1800.0
## How far shadows reach in the cockpit, metres. Fine ones need a short way.
const SHADOWS_INSIDE := 3.5
## Part of the light that land sends back, for its reflection on the glider. Estimated from the aerial images around LFNL.
const LAND := Color(0.19, 0.185, 0.135)

## Size of the picture of the clouds, compared with the screen. Larger ones are also drawn with more care.
var cloud_scale := 0.5:
	set(value):
		cloud_scale = value
		var level: Array = CARE[CARE.keys().filter(func(from: float) -> bool: return value >= from).max()]
		_march.set_shader_parameter("light_steps", level[0])
		_march.set_shader_parameter("stride", level[1])
var view := CloudView.new()
var _storm_view := StormView.new()
var _land_view := LandView.new()
## What storms do where the camera is, see `update` in storm.rs. Empty without any.
var storms := {}
## How far one sees in the haze, and its top, metres.
var visibility := 50000.0
var haze_top := 1900.0
var _light := SkyLight.new()
var _sky := ShaderMaterial.new()
## Height of the camera and light when reflections of the sky were last drawn.
var _reflected := Vector2.INF
## How much eyes were used to the dark when the haze was last given to the shaders.
var _dusk := 1.0
## Light in the haze below a clear sky: straight from the sun, and from around. Then the parts of the sunlight that clouds
## above the eye leave: what comes straight from the sun, and all of it.
var _hazy := [Vector3.ZERO, Vector3.ZERO, Vector3.ZERO, Vector3.ZERO]
var _left := Vector2.ONE
## The light of the sun on a surface that faces it, and the part of the light around that comes from the picture of the sky.
var _sunny := Color.WHITE
var _blue := 0.0
var _picture := SubViewport.new()
var _march := ShaderMaterial.new()
## Fog and low cloud, drawn the same way.
var _low_picture := SubViewport.new()
var _low_march := ShaderMaterial.new()
var _layer := ShaderMaterial.new()
var _quad := MeshInstance3D.new()
var _environment: Environment
## The shadows of clouds that every shader has now.
var _shadows: Texture2D
## Where cumulus stand over the country, the same way.
var _country: Texture2D
var _storms_shown := []
## The picture of the sky that every shader has now, the vertical, and how far above the camera cumulus begin, metres.
var _sky_shown: Texture2D
var _upwards := Vector3.UP
var _ceiling := 0.0
var _lightning := LightningView.new()
var _fog_view := FogView.new()
## Fog and low cloud, see `update` in fog.rs. Empty without any.
var fog := {}
var _fog_shown: Texture2D
var _layer_view := LayerView.new()
## The layers of cloud far above the thermals, see `update` in layers.rs. Empty without any.
var layers := {}
var _shade_shown: Texture2D
## The wind that makes waves on water, metres per second. Negative before it is known.
var _wind := -1.0
## What lets thunder be heard, if anything does.
var sound: CockpitAudio

@onready var _sun: DirectionalLight3D = $Sun
@onready var _glider_sun: DirectionalLight3D = $GliderSun


func _ready() -> void:
	_environment = $"../WorldEnvironment".environment
	_sky.shader = preload("res://sky.gdshader")
	_environment.sky.sky_material = _sky
	_blue = _environment.ambient_light_sky_contribution
	_march.shader = preload("res://clouds.gdshader")
	_low_march.shader = preload("res://low_clouds.gdshader")
	for part: Array in [[_picture, _march], [_low_picture, _low_march]]:
		var picture: SubViewport = part[0]
		picture.use_hdr_2d = true
		picture.transparent_bg = true
		picture.disable_3d = true
		add_child(picture)
		var sheet := ColorRect.new()
		sheet.material = part[1]
		sheet.set_anchors_preset(Control.PRESET_FULL_RECT)
		picture.add_child(sheet)
	_march.set_shader_parameter("billows", view.billows())
	var shapes := LayerView.shapes()
	_march.set_shader_parameter("sheet_picture", shapes)
	for material: ShaderMaterial in [_layer, _low_march]:
		material.set_shader_parameter("fog_shapes", shapes)
	RenderingServer.global_shader_parameter_set("fog_tufts", shapes)
	RenderingServer.global_shader_parameter_set("fog_picture", LayerView.lumps())

	var shape := QuadMesh.new()
	shape.size = Vector2(2, 2)
	_quad.mesh = shape
	_layer.shader = preload("res://cloud_layer.gdshader")
	_layer.set_shader_parameter("clouds", _picture.get_texture())
	_layer.set_shader_parameter("low_clouds", _low_picture.get_texture())
	# Before the glass of the canopy.
	_layer.render_priority = -100
	_quad.material_override = _layer
	_quad.custom_aabb = AABB(Vector3.ONE * -1e6, Vector3.ONE * 2e6)
	_quad.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_quad)
	add_child(_lightning)


## Call it once everything has moved for this frame. `lens` is half the size of the view at one metre, and
## `pixels` its size on the screen.
func update(flight: GliderFlight, terrain: Terrain, camera: Camera3D, lens: Vector2, pixels: Vector2, glider: Vector3) -> void:
	_ceiling = 0.0
	_show_sky(flight, terrain, camera, lens, pixels, glider)
	_light_glider(terrain, glider)


## Tells the paint and the glass of the glider what they reflect: see around.gdshaderinc.
func _light_glider(terrain: Terrain, glider: Vector3) -> void:
	var set_global := RenderingServer.global_shader_parameter_set
	if _light.picture() != _sky_shown:
		_sky_shown = _light.picture()
		set_global.call("sky_picture", _sky_shown)
	var sunlight := _glider_sun.light_color.srgb_to_linear() * _glider_sun.light_energy
	var around := _environment.ambient_light_color.srgb_to_linear() * _environment.ambient_light_energy
	var up := terrain.to_geographic(glider)
	set_global.call("glider_sunlight", Vector3(sunlight.r, sunlight.g, sunlight.b))
	set_global.call("glider_around", Vector3(around.r, around.g, around.b))
	var on_ground := _sunny * maxf(_glider_sun.global_basis.z.dot(_upwards), 0.0) + around
	set_global.call("glider_ground", Vector4(LAND.r * on_ground.r, LAND.g * on_ground.g, LAND.b * on_ground.b, maxf(up[2] - terrain.ground_height(glider), 1.0)))
	set_global.call("glider_ceiling", _ceiling)


func _show_sky(flight: GliderFlight, terrain: Terrain, camera: Camera3D, lens: Vector2, pixels: Vector2, glider: Vector3) -> void:
	# Shadows of the glider on itself: fine ones around the seat, or the whole glider for whoever looks from outside.
	var away := camera.global_position.distance_to(glider)
	_glider_sun.directional_shadow_max_distance = SHADOWS_INSIDE if away < 2.5 else minf(away + 10.0, 60.0)
	var place := terrain.to_geographic(camera.global_position)
	var sun := flight.sun(terrain, place[0], place[1])
	var direction: Vector3 = sun.direction
	_upwards = sun.up
	var up := Vector3.UP if absf(direction.y) < 0.99 else Vector3.RIGHT
	# Just after sunset, the sky still lights the ground.
	sun.strength = maxf(sun.strength, 1.1 * _light.daylight(sun.height))
	var dusk := pow(clampf(sun.strength / DUSK, 1e-6, 1.0), DARKENS - 1.0)
	for light: DirectionalLight3D in [_sun, _glider_sun]:
		light.global_basis = Basis.looking_at(-direction, up)
		light.light_color = _white_balance(sun.colour).linear_to_srgb()
		light.light_energy = NOON * dusk if direction.y > 0.0 else 0.0
	# Eyes adapt: a tenth of the light looks a third as bright.
	var bright := pow(clampf(sun.strength, DUSK, 1.0), 0.5) * minf(sun.strength / DUSK, 1.0) * dusk
	_environment.ambient_light_color = Color(SHADE.r * bright, SHADE.g * bright, SHADE.b * bright)
	_environment.ambient_light_sky_contribution = _blue
	_sunny = _white_balance(sun.colour) * NOON * dusk
	_haze(sun, place[2], dusk)
	_ruffle_water(flight.wind_on_water(place[0], place[1], terrain.ground_height(camera.global_position)))

	var clouds := view.update(flight, terrain, camera.global_position)
	var lenses := view.wave_clouds(flight, terrain, camera.global_position)
	layers = _layer_view.update(flight, terrain, camera.global_position)
	storms = _storm_view.update(flight, terrain, camera.global_position)
	fog = _fog_view.update(flight, terrain, camera.global_position)
	var cumulus := not clouds.is_empty()
	var clouded := cumulus or not lenses.is_empty() or not layers.is_empty() or not storms.is_empty()
	_quad.visible = clouded or not fog.is_empty()
	_picture.render_target_update_mode = SubViewport.UPDATE_ALWAYS if clouded else SubViewport.UPDATE_DISABLED
	_low_picture.render_target_update_mode = SubViewport.UPDATE_ALWAYS if not fog.is_empty() else SubViewport.UPDATE_DISABLED
	_layer.set_shader_parameter("clouded", clouded)
	RenderingServer.global_shader_parameter_set("cloud_on", 1.0 if cumulus else 0.0)
	_show_layers(flight, terrain, camera.global_position, glider, sun.height)
	_show_storms(flight, terrain, camera.global_position, glider)
	_show_fog(flight, terrain, camera.global_position, glider, direction.dot(sun.up))
	_shade_haze(direction.dot(sun.up))
	var flashes := _lightning.update(flight, terrain, _storm_view, not storms.is_empty(), camera.global_position, glider, visibility, sound, get_process_delta_time())
	# In poor light, they look brighter.
	for i in flashes.size():
		flashes[i].w /= maxf(bright, 0.15)
	_march.set_shader_parameter("storm_flashes", flashes)
	if not _quad.visible:
		return
	var shine := PackedVector3Array()
	for colour in _light.sunshine(SHINES, 6, sun.height):
		var white := _white_balance(Color(colour.x, colour.y, colour.z)) * NOON * dusk
		shine.append(Vector3(white.r, white.g, white.b))
	_layer.set_shader_parameter("sunshine", shine)
	# Sky and sunlit ground together, on a surface that sees both.
	_layer.set_shader_parameter("skylight", Vector3(0.27, 0.32, 0.40) * bright)
	var size := Vector2i(pixels * cloud_scale * minf(1.0, LINES / pixels.y))
	for picture: SubViewport in [_picture, _low_picture]:
		if picture.size != size:
			picture.size = size
	var axes := camera.global_basis
	for material: ShaderMaterial in [_layer, _low_march]:
		material.set_shader_parameter("axes", axes)
		material.set_shader_parameter("lens", lens)
	if not clouded:
		return
	_march.set_shader_parameter("cumulus", cumulus)
	var land := _land_view.update(flight, terrain, camera.global_position)
	_march.set_shader_parameter("land_top", land.get("top", -1000.0))
	if not land.is_empty():
		_march.set_shader_parameter("land_map", land.map)
		_march.set_shader_parameter("land_place", land.place)
	_march.set_shader_parameter("lenses", not lenses.is_empty())
	if not lenses.is_empty():
		_march.set_shader_parameter("lens_map", lenses.map)
		_march.set_shader_parameter("lens_next", lenses.next)
		_march.set_shader_parameter("lens_part", lenses.part)
		_march.set_shader_parameter("lens_place", lenses.place)
		_march.set_shader_parameter("lens_metre", lenses.metre)
		_march.set_shader_parameter("lens_heights", Vector2(lenses.low, lenses.high))
	var axis: Dictionary = clouds if cumulus else lenses if not lenses.is_empty() else layers if not layers.is_empty() else storms
	if cumulus:
		_glider_sun.light_energy *= view.sunlight(terrain, glider)
		for key in ["before", "after", "part", "moved", "blocks", "filled", "cells", "width", "eye", "square", "eddies", "eddy_width", "range", "extinction", "forward", "country_eye", "country_heights"]:
			_march.set_shader_parameter(key, clouds[key])
	else:
		_march.set_shader_parameter("eye", Vector3(0, 0, axis.height))
	var local := func(v: Vector3) -> Vector3: return Vector3(v.dot(axis.east), v.dot(axis.north), v.dot(axis.up))
	_march.set_shader_parameter("turn", Basis(local.call(axes.x), local.call(axes.y), local.call(axes.z)))
	_march.set_shader_parameter("sun", local.call(direction))
	_march.set_shader_parameter("lens", lens)
	_layer.set_shader_parameter("mist", (clouds.here if cumulus else 0.0) + storms.get("here", 0.0))
	if not cumulus:
		return
	_ceiling = maxf(lerpf(clouds.blocks.x, clouds.blocks.z, clouds.part) - clouds.eye.z, 0.0)

	# The ground works in the terrain's coordinates, straight from their origin.
	var east: Vector3 = clouds.east / clouds.width / clouds.cells
	var north: Vector3 = clouds.north / clouds.width / clouds.cells
	var at := camera.global_position
	# Only when it is another one: the engine then prepares the material of every tile of terrain again, which takes
	# several milliseconds. What the texture holds changes without this.
	if _shadows != clouds.map:
		_shadows = clouds.map
		RenderingServer.global_shader_parameter_set("cloud_map", _shadows)
	if _country != clouds.country:
		_country = clouds.country
		RenderingServer.global_shader_parameter_set("cloud_country", _country)
	RenderingServer.global_shader_parameter_set("cloud_country_eye", clouds.country_eye)
	RenderingServer.global_shader_parameter_set("cloud_here", clouds.country_here)
	RenderingServer.global_shader_parameter_set("cloud_moved", clouds.moved / clouds.cells)
	RenderingServer.global_shader_parameter_set("cloud_origin", Vector2(clouds.eye.x, clouds.eye.y) / clouds.cells - Vector2(at.dot(east), at.dot(north)))
	var seen_from: Vector2 = Vector2(clouds.eye.x, clouds.eye.y) / clouds.cells
	RenderingServer.global_shader_parameter_set("cloud_eye", Vector4(seen_from.x, seen_from.y, clouds.square.x, clouds.square.y))
	RenderingServer.global_shader_parameter_set("cloud_east", east)
	RenderingServer.global_shader_parameter_set("cloud_north", north)
	RenderingServer.global_shader_parameter_set("cloud_part", clouds.part)


## Gives the layers far above the thermals to the shaders, and takes their shade into account. `sun_up` is the sine of the height
## of the sun.
func _show_layers(flight: GliderFlight, terrain: Terrain, eye: Vector3, glider: Vector3, sun_up: float) -> void:
	var some := not layers.is_empty()
	var set_global := RenderingServer.global_shader_parameter_set
	_left = Vector2(layers.over.y, layers.over.x) if some else Vector2.ONE
	_environment.tonemap_exposure = pow(minf(_left.y / GREY, 1.0), -ADAPTS)
	_march.set_shader_parameter("sheets", some)
	if not some:
		set_global.call("layer_sky", Vector4(0, 0, 0, 1))
		return
	_glider_sun.light_energy *= LayerView.sunlight(flight, terrain, glider).y
	# What they turn aside comes from all sides: it goes to the light around, which has no direction. The ground has shaders
	# of its own, which know the light of each place, and leave out what it gets in this way.
	var around: float = layers.here.x - layers.here.y
	_dim_around(layers.here.x, layers.here.y, sun_up)
	set_global.call("layer_sky", Vector4(1.0, layers.shade_part, around, layers.usual))
	if _shade_shown != layers.shade:
		_shade_shown = layers.shade
		set_global.call("layer_shade", _shade_shown)
		_march.set_shader_parameter("sheet_shade", _shade_shown)
	var east: Vector3 = layers.shade_east
	var north: Vector3 = layers.shade_north
	set_global.call("layer_east", Vector4(east.x, east.y, east.z, layers.shade_place.x - eye.dot(east)))
	set_global.call("layer_north", Vector4(north.x, north.y, north.z, layers.shade_place.y - eye.dot(north)))
	_march.set_shader_parameter("sheet_skies", layers.skies)
	_march.set_shader_parameter("sheet_axes", layers.axes)
	_march.set_shader_parameter("sheet_parts", layers.parts)
	_march.set_shader_parameter("sheet_mist", layers.mist)
	_march.set_shader_parameter("sheet_light_here", layers.here.x)
	_march.set_shader_parameter("sheet_light", layers.light)
	_march.set_shader_parameter("sheet_covers", layers.covers)
	_march.set_shader_parameter("sheet_covers_place", layers.covers_place)
	_march.set_shader_parameter("sheet_shade_place", layers.shade_place)
	_march.set_shader_parameter("sheet_lean", layers.shade_lean)
	_march.set_shader_parameter("sheet_shade_part", layers.shade_part)
	_march.set_shader_parameter("sheet_usual", layers.usual)


## Changes the light around to that below clouds which let so much of the sunlight through, and so much of it `straight` from
## the sun. The rest comes from all of the sky. Eyes make it look `brighter`.
func _dim_around(all: float, straight: float, sun_up: float, brighter := 1.0) -> void:
	# Part of the light around comes from the picture of the clear sky: less and less, the less of it one sees.
	var blue := _environment.ambient_light_sky_contribution * straight
	var aside := _sunny * (all - straight) * maxf(sun_up, 0.0) / _environment.ambient_light_energy / (1.0 - blue)
	_environment.ambient_light_sky_contribution = blue
	_environment.ambient_light_color = ((_environment.ambient_light_color.srgb_to_linear() * all + aside) * brighter).linear_to_srgb()
	_sunny *= straight


## Gives fog and low cloud to the shaders, and takes their shade into account. `sun_up` is the sine of the height of the sun.
func _show_fog(flight: GliderFlight, terrain: Terrain, eye: Vector3, glider: Vector3, sun_up: float) -> void:
	var set_global := RenderingServer.global_shader_parameter_set
	var some := not fog.is_empty()
	var longer := 1.0 / maxf(sun_up, 0.1)
	set_global.call("fog_heights", Vector4(fog.low, fog.high + 50.0, 1.0, longer) if some else Vector4(0, 0, 0, 1))
	if not some:
		_layer.set_shader_parameter("fog_adapts", 1.0)
		return
	if _fog_shown != fog.map:
		_fog_shown = fog.map
		set_global.call("fog_map", _fog_shown)
	set_global.call("fog_eye", Vector4(fog.place.x, fog.place.y, fog.metre, fog.height))
	var east: Vector3 = fog.east * fog.metre
	var north: Vector3 = fog.north * fog.metre
	var up: Vector3 = fog.up
	set_global.call("fog_eastwards", Vector4(east.x, east.y, east.z, fog.place.x - eye.dot(east)))
	set_global.call("fog_northwards", Vector4(north.x, north.y, north.z, fog.place.y - eye.dot(north)))
	set_global.call("fog_upwards", Vector4(up.x, up.y, up.z, fog.height - eye.dot(up)))
	set_global.call("fog_gaps", fog.gaps)
	set_global.call("fog_gaps_axes", fog.gaps_axes)
	for material: ShaderMaterial in [_layer, _low_march]:
		material.set_shader_parameter("fog_shape", Vector3(fog.shape.x, fog.shape.y, fog.repeats))
		material.set_shader_parameter("fog_ways", fog.ways)
		material.set_shader_parameter("fog_east", fog.east)
		material.set_shader_parameter("fog_north", fog.north)
	# The sun itself does not come through, but its light does, from all sides.
	_glider_sun.light_energy *= exp(-_fog_view.over(flight, terrain, glider) * longer)
	# Through the gaps too: this light comes from all of the sky.
	var straight := lerpf(1.0, exp(-fog.over * longer), fog.cover)
	var passes := lerpf(1.0, 2.0 / (2.0 + 0.15 * fog.over), fog.cover)
	var left := passes + (passes - straight) * NOON * maxf(sun_up, 0.0) / SHADE.g
	_left *= Vector2(straight, passes)
	# Eyes adapt, as to the height of the sun.
	var adapts := pow(clampf(left, 0.04, 1.0), -0.5)
	_dim_around(passes, straight, sun_up, adapts)
	_layer.set_shader_parameter("fog_adapts", adapts)


## Gives the showers and storms to the shaders, and takes their shade into account.
func _show_storms(flight: GliderFlight, terrain: Terrain, eye: Vector3, glider: Vector3) -> void:
	var some := not storms.is_empty()
	_march.set_shader_parameter("storms", some)
	RenderingServer.global_shader_parameter_set("storm_on", 1.0 if some else 0.0)
	if not some:
		return
	_glider_sun.light_energy *= _storm_view.sunlight(flight, terrain, glider)
	# Below a storm, the sky is dark too.
	_environment.ambient_light_color *= lerpf(DARKEST, 1.0, storms.light)
	_march.set_shader_parameter("storm_time", storms.part)
	_march.set_shader_parameter("storm_grown", storms.grown)
	_march.set_shader_parameter("storm_place", storms.place)
	_march.set_shader_parameter("storm_metre", storms.metre)
	_march.set_shader_parameter("storm_cell", storms.cell)
	_march.set_shader_parameter("storm_shapes", storms.shapes)
	_march.set_shader_parameter("storm_bends", storms.bends)
	_march.set_shader_parameter("storm_heights", Vector3(storms.low, storms.high, storms.top))
	var east: Vector3 = storms.east * storms.metre
	var north: Vector3 = storms.north * storms.metre
	var from := Vector2(eye.dot(east), eye.dot(north))
	RenderingServer.global_shader_parameter_set("storm_origin", storms.place - Vector4(from.x, from.y, from.x, from.y))
	RenderingServer.global_shader_parameter_set("storm_east", east)
	RenderingServer.global_shader_parameter_set("storm_north", north)
	RenderingServer.global_shader_parameter_set("storm_part", storms.part)
	# Only when they are others, as for the clouds.
	var now := [storms.before, storms.after, storms.map_before, storms.map_after]
	if now == _storms_shown:
		return
	_storms_shown = now
	_march.set_shader_parameter("storm_block_before", now[0])
	_march.set_shader_parameter("storm_block_after", now[1])
	_march.set_shader_parameter("storm_map_before", now[2])
	_march.set_shader_parameter("storm_map_after", now[3])
	RenderingServer.global_shader_parameter_set("storm_before", now[2])
	RenderingServer.global_shader_parameter_set("storm_after", now[3])


## Gives the sky and the haze to the shaders. See haze.gdshaderinc.
func _haze(sun: Dictionary, height: float, dusk: float) -> void:
	var fresh := _light.update(visibility, haze_top, height, sun.height)
	var set_global := RenderingServer.global_shader_parameter_set
	# The sky loses less light than the ground when the sun sinks, and eyes make up for part of it.
	var white := _white_balance(Color.WHITE) * NOON * IMAGES * pow(clampf(sun.strength, DUSK, 1.0), -0.15) * dusk
	var light := Vector3(white.r, white.g, white.b)
	set_global.call("haze_up", Vector4(sun.up.x, sun.up.y, sun.up.z, height))
	set_global.call("haze_to_sun", sun.direction)
	set_global.call("haze_light", light)
	if not fresh and absf(dusk / _dusk - 1.0) < 0.01:
		return
	_dusk = dusk
	var haze := _light.haze()
	set_global.call("haze_molecules", haze.molecules)
	set_global.call("haze_particles", Vector4(haze.haze.x, haze.haze.y, haze.haze.z, haze.top))
	_hazy = [haze.sunlight * light, haze.around * light, haze.sunlight_above * light, haze.around_above * light]
	# Drawing the reflections takes the graphics card some time, and they hardly change.
	var now := Vector2(height / 500.0, sun.strength / 0.03 + log(dusk) / 0.1)
	if now.distance_to(_reflected) > 1.0:
		_reflected = now
		_sky.set_shader_parameter("picture", _light.picture())
		_sky.set_shader_parameter("version", randf())
	# Small things that have no shader of their own: windsocks, cables.
	var stops: Vector3 = haze.molecules + haze.haze
	_environment.fog_density = stops.y if height < haze.top else haze.molecules.y


## Waves grow and calm down slowly. `wind` is negative if it is not known here.
func _ruffle_water(wind: float) -> void:
	const SLOW := 20.0
	if wind >= 0.0:
		_wind = wind if _wind < 0.0 else lerpf(_wind, wind, minf(get_process_delta_time() / SLOW, 1.0))
	# See ground.gdshaderinc.
	RenderingServer.global_shader_parameter_set("water_slopes", 0.003 + 0.00512 * maxf(_wind, 0.0))


## Takes the shade of layers of cloud and of fog into account in the haze below them. `sun_up` is the sine of the height of
## the sun.
func _shade_haze(sun_up: float) -> void:
	# What clouds turn aside comes from the whole sky, but only from above: that is half of what comes from all sides. The
	# ground sends about a fifth of it back up.
	var aside: float = maxf(_left.y - _left.x, 0.0) * 0.6 * maxf(sun_up, 0.0)
	var sunlight: Vector3 = _hazy[0] * _left.x
	var around: Vector3 = _hazy[1] * _left.y + _hazy[0] * aside
	var set_global := RenderingServer.global_shader_parameter_set
	set_global.call("haze_sunlight", sunlight)
	set_global.call("haze_around", around)
	set_global.call("haze_sunlight_above", _hazy[2] * _left.x)
	set_global.call("haze_around_above", _hazy[3] * _left.y + _hazy[2] * aside)
	set_global.call("haze_shaded", Vector3(_left.x, _left.y, aside))
	var colour := sunlight * 0.25 + around
	_environment.fog_light_color = Color(colour.x, colour.y, colour.z).linear_to_srgb()


## Eyes take the light of a high sun for almost white.
static func _white_balance(colour: Color) -> Color:
	return Color(colour.r / 0.835, colour.g / 0.84, colour.b / 0.765)
