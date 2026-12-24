# Open questions

A question is open unless it has a **Decided** line. When one is settled, write the answer, the date and the reason under it.

## 1. What matters most?

Which of the five ideas in the [README](../README.md) should this be best at? The other answers depend on it.

**Decided, 2026-12-24:** realism, for teaching, over terrain that matches the real place. Reason: the project owner wants it to be used mainly to teach. How to rank the five ideas within that is still open.

## 2. Who is it for first?

Yourself, club members, student pilots or competition pilots? How far should realism go before it gets in a beginner's way?

**Decided, 2026-12-24:** teaching comes first, with as much realism as possible. Reason: same as question 1. Still open: whether students fly alone or with an instructor.

## 3. Browser, desktop or both?

Both were discussed, and neither was chosen.

- A browser version is easier to share and needs no installation.
- A desktop version has more room for graphics, VR and special controls.

**Decided, 2026-12-24:** several platforms, with VR. Reason: project owner's choice.

**Decided, 2026-12-24:** VR is on hold. Reason: the project owner has no headset for now. It stays a requirement, so nothing may rule it out.

**Proposed:** desktop, on Linux and Windows first. Firefox has no desktop WebXR, and VR in Chrome on Linux could not be confirmed.

## 4. Which technology?

To discuss after questions 1 to 3. Compare the options on:

- the priority 1 requirements;
- handling large terrain smoothly and precisely;
- testing the physics without a display;
- how easily other people can contribute;
- licence compatibility;
- how hard it would be to change later.

**Proposed, 2026-12-24:** Godot 4.8 for display and VR, a separate Rust library for flight and air, and Python with GDAL to prepare terrain.

| Option | For | Against |
| --- | --- | --- |
| **Godot + Rust** | MIT engine, built-in OpenXR on Linux and Windows | Its documentation recommends the simpler Mobile renderer for desktop VR; large terrain streaming probably has to be written |
| **Unreal 5.9** | Best graphics, mature Cesium globe plugin | Not open source; Epic's documentation lists OpenXR on Windows and Android, not Linux |
| **FlightGear** (extend it) | Open source, world scenery, VR on Linux and Windows | Old graphics base; thermals placed one by one; GPL applies to the result |
| **Bevy** (all Rust) | Open source, one language | Frequent breaking releases; the VR plugin is third-party and one version behind |
| **Unity** | Large community | Proprietary; no Linux VR support found |
| **Browser** | Nothing to install | See question 3 |

Not examined in depth: O3DE, which is open source and has an OpenXR module.

**Decided, 2026-12-24:** try Godot with a prototype. Reason: best fit for open source, Linux and Windows, and VR together. The stack becomes final only if the prototype shows real relief and images around LFNL, in a headset, at its full refresh rate on a mid-range gaming laptop.

**Prototype result, 2026-12-24:** promising, but not final, because no real headset has been tried yet. Two views of 2064 × 2208 pixels (one per eye of a Quest 3) were drawn on an RTX 3060 laptop while flying along Pic Saint-Loup. At 90 Hz, 11.1 ms are available per frame.

| Settings | Median frame | Worst frame | Video memory |
| --- | --- | --- | --- |
| Default | 1.9 ms | 7.2 ms | 1.7 GB |
| Full relief, sharper images | 4.5 ms | 9.7 ms | 2.2 GB |

This leaves out the headset's own work, the cockpit, trees, clouds, and the flight and air simulation. To reproduce it: `godot --path game -- --benchmark --headset=2064x2208`, adding `--step=1 --error=1.0` for the second row.

