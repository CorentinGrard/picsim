class_name CockpitAudio
extends AudioStreamPlayer
## Variometer, wind noise, the trembling before a stall, rolling wheels, rain, hail and thunder.

var vario_on := true
var _sound := CockpitSound.new()


func _ready() -> void:
	var generator := AudioStreamGenerator.new()
	generator.mix_rate = 32000
	generator.buffer_length = 0.08
	stream = generator


func update(readings: Dictionary, airbrakes: float, active: bool) -> void:
	if not active:
		stop()
		return
	if not playing:
		play()
	var playback: AudioStreamGeneratorPlayback = get_stream_playback()
	var frames := playback.get_frames_available()
	if frames > 0:
		playback.push_buffer(_sound.next(frames, stream.mix_rate, readings.vario, readings.airspeed, readings.sideslip, airbrakes,
			readings.ground_speed if readings.wheels > 0.0 else 0.0, readings.wheels, readings.shaking,
			readings.rain, readings.hail, vario_on))


## Lets lightning thunder, once its sound has come from its `channel` to the `ear`.
func thunder(channel: PackedVector3Array, ear: Vector3) -> void:
	_sound.strike(channel, ear, (stream as AudioStreamGenerator).mix_rate)
