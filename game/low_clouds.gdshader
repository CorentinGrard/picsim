shader_type canvas_item;
render_mode unshaded, blend_disabled;
// Follows the light through fog and low cloud, for each pixel of a picture smaller than the screen, as if nothing stood in
// them. cloud_layer.gdshader then puts the result in the scene.
//
// Written out: light from the sun, light from the sky, nearness × opacity (see cloud_distance.gdshaderinc), light let
// through.

#include "res://haze.gdshaderinc"
#include "res://fog.gdshaderinc"
#include "res://cloud_distance.gdshaderinc"

/// Right, up and back of the camera, and half the size of its view at one metre.
uniform mat3 axes = mat3(1.0);
uniform vec2 lens = vec2(1.0);

void fragment() {
	vec2 screen = (UV * 2.0 - 1.0) * vec2(1.0, -1.0) * lens;
	Fog fog = through_fog(normalize(axes * vec3(screen, -1.0)), 0.0, 1e9, 1.0);
	COLOR = vec4(fog.light, cloud_nearness(fog.far) * (1.0 - fog.left), fog.left);
}