Sources: [Godot VR setup](https://docs.godotengine.org/en/4.8/tutorials/xr/setting_up_xr.html), [Unreal OpenXR](https://dev.epicgames.com/documentation/unreal-engine/developing-for-headmounted-experiences-with-openxr-in-unreal-engine), [Unreal 5.9 licence changes](https://www.unrealengine.com/news/whats-changing-in-the-unreal-engine-eula-with-5-9), [FlightGear VR](https://wiki.flightgear.org/VR), [FlightGear soaring](https://wiki.flightgear.org/Soaring), [Bevy OpenXR](https://github.com/awtterpip/bevy_oxr).

## 5. Which licence?

Until a licence is added, the project is not open source, even if the code is public. The main choice is whether modified versions must stay open too.

## 6. Which glider first?

It needs a published polar and flight manual, and ideally pilots who know it well and can judge the result.

**Decided, 2026-12-24:** the Grob G 103 C Twin III. Reason: the project owner proposed it or the LS4. The Twin III is a two-seat trainer, which suits teaching, and its flight manual polar, a flight test report and its certification data could all be found. The LS4 can follow.

Values without a published source are marked "estimated" in `crates/soaring-core/src/glider.rs`. Pilots who fly it need to judge them, above all how fast it rolls, how much pedal it needs, how it stalls and how well the airbrakes work.

## 7. Which area first?

How large must the area be for the first milestone?

**Decided, 2026-12-24:** LFNL (Saint-Martin-de-Londres) and its surroundings, then France, then possibly the world. Reason: project owner's choice. The size is still open.

## 8. Who tests how it feels?

The first milestone depends on the opinion of glider pilots. Who, how many, and with which controls?

## 9. What is the final name?

`soaring-sim` is a working name.

An unrelated research project already uses this exact name: [rycroft-group/soaring-sim](https://github.com/rycroft-group/soaring-sim).

## 10. How is the air made?

Either by formulas that place thermals and ridge lift, as most simulators do, or by simulating the air itself.

**Decided, 2026-12-24:** simulate it. Reason: the project owner wants flight, weather and air as realistic as possible, using published research. A test showed that an ordinary laptop can do it while flying.

It is a large-eddy simulation, the method used to study thermals. The wind meets the real relief, the sun heats each slope according to its cover, and lift, sink, turbulence and drifting thermals follow. A square of 10 km with cells 40 m wide follows the glider. Eddies too small for the cells are added from Kolmogorov's spectrum.

| Check | Result |
| --- | --- |
| Wind over ridges with slopes up to 75%, against the exact solution | Within 1 to 4% on two ridges studied in detail, 10% in the lowest cell |
| Strength of thermals at each height, against aircraft measurements over flat ground (Lenschow and others, 1980) | Within 16% up to 70% of the height of the layer |
| Heat received from the ground, against warming of the air | 0.3% apart |
| Ridge lift at Pic Saint-Loup, wind from 340°, 25 km/h | Strongest 120 m in front of the crest, about 3 m/s |
| Automatic pilots on that ridge at dawn, without thermals | They climb with the wind on the face, and sink into the valley with the wind from behind |
| Automatic pilots in thermals, 10 minutes | Best climb 516 m at 1.9 m/s; others lose the thermal and sink |
| Worst frame at 1600 × 900 on an RTX 3060 laptop | 7.7 ms, against 5.7 ms in still air |

What it does not do yet, or not well:

- **Small thermals.** Eddies narrower than about 300 m are blurred. Research advises cells about 25 m wide for a layer of 1500 m, which is too slow here for now.
- **Clouds.** The air is dry, so there is no cumulus and no extra lift from it.
- **Larger weather.** Sea breeze, valley winds and mountain waves need a much larger square. The wind above the thermals is the same everywhere.
- **Long straight flights.** Air reached after a few kilometres has had only a few minutes to adapt to its ground.
- **Evaporation.** How much heat the ground keeps from the air is estimated for each kind of cover, and doesn't change with rain or season.

To reproduce it: `cargo test --release -p soaring-core --test air`, and the `convection`, `sky` and `soar` examples.

Sources: [Sullivan and Patton 2011](https://doi.org/10.1175/JAS-D-10-05010.1) on cell size; [Allen 2006](https://ntrs.nasa.gov/citations/20060004052), which gives Lenschow's formula for the strength of thermals; [ESA WorldCover](https://doi.org/10.5281/zenodo.7254221) for land cover. The methods are named in the code.
