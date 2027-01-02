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

**Decided, 2026-12-24:** VR is on hold, for lack of a headset to try it with. It stays a requirement, so nothing may rule it out.

**Changed, 2026-12-24:** VR is supported (question 24).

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

With trees, buildings and power lines (question 14), on the same path at 80 m above the ridge, the default settings take 10.4 ms, 13.2 ms at worst. That is still enough for 72 Hz, but not for 90 Hz: trees would have to stop nearer than 2 km.

This leaves out the headset's own work, the cockpit, clouds, and the flight and air simulation. To reproduce it: `godot --path game -- --benchmark --headset=2064x2208`, adding `--step=1 --error=1.0` for the second row.

Sources: [Godot VR setup](https://docs.godotengine.org/en/4.8/tutorials/xr/setting_up_xr.html), [Unreal OpenXR](https://dev.epicgames.com/documentation/unreal-engine/developing-for-headmounted-experiences-with-openxr-in-unreal-engine), [Unreal 5.9 licence changes](https://www.unrealengine.com/news/whats-changing-in-the-unreal-engine-eula-with-5-9), [FlightGear VR](https://wiki.flightgear.org/VR), [FlightGear soaring](https://wiki.flightgear.org/Soaring), [Bevy OpenXR](https://github.com/awtterpip/bevy_oxr).

## 5. Which licence?

**Decided, 2026-12-24:** GNU General Public License, version 3 or later. The project owner chose the GPL and left the version open. Anyone who distributes a modified version must share its source under the same licence.

Why version 3 rather than 2:

- Some gliders were measured on drawings under CC BY-SA 4.0, whose terms can be combined with version 3 of the GPL only.
- It still allows code and models under "GPL 2 or later", such as those of FlightGear.
- The libraries used (MIT, Apache 2.0, MPL 2.0) and Godot (MIT) allow it.

The licence of the code does not cover the data: IGN's is under Etalab 2.0, and `landmarks.csv`, from OpenStreetMap, must stay under the ODbL (question 18).

## 6. Which glider first?

It needs a published polar and flight manual, and ideally pilots who know it well and can judge the result.

**Decided, 2026-12-24:** the Grob G 103 C Twin III. Reason: the project owner proposed it or the LS4. The Twin III is a two-seat trainer, which suits teaching, and its flight manual polar, a flight test report and its certification data could all be found. The LS4 can follow. It has, with many others: see question 15.

Values without a published source are marked "estimated" in `crates/soaring-core/src/glider.rs`. Pilots who fly it need to judge them, above all how fast it rolls, how much pedal it needs, how it stalls (question 33) and how well the airbrakes work.

## 7. Which area first?

How large must the area be for the first milestone?

**Decided, 2026-12-24:** LFNL (Saint-Martin-de-Londres) and its surroundings, then France, then possibly the world. Reason: project owner's choice. The size is still open.

## 8. Who tests how it feels?

The first milestone depends on the opinion of glider pilots. Who, how many, and with which controls?

## 9. What is the final name?

**Decided, 2026-12-25:** PicSim. Reason: project owner's choice. The parts of the code keep the names `soaring-core` and `soaring-godot`.

The working name was `soaring-sim`, which [an unrelated research project](https://github.com/rycroft-group/soaring-sim) already uses.

Similar names, not to be confused with: [PicaSim](https://github.com/Rowlhouse/PicaSim), a flight simulator for radio-controlled aeroplanes, and [PICsim](https://github.com/lcgamboa/picsim), a simulator of PIC microcontrollers.

## 10. How is the air made?

Either by formulas that place thermals and ridge lift, as most simulators do, or by simulating the air itself.

**Decided, 2026-12-24:** simulate it. Reason: the project owner wants flight, weather and air as realistic as possible, using published research. A test showed that an ordinary laptop can do it while flying.

It is a large-eddy simulation, the method used to study thermals. The wind meets the real relief, the sun heats each slope according to its cover, and lift, sink, turbulence and drifting thermals follow. A square of 10 km with cells 32 m wide follows the glider. The panel offers wider cells for slower computers. Eddies too small for the cells are added from Kolmogorov's spectrum.

| Check | Result |
| --- | --- |
| Wind over ridges with slopes up to 75%, against the exact solution | Within 1 to 4% on two ridges studied in detail, 10% in the lowest cell |
| Strength of thermals at each height, against aircraft measurements over flat ground (Lenschow and others, 1980) | Within 16% up to 70% of the height of the layer |
| Vertical gusts 5 to 100 m above flat ground, against measurements (Kaimal and others, 1976) | Within 12% |
| Wind over the edge of a cliff of 60°, and over the real relief around LFNL, since 2026-12-28 | Up to 2.0 and 1.8 times the wind far away. The strongest lift, at the edge of the cliff, is 1.5 times that wind. At Askervein, a real hill, 1.9 were measured |
| Speed with four threads of a Ryzen 5 5600H, clouds included | 2.6 times faster than real time; 1.3 times with the strong wind of the mountain wave day, because the steps are shorter |
| Heat received from the ground, against warming of the air | 0.3% apart |
| Ridge lift at Pic Saint-Loup, wind from 340°, 25 km/h | Strongest 120 m in front of the crest, about 3 m/s |
| Automatic pilots on that ridge at dawn, without thermals | They climb with the wind on the face, and sink into the valley with the wind from behind |
| Automatic pilots under cumulus, 8 minutes, usual weather | Both on the ridge gain about 320 m. Of four in thermals, the best climbs 514 m at 1.2 m/s, up to cloud base; one gains 200 m, two lose their thermal and sink |
| Frames at 1600 × 900 on an RTX 3060 laptop, clouds included | Half take less than 3.1 ms and 99% less than 8.2 ms. The worst takes 17.5 ms: at 60 Hz, up to 2 frames in 12 s come late, while the air is computed |

The ridge lift and the pilots at dawn were measured with 40 m cells, before clouds were added.

**Found and corrected, 2026-12-28:** right on the edge of the steepest cliffs, in one column of 16,000, the wind was up to three times that far away: 140 km/h on a day with 45. All the air that comes up a cliff went through the narrow openings that the ground leaves in the cells there, sideways and upwards. In nature, turbulence shares such a difference out over the lowest air. So the slower air above now holds the air in these openings back: the more, the thinner it is and the faster. A hard limit was tried first and left out: where the ground leaves no other way, the pressure then grows without end. The `stress` example, which tries weather made up at random, led to it.

**Found and corrected, 2026-12-28:** the wind chosen for 5,000 m went on growing in the same way up to 11,000 m. With little wind below and much above, it reached five times the chosen one, and the simulation failed. It now grows by no more than 2 m/s for each 100 m, and to no more than twice the strongest wind chosen. Real winds at 300 hPa, about 9,000 m, were 1.1 to 1.8 times those at 500 hPa in half of the hours, and 2.6 times or less in 95% (six days of 2025, 25 places around LFNL, Open-Meteo).

What it does not do yet, or not well:

- **Small thermals.** Eddies narrower than about 220 m (seven cells) are blurred. Research advises cells about 25 m wide for a layer of 1500 m. Cells of 24 m can be chosen, in a smaller square, and the laptop used here only just keeps up (question 27).
- **Long straight flights.** Air reached after a few kilometres has had only a few minutes to adapt to its ground.

Solved since: rain and ice (question 36), layers of cloud (questions 37 and 44), sea breeze and other weather of the whole country (question 35), and ground that dries, gets wet and follows the season (questions 35 and 44). Mountain waves are solved apart, over 190 km (question 17).

To reproduce it: `cargo test --release -p soaring-core --test air -- --include-ignored`, and the `convection`, `sky` and `soar` examples.

Sources: [Sullivan and Patton 2011](https://doi.org/10.1175/JAS-D-10-05010.1) on cell size; [Allen 2006](https://ntrs.nasa.gov/citations/20060004052), which gives Lenschow's formula for the strength of thermals; [ESA WorldCover](https://doi.org/10.5281/zenodo.7254221) for land cover. The methods are named in the code.

## 11. Where do the clouds come from?

Either clouds are drawn on top of the thermals, or the simulated air carries water that condenses.

**Decided, 2026-12-24:** the simulated air carries water. Reason: the project owner asked for cumulus as close to real life as possible. Base, size, birth and decay then follow from the thermals, and the heat released by condensation makes them stronger, without any rule of their own.

The weather panel gives the temperature and dew point at the airfield. Vapour rises from the ground according to its cover, condenses where the air is saturated, and evaporates again. The shade of each cloud cuts the sunlight on the ground below, which weakens the next thermals there. The clouds drawn are those simulated, with finer detail added at their edges.

| Check | Result |
| --- | --- |
| Usual test case for such models, over the sea near Barbados (BOMEX, Siebesma and others, 2003), 6 h | 11.6% of the sky covered; other models 8 to 17%. Base 500 to 600 m, most cloud at 580 m |
| Cloud base with the usual weather | 1410 to 1500 m, where the parcel of air from the ground would condense at 1436 m |
| Sky covered with the usual weather | About a quarter |
| Sunlight that heats the ground, in the shade and in the sun | 132 and 312 W/m² |
| Water received from the ground, against water gained by the air | 0.2% apart |
| Dry air | Stays blue |
| Drawing on an RTX 3060 laptop | See below |

**Decided, 2026-12-25:** make the clouds look more real, with several levels of quality in the menu for what is heavy to draw. Reason: project owner's request.

**Proposed, 2026-12-25:** the simulation is not changed, only how its clouds are drawn.

- **Flat bases.** Vertical slices showed that the simulated bases are flat, and that the drawing made them ragged. It took the droplets that air gains by rising, about 2 mg/m³ for each metre, for a sign of eddies. In well-mixed air, bases moved by 61 m; now by 2 m.
- **Light.** It is followed towards the sun through the bumps in front. Surfaces tilted away from the sun and creases are darker. How much is estimated, by eye.
- **Round bumps** with sharp creases, instead of points.
- **Close to the sun,** the edges of a cloud shine and its middle stays grey, where all of it was white.

Time to draw the clouds for each picture, looking up at them from two places, on an RTX 3060 laptop:

| Quality | 3840 × 2262 |
| --- | --- |
| Before, medium | 5.1 to 5.8 ms |
| Coarse | 2.2 to 2.5 ms |
| Medium, the usual one | 5.4 to 6.7 ms |
| Fine | 12.2 to 15.6 ms |
| Very fine | 24.3 to 30.6 ms |

In the same flight at that size, with medium clouds, the game shows 93 pictures per second instead of 99, and 0.2% of them are late instead of 0.3%. On large screens, "fine" and "very fine" need a faster graphics card. (Question 32 made them all lighter on such screens.) The pictures for both eyes of a headset agree.

What it does not do yet, or not well:

- **First clouds.** They came after 15 minutes in the test case, where other models take about 30.
- **Small clouds.** Like thermals, those narrower than about 220 m are blurred.
- **Repetition.** The simulated square is 10 km wide and repeats. Question 32 hides it far away; the lift still repeats, but question 44 measured that this hardly matters.

Solved since: rain, ice and storms (question 36), fog and stratus (questions 37 and 44).

Sources: [Siebesma and others 2003](https://doi.org/10.1175/1520-0469(2003)60%3C1201:ALESIS%3E2.0.CO;2) for the test case; [Sommeria and Deardorff 1977](https://doi.org/10.1175/1520-0469(1977)034%3C0344:SSCIMO%3E2.0.CO;2) for clouds smaller than a cell.

To reproduce it: the `cumulus` example of `soaring-core`.

## 12. How does landing work?

**Decided, 2026-12-24:** by the forces on each wheel, wing tip and part of the hull, on the real relief. Reason: the project owner asked for landing as close to real life as possible. Bounces, swinging into the wind, wing drop and ground loops follow from these forces, with no rule of their own.

- **Ground effect** comes from the vortices of the wing, mirrored below the ground.
- **Wheels** push back like springs with dampers, roll, brake, and slip sideways like tyres. The nose wheel turns with the pedals. The wheel brake is at the end of the airbrake lever, as in the Twin II manual.
- **Ground cover** decides how much the wheels are slowed and held. Water breaks the glider at any speed, scrub and undergrowth above 30 km/h. Trees and buildings are solid: see question 14.
- **Damage** depends on the load on each part. The glider then slides on its hull.
- **Runways** are described with each area, by their ends, width and surface.

| Check | Result |
| --- | --- |
| Induced drag left near the ground, against the theory of Wieselsberger (1922), at heights of 8 to 45% of the span | Within 3% of the drag far from the ground |
| Descent at 1.77 m/s, which certification asks the gear to take (CS 22.473) | 3.7 g, nothing breaks |
| Descent at 4 m/s | The main wheel breaks |
| Automatic pilot on grass, no wind | Touches at 85 km/h, rolls 101 m with the brake, 472 m without |
| Side wind of 20 km/h, the limit in the Twin II manual | Lands and stays within 8 degrees of its track |
| Resting on the ground | On the main and nose wheels, one wing down, still |
| Flying too close along a hillside | The wing tip touches first and breaks |
| Automatic pilot at LFNL in the game, usual weather with thermals and cumulus | Touches at 79 km/h, sinking at 1.6 m/s, and stops on the centre line after 160 m |

The places and sizes of the wheels were measured on a drawing of the Twin II, assumed to be the same.

What needs a pilot's judgement, because no published value was found: how stiff and strong the wheels are, how well the brake works, and how much grass slows and holds the glider. They are marked "estimated" in `crates/soaring-core/src/glider.rs` and `ground.rs`.

**Found and corrected, 2026-12-28,** by flying all 108 gliders as nobody should, with every control thrown about at random. In still air, a glider can only lose energy, whatever its pilot does. It held in 324 flights high up, but not near the ground:

| What went wrong | Why | Now |
| --- | --- | --- |
| One glider, standing on its wing tip, was flung away at 18 m/s | The flow around the mirrored wing had no limit close to its vortices | They have a core of 5% of the span, as those of the tug |
| Lowering the wheel after a landing on the belly threw the glider up by almost 3 m | The wheel appeared inside the ground, like a pressed spring | It stays in until there is room for it |
| Wrecks bounced up to 25 m high, and some never lay still | The hull was an almost perfect spring, and only the first damage counted | A crushed part gives back a tenth of its force (estimated). Each part breaks by itself, and the hull scrapes where a wheel was |

The test `wild` now watches over that.

What it does not do yet:

- **Slope and bumps** come from the relief, which has no ditches, fences or furrows smaller than about 1 m.

Sources: [CS-22](https://regulatorylibrary.caa.co.uk/2018-1976/Content/CS/CS%2022%20473%20Ground%20load%20conditions.htm) for the loads; the [Twin II manual](https://esgc.co.uk/wp-content/uploads/2014/01/Grob103_Flight_Manual.pdf) for wheels, brake and speeds; the [type certificate of the Twin III](https://www.easa.europa.eu/en/downloads/7216/en); [Wieselsberger 1922](https://ntrs.nasa.gov/citations/19930081293); Pacejka, *Tire and Vehicle Dynamics*, for tyres.

To reproduce it: `cargo test --release -p soaring-core --test landing --test wild -- --include-ignored`.

## 13. How is it flown without pedals?

The project owner found the flight "a bit weird" on a keyboard on 2026-12-24. Measurements in still air put most of it down to the controls. Rolling with the arrow keys alone at 100 km/h made the glider slip by up to 25 degrees, with the nose swinging 11 degrees the wrong way first. A real glider does this too when nobody uses the pedals. With the pedals used well, the same flight model slips by 6 degrees and the nose goes the right way.

**Proposed, 2026-12-24:** when no pedals are used, they follow the yaw string by themselves, as a trained pilot's feet do. The flight model is not changed. P turns this off, because coordinating turns is one of the first things to learn.

That was not enough: the project owner then called the keyboard "super weird and unflyable". A key is pressed or not, while a stick needs small, continuous movements, so the glider never stayed where it was put.

**Proposed, 2026-12-24:** arrow keys say where the wings and the nose should go, and simulated hands (`crates/soaring-core/src/hands.rs`) move the stick to bring them there and keep them there. Reason: a trained pilot does this without thinking, and a keyboard leaves no way to do it. The hands use the ordinary controls and the flight model knows nothing about them. The mouse and the joystick still move the stick itself.

The tests use a pretend person who sees everything a quarter of a second late and can only press or release:

| Check | Result |
| --- | --- |
| Right arrow for 0.5, 1 and 1.5 s | 11, 23 and 34 degrees of bank; nearly all of it by the time the key is released |
| One second of right arrow, then nothing for a minute | Still 22 degrees of bank, at the same speed |
| Circling at 40 degrees in rough air | Bank within 4 degrees on average, nose within 1; a key is down 2% of the time |
| Nose pulled well up, then nothing | Slows to 67 km/h, then recovers by itself |
| Down arrow held | Stalls, as it should |
| Landing with four keys, in still air and in a gusty side wind of 11 km/h | Sinks at 0.5 to 0.7 m/s |
| Landing in the game with real key presses, usual weather | Sinks at 1.5 m/s, nothing breaks |

To reproduce them: `cargo test --release -p soaring-core --test hands`.

**A fault, found and fixed on 2026-12-24.** These tests all started at 95 km/h or more. Slower, at the speeds used in thermals, the hands could spin the glider: at 81 km/h in still air, a second and a half of the right arrow, a pause, then as long of the left one, was enough. They pulled the stick to hold the nose up without regard for the stall, used full aileron close to it, and once stalled went on pulling. The flight model was not at fault, and was not changed. The hands now do what pilots are taught: lower the nose as the turn begins, stop pulling before the stall, bank gently when slow, and push when the wing stalls. They find the stall from the lift of the wing itself, for each glider and each position of the flaps.

| Check | Before | Now |
| --- | --- | --- |
| Two seconds of right arrow, a pause, two of left, at 1.15 times the slowest speed | 81 of 108 gliders dropped a wing, with a first version of the fix | None, from 1.12 to 1.7 times |
| Left and right at random for a minute, 24 times, from 78 to 113 km/h | Not tested | Never stalls, never more than 75 degrees of bank |

Still open: whether the project owner finds it flyable now that this is fixed, and what a pilot of the Twin III thinks of the glider with a real stick and pedals (question 8).

## 14. Where do trees and buildings come from?

**Decided, 2026-12-24:** trees come from the French LiDAR survey. Reason: the project owner asked for trees at low altitude and suggested it. IGN publishes the height of everything above the ground, every 50 cm, under the same open licence as the relief.

**Proposed, 2026-12-24:** buildings and high-voltage lines come from IGN's BD TOPO, which gives outlines, pylons and heights. Roofs are shaped with the LiDAR.

- **Trees.** The canopy is split into crowns: each point belongs to the treetop reached by always climbing. Each tree keeps its place, height, crown width and colour on the aerial image. On cliffs, where the height above the ground is partly that of the cliff, trees that look too high are left out. The area has 16.5 million of them, 475,000 buildings and 1,600 pylons, in 180 MB.
- **Drawing.** Trees show up to 2 km, then only the image. The measured height is real; the shape of the crown is not. How they are drawn changed with question 41.
- **Hitting them.** A tree holds the glider back and breaks it, a building stops it, and a cable breaks it. A broken wing no longer carries. How strongly each holds it back is estimated.

| Check | Result |
| --- | --- |
| Trees found around the airfield, over the aerial image | Each on its own crown, hedges included |
| Flying 10 m above a wood | Exactly the same flight as without it |
| Flying into a wood at 95 km/h | Stops after about 50 m |
| One wing tip in a tree | The wing breaks and the glider falls to that side |
| Frame time at 1600 × 900 on an RTX 3060 laptop, 80 m above the ridge | 3.7 ms, 6.3 ms at worst |

What it does not do yet:

- **Kinds of tree.** Question 32 adds pines, firs and cypresses. Outside woods, only the shape of a tree tells its kind.
- **Roofs** have their real slopes since question 42. Windows are still invented.
- **Low-voltage and telephone lines** are mostly missing. They are the ones that matter most when landing in a field, but no open data gives them all. OpenStreetMap has some (question 18).
- **Bushes under 2 m**, vines included, stay flat.
- **Wind** feels single trees and buildings since question 27, but not before it reaches them.

Sources: [IGN LiDAR HD](https://geoservices.ign.fr/lidarhd), [BD TOPO](https://geoservices.ign.fr/bdtopo). To reproduce it: `tools/terrain/scenery.py`, then `cargo test --release -p soaring-core --test obstacles`.

## 15. Where do the other gliders come from?

**Decided, 2026-12-24:** include as many gliders as possible. Reason: project owner's request.

**Proposed, 2026-12-24:** one table of published figures, `crates/soaring-core/data/gliders.csv`, with 107 gliders besides the Twin III, from the Grunau Baby to the eta. Reason: detailed data like that of the Twin III is not public for most types, while span, wing area, length, masses, best glide, lowest sink and speeds are.

Each glider is flown by the same equations as the Twin III. Its shape comes from a second table (question 21), and what is unknown from the Twin III in proportion. The `fit` example then adjusts drag, the range of speeds with little drag, and the stall until the simulated glider has the published glide, sink and slowest speed. Since 2026-12-31, a type whose polar was measured in flight follows that instead (question 52).

| Check, for every glider | Result |
| --- | --- |
| Best glide, against the published figure, for types without a measured polar | Within 3% |
| Lowest sink, for the same | Within 8%; 12% for five gliders whose published figures contradict each other |
| Slowest speed | Within 9% |
| Pushed by a gust, then left alone | Goes on flying |
| Turning with arrow keys, down to 1.15 times the slowest speed | No wing drops |

- **Flaps, wheel and water** work on those that have them. Heavier, a glider glides as well but faster.
- **How each handles,** where it is known: see question 33.
- **Published figures** are often a little optimistic, and the table keeps them as they are.

Sources: English and German Wikipedia articles on each type, which quote manufacturers and Idaflieg flight tests. Only figures were taken, no text. To reproduce it: `cargo test --release -p soaring-core --test gliders`.

## 16. How accurate are the instruments?

**Decided, 2026-12-24:** a realistic cockpit, with instruments as accurate as real ones, including their real delays. Reason: project owner's request.

**Proposed, 2026-12-24:** simulate what each instrument measures, not what it should show. Delays and errors then follow from how it works.

| Instrument | How it behaves |
| --- | --- |
| Vane variometer | 3 s late, like a Winter 5 StV with a 0.45 l flask, and stopped by its pins at 5 m/s. Compensated by a total energy probe: pulling up does not show as lift. Reads a little low in thin air. |
| Electronic variometer | 1.5 s late, with sound, and the mean over 20 s |
| Altimeter | Works from pressure, with today's setting. The needle sticks by up to 4 m, because no engine shakes it. |
| Airspeed | From the pitot tube: reads less than the true speed when high |
| Compass | The card floats, swings and tilts in the earth's field (IGRF-14). It turns the wrong way when leaving north and runs ahead when leaving south, by itself. |
| Ball, load factor, clock, outside temperature | The thermometer takes 20 s |

The test compares the field with the check values of its authors, and the delays with those above. Only the 3 s delay is a maker's figure; the others are estimated, and marked so in `crates/soaring-core/src/instruments.rs`. Dials are drawn 100 mm wide instead of 80, to be readable on a screen.

What it does not do yet: a flight computer with a map and final glide, icing, a radio, and the panel of each type.

Sources: [Winter variometers](https://www.cumulus-soaring.com/store/winter-variometers), [IGRF-14](https://www.ngdc.noaa.gov/IAGA/vmod/igrf.html).

## 17. How are mountain waves made?

**Decided, 2026-12-24:** simulate them, then their rotors too. Reason: project owner's requests.

They are too large for the simulated air, whose square is 10 km wide and stops a little above the thermals.

**Proposed, 2026-12-24:** solve them apart, over 190 km of real relief and up to 11 km high, with the linear equations that the UK Met Office uses to forecast lee waves (3DVOM). It takes less than a second. The simulated air is then drawn towards these waves above the thermals, so that ridge lift, thermals and waves meet without a border. The weather page gives the wind at 5,000 m, and the height of a moist layer where lens-shaped clouds form in the crests.

| Check | Result |
| --- | --- |
| Wide ridge, against the exact solution (Queney) | Within 12% |
| Waves trapped behind a ridge, against theory (Scorer) | 14.8 km long, theory 14.4 km |
| Around LFNL, wind from 330 degrees, 50 km/h above the thermals and 90 km/h at 5,000 m | Up to 5.6 m/s, at 1,500 to 2,000 m |
| Simulated air above 1,900 m, against the waves | Same places, correlation of 0.93 to 0.97 |
| Automatic pilot tacking in a wave with a Twin III (tried once, not kept as a test) | From 2,200 to 4,300 m in 14 minutes |
| Lens clouds in that weather | At 4,100 to 4,750 m, still, over 3% of the sky |

**Rotors, proposed, 2026-12-24.** Nothing places them. Under waves, the pressure at the ground rises and falls. Where it rises enough, the slow wind near the ground stops and turns back, and rough air forms above it. The simulated air does this by itself once it follows the waves closely enough, so it is now drawn towards them twice as fast (over about 50 s instead of 100 s). Higher up, where the waves themselves get too steep to stay smooth, they break: the change of wind with height becomes too strong for the layering of the air (Richardson number below 0.25; Miles, Howard, 1961), and the air is made rough there.

| Check | Result |
| --- | --- |
| Waves needed before the wind at the ground turns back, as pressure change over ground friction | 229; published 130 to 160 in simulations, 220 in theory |
| Without waves, or under low ones | No rotor |
| Roughness in rotors (cube root of the dissipation rate) | 0.15 to 0.3 m^(2/3)/s; aircraft measured 0.25 in breaking waves and 0.5 to 0.77 in strong rotors behind higher mountains |
| "Wave and rotor" day, 21 places along 12 km of wind through LFNL, 200 to 700 m above ground, 2 s in each | From 0.55 to 1.31 g, climb changing by up to 5 m/s, sink of up to 5 m/s |

The last line varies a lot from place to place: much of that air is only bumpy. With less wind (30 km/h, 80 at 5,000 m) it stays between 0.76 and 1.22 g. The strongest rotors of high mountains are rougher than anything here, so nobody should learn from it how bad a rotor can be.

What it does not do yet, or not well:

- **Violent rotors,** as above. Eddies smaller than a cell of the simulated air are only added as gusts.
- **Mountains further away** than about 95 km, such as the Alps and most of the Massif Central, are left out.
- **Shade** of lens clouds on the ground.

Sources for rotors: [Vosper, Sheridan and Brown 2006](https://www.chem.pmf.hr/_download/repository/Vosper_QJ2006_separation_rotor.pdf) for when they form, and [Strauss and others 2015](https://pmc.ncbi.nlm.nih.gov/articles/PMC4810356) for measurements by aircraft. To reproduce it: `cargo test --release -p soaring-core --lib rotors -- --include-ignored`, then the same with `waves_break`.

Sources: Vosper 2003 (Q. J. R. Meteorol. Soc. 129) and [Sheridan and Vosper 2006](https://www.atmos.albany.edu/facstaff/rfovell/NWP/sheridan-vosper-2006.pdf) for the method, and [a comparison of 3DVOM with measurements](https://www.mdpi.com/2073-4433/8/1/24/htm). To reproduce it: the `wave` example of `soaring-core`.

## 18. What comes from OpenStreetMap?

**Decided, 2026-12-24:** use it where it adds something; the project owner left the choice open. IGN stays the source for trees and buildings, because its LiDAR measured them, with heights that OpenStreetMap rarely has.

It adds, around LFNL: 8 windsocks, 7 runways, 742 masts, 116 water towers, 32 wind turbines, 13 chimneys, 7 windmills and 302 small power lines. All are solid. Flights can start from these runways.

- **Licence.** The ODbL asks that a database derived from it stay under the ODbL. So it is kept in a file of its own, and credited in the game.
- **Estimated:** heights that the map lacks, and the poles of small power lines, 10.5 m high.
- **Not complete.** A field without a line on the map may still have one. Wind turbines do not turn.

## 19. What does the menu offer?

**Decided, 2026-12-24:** a real game menu. Reason: project owner's request. It has pages for the glider with its polar and load, the weather, the airfield and start, settings, controls and credits, and a pause menu. It works with the keyboard or the mouse. It exists in French and English (question 20).

**Changed, 2026-12-29:** its pages are redesigned (question 47).

## 20. How are languages prepared?

**Decided, 2026-12-24:** prepare the simulator for several languages. Reason: project owner's request.

**Proposed, 2026-12-24:** the words are in English in the code, and each other language is one file, `game/languages/<code>.po`. This is the format of gettext, which Godot reads and which free tools such as Poedit and Weblate can edit. French is complete. The first time, the simulator takes the language of the computer; it can be changed at once in the settings.

- **Adding one:** `python3 tools/words.py new de` writes a file with every word to translate.
- **Checking:** `python3 tools/words.py` lists the words that are missing or no longer used in each language. It must find nothing.
- **The dials** keep their usual marks, as real ones do.

The French has not been read by anybody but its author, which is a program. A glider pilot should check its terms.

## 21. Where do the looks of gliders come from?

**Decided, 2026-12-24:** each glider should look exactly like the real one. Reason: project owner's request; until then, all had the outline of the Twin III or of a made-up single-seater.

**Proposed, 2026-12-24:** one table, `crates/soaring-core/data/shapes.csv`, holds the plan of the wing, the outline of the hull from above and from the side, the canopy, the tail, the dihedral, the winglets and typical colours of each type. The game builds the model from it, and the flight model takes the same wing, hull and tail. After this change every glider still has its published glide, sink and slowest speed (question 15).

| How the shape was found | Gliders |
| --- | --- |
| Measured on a three-view drawing with a free licence | ASK 21, Discus, Foka 4, Grunau Baby, Squale, Bijave, SGS 2-33, SparrowHawk and Twin III |
| Hull measured on a drawing of a close relative | H 301 Libelle (from the H 201), Twin Astir and Twin II (from the Twin III) |
| Estimated from photographs and general appearance | All the others |

- **"Exactly" is not reached** for the estimated ones. Each has the right character: position of the wing and tail, canopy, proportions. But parts may be wrong by some centimetres, and sister types share a hull. The glider page says which kind each one is.
- **Tails are better known** since 2026-12-31: those of 78 types were measured on drawings, and 12 more are those of a sister type (question 52). The page of each glider says so.
- **To improve one,** measure a drawing and change its line in the table. No code changes.
- **Ready-made models** exist, for example in FlightGear, under the GPL. The licence (question 5) now allows them, if theirs is "2 or later" or 3. They cover few of these types.
- **Colours** are typical ones. The letters on the fin are invented.
- **Wings bend** in the flight model too since question 27, but don't twist.

Checks: the volumes of the tails (area times distance, compared with the wing) fall in the usual range for every type, 0.33 to 0.78 for tailplanes and 0.013 to 0.035 for fins, which would not happen if the proportions were far off. Pictures of all types were looked at from the side, and of some from other angles and beside photographs.

## 22. How are real controls connected?

**Decided, 2026-12-24:** a page in the menu to set up stick, pedals and airbrake lever. Reason: project owner's request, to fly from a real cockpit.

**Decided, 2026-12-25:** the simulator and its documents are for any cockpit, screen and headset, and describe no particular installation. Reason: project owner's request, as anyone could use it.

**Proposed, 2026-12-24:** the player moves each control when asked, and the simulator finds out which device and axis it is, which way it goes and how far. Nobody has to know the number of an axis or to leave the seat.

- **Which axis:** the one that goes to both sides of its rest as the control does, not the one that moves most. Otherwise the toe brakes of pedals would be taken for the pedals.
- **Levers are silent** until they first move. Godot then says 0, which would be half open, so a silent lever counts as closed.
- **Equal boards** are told apart by their order. When one of two is missing, neither is used until it is back, rather than taking the airbrakes for the stick. Already in flight, the other goes on working.
- **Unplugged stick:** the simulated hands of the arrow keys hold the glider.
- **Trimming** with a button moves the trim at once, but the pull it replaces fades only as the hand lets go, so the nose doesn't jump.

Checked with a simulated cockpit whose sensors tremble, work backwards or use half their range: `godot --headless --path game -s tests/controls.gd`. It has not been tried with a real device yet.

Still open:

- **Forces.** The stick doesn't get heavier with speed. That needs a stick with motors.
- **Identical boards** that swap places after being plugged in differently: only the player can notice.

## 23. What does a television in front of a real cockpit show?

**Proposed, 2026-12-24:** the landscape without the drawn cockpit, with the yaw string, and a row of large dials across the bottom or the top: airspeed, two variometers, altimeter, compass and slip ball. Reason: the dials of a real cockpit usually don't work on the ground, and a drawn cockpit inside a real one is confusing. A dial takes 24% of the height of the picture. On a large television across a room, it looks like a small real dial, 57 mm wide, on the board.

**The view cannot be both life size and wide.** Such a television covers only about 18 degrees of what the pilot sees from top to bottom, and 32 across. In life size, a runway looks as far as it is, but almost nothing shows to the sides. At 45 degrees, there is more to see, but everything looks 2.6 times smaller, so further away. The settings page shows this figure for any screen, and the player chooses. Only VR gives both.

## 24. How does it run on Windows, and in VR?

**Decided, 2026-12-24:** Linux and Windows are both supported. Reason: project owner's choice.

**Proposed, 2026-12-24:** `tools/package.py` makes a folder with the program, the simulation and the terrain. It is built on Linux, in a container, with no need of a Windows computer. The tests of the simulation and of the controls also run there as Windows programs, under Wine.

| Checked under Wine | Result |
| --- | --- |
| 97 tests of the simulation, built for Windows | All pass |
| Controls test in Godot for Windows | Passes |
| Preparing the air over the real terrain, then flying | Works |

**Not checked:** a real Windows computer, its graphics driver, and real devices there.

**Decided, 2026-12-24:** VR is supported now. Reason: project owner's request.

**Proposed, 2026-12-24:** a tick in the settings starts the game again in the headset, through OpenXR, the standard that SteamVR, Monado and most headsets share. Without a headset, the game says so and goes on with the screen.

- **Vulkan first, then Direct3D 12** on Windows, because Microsoft's own OpenXR refuses Vulkan.
- **Menu and messages** float on a panel 1 m away. The mouse works on it.
- **The window shows what the pilot sees,** for an instructor.
- **The clouds are worked out once** for both eyes. They are too far away for the eyes to tell the difference, and it saves half the work.
- **The flight stops** while the headset is off.

Time to draw both eyes on a laptop with an RTX 3060, without clouds. Many headsets show 90 pictures per second, which leaves 11.1 ms for each:

| | 1440 × 1440 per eye | 2016 × 2016 per eye |
| --- | --- | --- |
| Low along the ridge | 8.9 ms | 11.8 ms |
| Low and fast | 6.9 ms | 8.3 ms |
| 1,500 m up | 3.0 ms | 4.2 ms |

**Checked** on Linux, with the simulated headset of Monado: starting again, menu, flight, clouds, wind, outside view, pause, and no headset at all. **Not checked:** a real headset, Windows, SteamVR, Direct3D 12, and whether it is comfortable. So the test of question 4 is still to be done.

What is known about Windows Mixed Reality headsets:

- Microsoft removed the program they need from Windows 11 version 24H2. Up to 23H2, and on Windows 10, it still works where it was already set up, but its support ended on 1 November 2026.
- From 24H2 on, the free [Oasis driver](https://store.steampowered.com/app/3824490/Oasis_Driver_for_Windows_Mixed_Reality) makes them work with SteamVR. It needs an NVIDIA card or a recent AMD one.
- Microsoft's own OpenXR only accepts DirectX, while the game uses Vulkan. SteamVR accepts Vulkan, and works in both cases above.

## 25. How is the wind shown?

**Decided, 2026-12-24:** as threads that flow smoothly, as on weather sites such as Windy, instead of a grid of arrows. Reason: project owner's request.

**Proposed, 2026-12-24:** 2,600 threads for about 3 km around the glider, closer together near it. Each is carried by the simulated wind, shows its last 12 seconds, and fades in and out. Red rises, blue sinks, white does neither. They move three times faster than the air: at its true speed, the eye hardly sees them flow. So they show where the air goes, not how fast a balloon would drift.

A test compares them with the air: they follow its mean speed within 0.4 m/s. They cost 0.6 ms per picture on a laptop with an RTX 3060.

They show more than a pilot can see. They are for learning, and off by default.

## 26. How are versions published?

**Decided, 2026-12-24:** the source is public, a version tag builds and publishes the game, and versions follow [Semantic Versioning](https://semver.org). Reason: project owner's request.

**Proposed, 2026-12-24:** GitHub does the work. Each change is checked on Linux and Windows. A tag such as `v0.2.0` also makes both packages, starts them, and publishes them with what `CHANGELOG.md` says. The steps are in `CONTRIBUTING.md`.

- **Below 1.0.0**, a new middle number means that something may stop working as before, such as saved settings.
- **Terrain** is not made there: it takes hours and 4.5 GB. It has its own release, made only when the terrain changes. The second one, of 26 December 2026, adds the kinds of trees of question 32. The third one, of 29 December 2026, adds the trees, buildings, hedges, roads, water and vineyards of questions 41, 42 and 46.
- **Two sizes of terrain.** GitHub takes files up to 2 GiB. The game comes with images of 1.7 m per pixel for the whole flying area. Trees, buildings and 0.9 m images reach 15 km from the airfield, and 0.2 m images 2.5 km. The rest is a second download.
- **Linux** is built on Ubuntu 22.04, so it runs on systems from 2022 on. **Windows** is built on Fedora, because the library made with the tools of Ubuntu 22.04 and 24.04 doesn't load. It is then started on a real Windows.

Still open: **signing** the Windows program, so that it doesn't warn. It takes a certificate, which costs money or an application as an open-source project.

## 27. What makes it more fluid and more real?

**Decided, 2026-12-25:** make the game more fluid without losing quality. Then add wind disturbed by woods and buildings, flexible wings, finer air, a yaw string that looks like wool, and a real sky and haze. The free camera becomes the centre of what is worked out. Reason: project owner's request. Longer shadows, finer ground close up and more kinds of trees are left out for now, because the project owner is worried about their cost. (They came later the same day, with levels of quality in the menu: question 32.)

**Decided, 2026-12-30:** the free camera freezes time. Reason: project owner's request, who saw clouds go faster when the camera did. The simulated air had followed the camera, and each time that it had to hurry, its clock went on by as much as it had worked out. Now the air stays with the glider, with its clouds and its clock. If the camera goes more than 2 km away, a copy of the air on cells twice as wide goes with it and tells the threads and the windsocks there how the wind blows. The copy takes an eighth of the memory of the air itself, and no time passes in it. The glider has nothing to wait for any more when the pilot comes back. In a replay, time goes on, and never faster because of the camera.

Measured in the same flight, on a laptop with an RTX 3060 and a screen of 3840 × 2400, with wind threads:

| | Before | After, with everything below |
| --- | --- | --- |
| Usual view, 64° | 72 pictures per second, 7.3% late | 132, none late |
| Zoomed in, 15° | 19 per second, all late | 113, 0.3% late |
| Memory of the graphics card, zoomed in | about 6.7 GB | 4.0 GB |

Late means later than a 60 Hz screen allows. Two causes made most of the difference:

- **The map of cloud shadows** was given to the shaders again at each picture, so the engine prepared every tile of terrain again. Now it is given only when it changes.
- **A zoomed view** loaded detail all around the camera. Now it loads its extra detail only where it looks.

**Proposed, 2026-12-25:**

- **Sky and haze** come from the light that air and haze scatter, after Hillaire (2020), worked out away from the display in 10 ms whenever the sun or the camera has moved enough. The haze lies below the inversion. The brightness of a clear sky is 14 to 19% off the standard of the International Commission on Illumination on average, and far hills melt into the horizon within 2%. The visibility is chosen by the player.
- **Wind near the ground.** Each tree and building up to 700 m up the wind slows it, on a grid of 5 m that is worked out again every 100 m, in 65 ms, in the background. Behind rows of trees, it is on average 3 to 7% of the open wind away from what farmers measured.
- **Wings** swing as beams. The slowest swing is set from measurements, 2.4 Hz at 18 m and 2.5 Hz at 15 m. The next ones then fall within 15% of those measured on a JS1, or 20% with its water. For wood and metal it is estimated.
- **Finer air:** cells of 24 m instead of 32 m, in a square of 6 km instead of 10 km. It keeps up with real time on that laptop, with little to spare, and a new day takes about two and a half minutes to prepare.

Left out, and why:

- **Wings don't twist.** No measurement of their stiffness was found for these gliders.
- **The wind doesn't feel an obstacle before it reaches it,** and doesn't turn back right behind a wall. That needs the pressure, which costs much more.
- **The threads don't show the wind behind trees.** Their air has cells of 64 m. Windsocks close to the glider do feel it.
- **Haze has no shadows of single clouds or mountains.** Since 2026-12-28, it gets less light under a closed sky ([question 44](#light-under-a-closed-sky)).

**Found and corrected, 2026-12-28:** single pictures came late, about every two seconds, on a day like any other. The time that the longest calls took, in flights of a minute at 3076 × 1283 on a laptop with an RTX 3060:

| | Before | After |
| --- | --- | --- |
| The flight, usually 0.12 ms | 7 to 9 ms | 0.6 to 0.9 ms |
| The sky, usually 0.3 ms | 10 to 18 ms | 3 to 4.5 ms |
| Calls for the clouds of more than 1.5 ms in a minute | 36 | 1 or 2, one of them at the start |

- **A new picture of the cumulus is a block of 16 MB,** which the engine only takes as a whole: 3 ms, or 10 and more when it needs new memory. Now a slice goes to the graphics card at each picture, into blocks that are used again. This goes through a lower interface of the engine. At the start, the game tries it with a tiny block, and works as before if that does not come back right.
- **The simulated air gave memory back while the game waited for it.** Now it does so afterwards.
- **The average light below each layer of cloud,** 2.5 to 5 ms, was worked out between two pictures. Now that is done in the background, with their shade.

**Found and corrected, 2026-12-28:** one picture in a hundred still took 11 ms instead of 7, in small groups every 1.3 to 2.1 s. The graphics card has nothing to do with it. Everything that the game does on the processor took three to six times as long in them. Its main thread did not wait for a core, and the clock did not slow down: it waited for the memory.

The simulated air does a step every one or two seconds, on four threads. Some parts of a step compute little, but read and write the whole air: the pressure, and what draws the air towards the weather around it. While four threads do that, a jump to another place in the memory takes others 100 to 220 ns, instead of 13. The parts that compute much are gentler, though they take longer.

Now a single thread does those parts, if there is time for that. The same air comes out, bit by bit. If the glider would have to wait for the air, all threads help again. Two flights of half a minute each, in turns, at 3076 × 1283 on the same laptop:

| | Before | After |
| --- | --- | --- |
| Pictures that take more than 9 ms, of about 4,300 | 60 and 76 | 8 and 14 |
| One picture in a hundred takes | 9.9 and 10.9 ms | 7.9 and 8.7 ms |
| One in a thousand | 17.5 and 16.1 ms | 10.4 ms |
| The same in the finest air, with cells of 24 m: more than 9 ms | 204 and 222 | 30 and 131 |

The air kept up with real time in all of them. Fewer threads for everything would be smoother still, but then it does not: two reach 0.94 of real time, one 0.61.

To reproduce it: `godot --path game --gpu-profile -- --fly --start=high --measure=60 --table=times.csv`. This tells what the graphics card does longer in slow pictures, and writes how long everything took in each.

Sources: [Brandle and Finch, How Windbreaks Work](https://www.env.nm.gov/wp-content/uploads/sites/2/2017/02/How_windbreaks_work.pdf) for the wind behind trees; [Rossouw 2007](https://repository.nwu.ac.za/bitstreams/894347df-f4b2-4f89-ad39-7cfa34fe0760/download) for the wings of the JS1, [van Zyl](https://researchspace.csir.co.za/bitstreams/704bd8ea-4a68-4fd6-aaee-b3ab12f849ba/download) for their damping and [Schwochow 2025](https://www.dlr.de/en/ae/latest/technical-articles/the-flutter-problem-with-swept-back-flying-wings-investigations-on-two-extravagant-aircraft-designs-from-today-and-80-years-ago) for gliders of 15 m; CIE S 011 for the clear sky. To reproduce it: `cargo test --release -p soaring-core --lib`, with `sky`, `shelter`, `bending` or `yarn` after it, and the options `--fly --measure=12` of the game for the speed.

## 28. How do gliders leave the ground?

**Decided, 2026-12-25:** by winch and behind an aeroplane, in version 0.1.0. Reason: project owner's request. They had been postponed the day before, so that flying came first.

**Proposed, 2026-12-25:** the cable is simulated as a chain of masses with its own weight and drag, and only its pull acts on the glider, at the hook where it really is. So a nose that rises too fast, a weak link that breaks and a rope that goes slack need no rule of their own.

- **The winch** pulls with a chosen force, as modern ones do, and eases off when the glider gets too fast.
- **The aeroplane** is a Robin DR 400 with 180 horsepower, common in French clubs. Its drag, power and lift follow its flight manual. Its pilot flies a wide circuit above the airfield, and lets go of a glider that pulls its tail too far.
- **With the keyboard,** simulated hands follow the launch until a key is pressed.

| Compared with | Published | Simulated |
| --- | --- | --- |
| Winch, 1,000 m of cable, ASK 21 of 510 kg, no wind: height | 439 m | 396 m |
| The same: time | 33 s | 30 s |
| Aeroplane alone: climb at sea level | 7.2 m/s at 115 km/h | 6.9 m/s at 118 km/h |
| Its take-off run with a glider of 300 kg | 225 m | 206 m |
| Its take-off run with a glider of 600 kg | 330 m | 277 m |

The published launch by winch is itself a simulation, and the figures of the aeroplane come from its flight manual.

At LFNL, there is room for 540 m of cable. A Twin III gets to 163 m there in calm air, 209 m against 18 km/h of wind, and 283 m against 36 km/h. In such a wind it takes cable back from the drum, like a kite.

What is not there: a winch driver who makes mistakes, a car that brings the cable back, other gliders waiting, and engine noise. How the winch eases off and gives cable back, and the size of the circuit are estimated.

Sources: [Santel, numerical simulation of a glider winch launch](https://www.pas.rochester.edu/~cline/FLSC/21179423-Numeric-Simulation-of-a-Glider-Winch-Launch.pdf), [flight manual of the DR 400/180](https://cockpitseeker.com/wp-content/uploads/goodies/ac/DR400/POH_DR400-180.pdf), and the [table of weak links of the British Gliding Association](https://www.gliding.co.uk/wp-content/uploads/sites/3/2015/04/1430312153_weaklinks.pdf). To reproduce it: `cargo test --release -p soaring-core --test launch -- --nocapture`, and the `launches` example for each runway of a terrain.

## 29. How are flights kept and shown again?

**Decided, 2026-12-25:** flights are recorded and can be shown again, and IGC files can be brought in. Reason: project owner's request.

**Proposed, 2026-12-25:** what is kept is where the glider was and how it moved, not what the pilot did. Doing the same again would never give the same flight, because the air takes the time that the computer has. So a replay is exact, to less than a millimetre and 0.2 degrees, and stays so when the simulation changes. An hour takes 5 MB. The air around it is worked out again from the same weather, so its clouds are alike but not the same.

Each flight also makes an IGC file, for other programs. It says that the flight was simulated, has no signature, and so cannot pass for a real one.

An IGC file only holds places and times, once every few seconds. The rest is worked out from them:

- **The bank** from the turns, and the nose from the climb.
- **The wind** from the circles: the ground speed is highest with the wind and lowest against it. Between circles, it comes from the weather of that day, corrected by what the last circles said.
- **The lift** from the climb, the change of speed, and the sink of that glider at that speed and bank.

A simulated flight that goes through an IGC file and back stays within 1.5 m, 3 degrees of bank and 5 km/h. The lift differs by 0.06 m/s on average. If the weather service is wrong about the wind by 7 m/s, the wind found is off by 0.24 m/s on average.

**Not checked:** a file from a real flight recorder. The rules of the format were followed, and damaged files are refused, but every maker has its own habits. The comparison of the lift with real flights (A8) can now be done, but hasn't been yet: it takes flights made around LFNL.

To reproduce it: `cargo test --release -p soaring-core --test recording -- --nocapture`.

## 30. Where does the weather of a real day come from?

**Decided, 2026-12-25:** the weather of a real day can be used. Reason: project owner's request.

**Proposed, 2026-12-25:** from [Open-Meteo](https://open-meteo.com), which gives the forecasts of the national weather services for any place, at all heights, without an account, from 2022 up to 15 days ahead. Its [data](https://open-meteo.com/en/licence) are under the CC BY 4.0 licence, and [asking for them](https://open-meteo.com/en/terms) is free for uses that earn nothing.

- **Wind, temperature and moisture** at 15 pressures, hour by hour, replace the simple curves behind the sliders. The simulated air is drawn towards them above the thermals, and makes its own thermals, clouds, waves and rotors below. At first, only the hour of the start was used; since question 34, the others follow during the flight.
- **High clouds** weaken the sun, and are drawn since question 32.
- **What is sent:** a place, to 0.01 degrees, and a date, and only when the player asks. Answers are kept on the computer.

Checked with 14 June 2025 at LFNL, a hot blue day with wind from the south above. Over flat grass, the simulated wind stays within 1.3 m/s of the forecast at all heights. Thermals still have half their strength at about 1,250 m, where the service has 1,180 m of mixed air. The sky stays blue, as forecast.

**Still open:** the service belongs to somebody else. If it stops or changes, real days stop, and the rest goes on. A game that earns money would need another agreement.

To reproduce it: `cargo test --release -p soaring-core --test real_day -- --include-ignored --nocapture`.

## 31. What do the lessons teach?

**Decided, 2026-12-25:** there are prepared lessons. Reason: project owner's request.

**Proposed, 2026-12-25:** nine, from the easier to the harder: speed, turns, stall and recovery, thermal, aerotow, winch, circuit and landing, a broken cable, and a landing in a field. Each has tasks that watch the flight and give marks, with one piece of advice for each thing that went wrong. Speeds follow the glider that is flown. The lesson on landing in a field finds open country around the airfield by itself, wherever the terrain is.

Simulated students take each lesson in the tests, with the keys that players have, good ones and bad ones. The good ones pass, and the bad ones hear why they don't.

**What needs an instructor's judgement:** the limits between good and not, which are estimated, and the wording of the advice. They are in `crates/soaring-core/src/lessons.rs`. Lessons are no official training (see question 2).

## 32. What makes the landscape and the whole sky look more real?

**Decided, 2026-12-25:** draw the ground finely close up, shadows of trees and buildings, more kinds of trees, and far and high clouds. Reason: project owner's request, who also suggested levels of quality in the menu for what is heavy. This replaces what question 27 left out.

**Proposed, 2026-12-25:**

- **Ground close up.** Up to 350 m, photographs of six materials add what is too small for the aerial image, which keeps its colours. The land cover chooses among meadow, field, wild ground, ground under trees, asphalt and bare ground. Up to 42 m, blades of grass can be added. Runways are mown shorter. Heights and number of the blades are estimated.
- **Shadows.** Trees, buildings and pylons cast them, up to a distance that is chosen in the menu. The aerial images already hold the shadows of the hour when they were taken. Where the image is dark, a new shadow darkens it less, so they are not counted twice, but the old ones stay.
- **Kinds of trees.** Pines, firs and mixed woods come from IGN's forest inventory, [BD Forêt](https://geoservices.ign.fr/bdforet). Outside its woods, narrow trees more than 6 m high are taken for cypresses. The share of pines in mixed woods, 30 or 70%, is estimated. Terrain made before has no such map and keeps leafy trees.
- **Far clouds.** The simulated square repeats every 10 km, and the same clouds stood in rows. Copies more than 6 km away are now moved by up to 2.4 km, each its own way, and some lose their smallest clouds. Shadows move with them. Nothing changes near the glider, where clouds must stand on top of their lift.
- **High clouds** of a real day, and those of middle height, are drawn where the air is moistest above 8,000 m, and between 3,000 and 8,000 m. They cover as much of the sky as the weather service says, within 3 points, and drift with the wind there. **Their shapes are made up:** no service gives them. This is the only exception to "clouds are never placed by hand": they are far above the thermals, give no lift, and only weaken the sun.

The same flights with the published version 0.1.0 and with all this, at 3840 × 2262 and the usual settings, on an RTX 3060 laptop:

| | 0.1.0 | Now |
| --- | --- | --- |
| Final approach | 76 to 82 pictures per second, 0.2 to 0.7% late | 71 to 76, 0.2 to 1.9% late |
| On the ground behind the winch | 89 per second, 0.4% late | 78, 1.3% late |

Late means later than a 60 Hz screen allows. What each part costs there:

| | Time for each picture |
| --- | --- |
| Ground close up | 0.4 ms on final approach, 1 ms on the ground or low over a wood |
| Blades of grass | 1.7 ms more on the ground |
| Shadows up to 1 km | less than 0.3 ms |
| Far clouds moved | 0.4 ms |
| High clouds and clouds of middle height | 0.1 ms |

The menu can turn off the detail of the ground and the shadows. The clouds need no level of their own.

Two things pay for part of it. The slower way of drawing the ground is kept for the tiles close to the camera, because it costs time even where it shows nothing more. And on screens with more than 1,800 lines, the picture of the clouds grows no more: they take a third less time than in question 11, and look the same.

**How to measure:** this card slows down by about a tenth once warm. The first figures came from a cool one and hid that 15 to 39% of the pictures were late. So compare versions in turns, several times, and settings within one run.

What it does not do yet, or not well:

- **Cypresses and trees along roads** are told from their shape only, and other kinds outside woods not at all.
- **High clouds are flat sheets,** though in several layers whose shade moves [since 2026-12-28](#several-layers-from-the-air).
- **The haze is shaded** by all of them as if they were the same everywhere, [since 2026-12-28](#light-under-a-closed-sky). No single shadow or ray of sun shows in it.

Sources: [ambientCG](https://ambientcg.com) for the photographs, in the public domain; IGN BD Forêt under the Etalab 2.0 licence; [Open-Meteo](https://open-meteo.com/en/docs) for the heights between which it counts high clouds. To reproduce it: `tools/ground.py`, `tools/terrain/scenery.py woods`, and `godot --path game -- --fly --photos=<folder>`.

## 33. How does each glider handle?

**Decided, 2026-12-25:** give each glider its own handling. Reason: project owner's request. Until then, all of them rolled and stalled like the Twin III, in proportion to their size.

**Proposed, 2026-12-25:** a table of what test pilots measured or reported, `crates/soaring-core/data/handling.csv`: how fast it rolls for 20 gliders, how it stalls for 24, and how far the controls move for 11. Since 2026-12-31, it has 24 that roll and the ailerons of 21. The `fit` example then finds the strength of the ailerons and the travel of the elevator that give the same. A glider that isn't in the table gets the middle of those that are.

Stalls and spins themselves come from the physics, and four things in it had to change:

- **A stalled wing** now pushes as measured on plates at large angles (Lindenburg). It pushed up to 15% too hard before, and a wing that pushes too hard when stalled never starts to spin.
- **Tails stall too,** in the same way, and the elevator and rudder lose part of their effect at large angles.
- **The slow air behind a stalled wing** reaches the tail, as measured by NACA. A high tail stands in it, a low one below it.
- **The centre of gravity** has its height from the masses of wings, pilots and hull. It was guessed before.

How far a glider goes into the stall depends mostly on its elevator: some can hold the wing well past its greatest lift, others can't quite reach it. That is why a Discus sinks away with the stick fully back while others drop a wing. Where the travel of the elevator is published, the angle at which the tailplane is fixed to the hull is found instead, as makers hardly ever publish it.

| Check | Measured or reported | PicSim |
| --- | --- | --- |
| Roll from 45 degrees on one side to 45 on the other, 24 gliders | 3.0 to 6.5 s | The same within 6% |
| Stick held fully back, 14 gliders said to sink gently | Wings held, nose near the horizon | At most 6 degrees of bank |
| The same, 4 gliders said to drop | A wing or the nose falls | 49 to 74 degrees of bank |
| Shaking before the stall, 22 gliders | From 1 to 8 km/h before | From 1 to 19, most of them 5 to 10 |
| ASK 21, weight less than 315 mm behind the leading edge | Doesn't spin, only spirals above 110 km/h | The same up to 330 mm |
| The same, two pilots and ballast in the fin, from 343 mm on | Goes on spinning | The same from 343 mm on |
| Its airspeed indicator then | 56 to 74 km/h | 73 to 74 km/h |
| Its nose, on average | 40 to 50 degrees down | 47 to 49 degrees down |
| How fast it turns | 90 to 140 degrees per second | 104 to 115 |
| Height lost in a turn | 46 to 79 m | 71 to 78 m |
| Its recovery, alone and light | Half a turn to three quarters | Less than half a turn |
| Its recovery, heavy, after ten seconds | Up to a turn and a half | 1.4 turns |

Before a stall the glider now shakes: one hears it, and on a screen the view trembles. On a headset it doesn't, because it would make people sick.

**Found and corrected, 2026-12-28:** a spin that went on was twice as fast as a real one. The ASK 21 went at 130 to 155 km/h, too steep and hardly stalled. To find out why, each part was compared alone with a measurement, and only then the whole with the spin tests:

| Part | Measured | Before | Now |
| --- | --- | --- | --- |
| Stalled wing that turns on a balance: error of its rolling moment, compared with the moment | NACA, 1937 | 101% | 34% |
| Resistance to rolling, at 40 to 72 degrees of attack | -0.05 to 0.07, NASA in flight | -0.28 to -0.39 | -0.11 to -0.16 |
| Roll for each degree of slip, at the same | -0.0020 to -0.0010 | -0.0009 to -0.0011 | -0.0018 to -0.0020 |
| Yaw for each degree of slip, at the same | 0.0006 to 0.0010 | 0.0009 to 0.0006 | 0.0010 to 0.0012 |
| Yaw for each degree of rudder, at 72 degrees | -0.00018 | -0.00006 | -0.00023 |
| Push that a stalled tail loses when the elevator goes up by 30 degrees, at 75 degrees of attack | 19% | 4% | 16% |
| Resistance to a quick yaw less that to a quick roll, compared with that to a quick pitch | 0.97, NASA's glider | 0.88 for the ASK 21 | 0.95 to 0.96 for the ASK 21 |

- **The dead air on a stalled wing is one body.** Each slice of the wing was computed alone. But the suction behind a stalled wing evens out along it, is flung outwards when the wing turns, and is dragged to the lee side when it slips. This was the main error: a stalled wing resisted rolling far too much.
- **The fin** now feels the whole speed of the air that comes from below, and the rudder less of it. At large angles, vortices roll over the edges of a surface as short as that, and it pushes harder.
- **A stalled elevator** does more than its area promises, because there is less dead air behind a bent plate. Two ways to compute it agree equally well with the measurements, which begin at 75 degrees, more than in most spins. The one was chosen with which every glider comes out of a spin of 20 seconds. With the other, 10 of 107 did not.
- **The hull** pushes along its real outline, in eight pieces. It was two points, the same for all gliders.
- **The masses:** heavy pilots now also make it slower to pitch.
- **The test flights** begin at 3,000 m, and not at sea level, where they went on below it. In thinner air spins are slower and flatter. This height is estimated: the report on the ASK 21 does not give its own. The pilot now pushes until it no longer turns, as taught.

All gliders were then fitted again. Their glide, their roll and their stall hardly changed. The forces take 5 to 10% longer to compute: at most a microsecond more, of about ten.

Players notice less of it than the table says, because their gliders have the middle balance, where most don't spin for long. When it is held for 20 seconds, the ASK 21 now makes 134 km/h instead of 156 during the last ten, and 8 of 107 types spin slowly then instead of 4. With tails of their real size, since 2026-12-31, it makes 139 km/h, and 3 types spin slowly then.

What it does not do yet, or not well:

- **Coming out of a long spin takes too long** when the ASK 21 is heavy and its weight far back: 2.3 turns after half a minute, where the real one needs one and a half at most. At 430 mm, further back than the 406 mm that its maker advises for training, it does not come out within 15 seconds.
- **With one light pilot,** the ASK 21 only spins slowly from about 430 mm on. The real one does from 381 mm. Before that, it spins steeply or goes into a spiral dive.
- **The nose does not swing enough.** In the real tests it rose and fell by 15 to 30 degrees, once in one to three turns. Here a slow spin becomes steady.
- **The DG-500 and the DG-600** need 4 to 5 seconds to come out of a spin of ten seconds, and the DG-500 needs 14 after one of twenty. We found no measurements of the real ones. Half of all types need 1.2 seconds or less.
- **The balance is always the middle one.** Most gliders then turn a spin into a spiral dive, as their manuals say, but a player cannot move the weight back.
- **The Twin III** stalls more roughly than reported when the stick is held fully back for long: it drops a wing by 44 degrees. With its tailplane fixed at 1 degree instead of 0, it would sink away gently, but then never spin for long. How it is fixed on the real one was not found.
- **The PIK-20** shakes only 1 km/h before its stall, where pilots felt it at 4.
- **14 types,** such as the DG-500 and the L-13, cannot quite reach the stall that the others have, even with the elevator going up by 32 degrees, the most that we allow.
- **Forces on the stick** are not simulated: only a stick with motors could return them.
- **84 gliders** have no known way to stall, and are given the middle one.
- **The PIK-20, the ASW 17 and the first Janus and Jantar** were measured in versions a little different from ours.

Sources, from which only figures were taken: E. Laurson and H. Zacher, [Flugmessungen an 35 Segelflugzeugen und Motorseglern](https://ts.ostiv.org/index.php/op/article/view/1770), and H. Zacher's [tests of 1965](https://ts.ostiv.org/index.php/op/article/view/1576), OSTIV; D. B. Janzen and C. J. Precourt's spin tests of the ASK 21 for the US Air Force, in [Technical Note 4b](https://www.alexander-schleicher.de/wp-content/uploads/2015/02/210_TM04B_E_HB.pdf) of its maker; R. H. Johnson's [test of the Twin III](https://www.aeroclubprealpivenete.it/wp-content/uploads/2015/03/Flight-Evaluation-Grob-Twin-III-Acro.pdf) and others in Soaring magazine; flight and maintenance manuals of the makers, named in the table; English Wikipedia for the whole tailplanes; C. Lindenburg, [Investigation into rotor blade aerodynamics](https://publications.ecn.nl/ECN-C--03-025), ECN, 2003; A. Silverstein and S. Katzoff, [NACA Report 648](https://ntrs.nasa.gov/citations/19930091726), 1939. For spins: M. J. Bamber and R. O. House, [NACA Technical Note 612](https://ntrs.nasa.gov/citations/19930081413), 1937; A. G. Sim, [NASA TP-3022](https://ntrs.nasa.gov/citations/19910000766), 1990, a glider flown fully stalled; M. Maisel, G. Laub and W. J. McCroskey, [NASA TM-88373](https://ntrs.nasa.gov/citations/19870005749), 1986; H. Winter, [NACA TM 798](https://ntrs.nasa.gov/citations/19930094619), 1936. To reproduce it: `cargo run --release -p soaring-core --example handling`, then `cargo test --release -p soaring-core --test handling --test spinning`.

## 34. How does the weather change during a flight?

**Decided, 2026-12-25:** the weather changes during the flight. Reason: project owner's request. Until then, only the sun moved: the wind, the high clouds and the waves stayed those of the start.

**Proposed, 2026-12-25:** the weather is known at some hours, and changes steadily between them. For a real day, these are all the hours of the weather service. For a day of one's own, the weather page has a second column: the wind, the clouds far above and the pressure 1 to 4 hours later. Two ready-made days use it, "The wind gets up" and "A front comes near".

Only the air far around is told to change. What becomes of the thermals, cumulus, ridge lift and rotors is worked out by the simulated air:

- **The wind** changes at all heights at once, as the pressure that drives it does. Friction, hills and thermals do the rest.
- **Temperature and moisture** of a real day change at once above the thermals. Lower down, the simulated ground already warms and moistens the air, so only its averages are drawn towards those of the service, over 6 hours. Heinze and others found this long enough for the simulated air to go its own way, and short enough for a front to pass.
- **Clouds far above** take the sun from the ground, and the thermals weaken by themselves.
- **Mountain waves** are solved again for every ten minutes to come, on one processor core, and the air goes slowly from one solution to the next. So do the lens clouds.
- **The pressure** falls or rises, so the altimeter drifts away from the true height, as in a real flight.

The air prepared before the flight was the same whatever comes later. Since fronts [come from one side](#weather-from-several-places), what comes later at the airfield has already come elsewhere, so the air is prepared again if that changes.

| Check | Result |
| --- | --- |
| Wind that turns by 60 degrees and grows from 4 to 14 m/s in an hour, over flat grass, after 50 minutes | Within 0.6 m/s of the wind wanted below the thermals' top, and 0.1 above |
| Colder air, by 4 degrees in an hour | All of it above the thermals; 0.6 degrees in the low air |
| Grey sky that takes 85% of the sun, after 45 minutes | Strongest lift 1.3 m/s, instead of 6.1 in the sun |
| Wind far above that grows by 30 m/s in 6 minutes, felt every 0.1 s | No step above 0.3 m/s |
| The same weather given twice as "later" | The same air |
| Work of the simulated air, four threads of a Ryzen 5 5600H | 7 to 12% more |
| Pictures at 3840 × 2160 on an RTX 3060 laptop | 17.3 ms at most when new waves arrive. Over 47 s, 23 took more than 20 ms, against 28 in steady weather |

What it does not do yet, or not well:

- **Rain from fronts** came later: storms with question 36, and [steady rain](#the-steady-rain-of-fronts) on 2026-12-28.
- **Higher thermals after more than three hours.** The simulated air has room for the thermals of the first three hours of a real day. If they get much higher later, they are held back.
- **High clouds** drift with the wind of the moment, but their fibres keep the direction of the start, or everything far away would slide.
- **The haze** stays that of the start: weather services say little of it.
- **After midnight UTC,** the weather stays that of the last hour.

Sources: R. Heinze and others, [Evaluation of large-eddy simulations forced with mesoscale model output](https://acp.copernicus.org/articles/17/7083/2017/), Atmospheric Chemistry and Physics 17, 2017, for how a small simulation follows a weather model. To reproduce it: `cargo test --release -p soaring-core --test changing -- --include-ignored --nocapture`.

## 35. How does the weather differ from place to place?

**Decided, 2026-12-25:** the weather is local instead of the same everywhere, and there is a sea breeze. Then come the moisture of the ground by season, rain, hail, storms and other weather. Reason: project owner's request.

**Proposed, 2026-12-25:** a second, wide simulation runs beside the fine one. It covers 256 km around the glider and moves with it, with cells of 2 km and levels up to 15 km. It knows the relief, the sea and the land cover, and starts at sunrise, so the sea breeze, the breezes of slopes and the heat of the plateaus come by themselves. No place or hour of a sea breeze is written anywhere.

- **Thermals** don't fit in cells of 2 km. What they do to the air is calculated as weather models do, by the method of Holtslag and Boville.
- **The weather that is asked for is that of the airfield.** The wide simulation only says how other places differ from it. So a real day stays right where the service was asked, at every hour.
- **The fine air around the glider** gets that weather. If the wind differs within the square, as at a front, its parts are drawn towards their own, over 10 minutes. Since 2026-12-27, warmth and moisture differ from one side to the other as they do in the country ([question 44](#why-bases-were-too-level)).
- **Mountain waves** are left to their own model (question 17): from the wide one, only averages over 26 km are taken above the thermals, or waves would count twice.
- **Far cumulus** are drawn as high and as dense as the wide simulation has them there, or not at all.
- **The sea and the soil** are as usual at that place in that month, from the tables of NOAA (means of 1991 to 2020), unless the player chooses. For a real day, the temperature of the nearest sea is asked from the same weather service.

| Check | Result |
| --- | --- |
| Straight coast, hot day without wind, 14 h UTC | Breeze of 3.5 m/s at the coast, up to 850 m, with a wind of 4.4 m/s back out to sea above it. It has come 30 km inland |
| Five days measured in the south of France (Drobinski and others) | 3 to 6.5 m/s at the coast, 700 to 1500 m thick, 50 to 150 km inland at the end of the day |
| Through its front, on the way inland | Lift of 0.24 m/s on average over 3 km. No step in the air above 0.15 m/s or 0.2 °C |
| 14 June 2025, known at the airfield only, against what the weather service says of eight places, at 13 and 16 h | Inland, within 1.5 °C. At sea and on the coast, up to 3.8 °C too cold. On average 0.5 °C too cold |
| Usual weather at the airfield, before and after | Cloud base 1440 to 1470 m, now 1470 to 1500 m. Tops 2310 m, now 2520 m |
| Preparing the air, usual weather, Ryzen 5 5600H | 68 s instead of 41, and 76 s since 2026-12-27 |
| Pictures at 3840 × 2400 on an RTX 3060 laptop | 0.13 ms more. In a flight of 25 s, none late for 60 a second |

What it does not do yet, or not well:

- **Cumulus far inland are not drawn while the air around the glider is blue,** as over the sea, because far clouds repeat those that are near.
- **The coast is a line of cells of 2 km,** so a place on the beach may count as sea, and lagoons are coarse.

Solved since, on 2026-12-28 (question 44): fronts come [from one side](#weather-from-several-places), and real days have [their own soil](#the-soil-of-a-real-day).

**A trap for whoever changes it:** air that starts without the pressure that carries it falls during the first long step, and the simulation then fails on some days only. `Flow::settle` finds that pressure first.

Sources: P. Drobinski and others, [Three-dimensional structure of the sea breeze in the south of France](https://angeo.copernicus.org/articles/24/1783/2006/angeo-24-1783-2006.pdf), Annales Geophysicae 24, 2006; A. Holtslag and B. Boville, Local versus nonlocal boundary-layer diffusion in a global climate model, Journal of Climate 6, 1993; NOAA's [sea](https://downloads.psl.noaa.gov/Datasets/noaa.oisst.v2/new/) and [soil](https://downloads.psl.noaa.gov/Datasets/cpcsoil/) tables. To reproduce it: `cargo test --release -p soaring-core local -- --include-ignored --nocapture`, the same with `--test real_day`, and `cargo run --release -p soaring-core --example places`.

## 36. How do rain, hail and storms come about?

**Decided, 2026-12-25:** there is rain, hail and storms. Reason: project owner's request.

**Proposed, 2026-12-26:** they grow by themselves in the wide simulation of question 35. Where clouds get tall enough, their droplets join into drops, flakes and hail, which fall, melt and evaporate. That cools the air, which sinks and runs out over the ground: the gust front. Nobody places a storm, and the heat of the ground, the relief and the sea breeze decide where the first ones form.

- **How a day becomes stormy.** On the weather page, "Clouds grow into storms" makes the air above the thermals colder and moister, from none to violent. A real day has the storms that its own air allows.
- **The wind of a storm** is added to the wind that the glider meets. Storms move smoothly between two states known five minutes apart, so there is no jump.
- **Lightning** strikes as often as rising air and soft hail at -15 °C say, and one flash in four reaches the ground. Thunder arrives at the speed of sound, first from the nearest part of the channel. A flash lights the clouds up once, without the quick flicker that can harm people with epilepsy, and there are never more than three in a second.
- **Rain and ice on the glider.** A wet wing loses the smooth flow over a part of its depth. In clouds below 0 °C, ice grows on its nose, and it takes long to melt.
- **Drying.** The wind blows drops off, faster with the square of its speed, and the air takes the rest, as much as its moisture allows. From soaked, that takes 3 minutes at 100 km/h in usual air and 1.5 at 160 km/h, with two thirds gone in the first minute. Drops on the canopy show the same water: once nothing arrives, no new ones appear, and those that are there go one by one. Before 26 December, they kept being replaced for almost five minutes, as if it still rained.
- **What pilots are told.** The weather page warns of showers and storms from the energy that clouds can gain and the warm layer that stops them.

| Check | Result |
| --- | --- |
| Usual test of storm models: warm bubble in the air of Weisman and Klemp, 14 g/kg, no wind | Updraught of 47 m/s, 0.65 of what the energy allows. Real ones usually reach [about half](https://www.weather.gov/media/lmk/soo/svr_parameters.pdf), well-organised storms more: ours is on the strong side. Air 3.5 K colder below, gusts of 12 m/s. No water lost or gained beyond 0.03 % |
| The same with 7 g/kg | No rain, as expected |
| 14 June 2025, dry and hot | No storm, none in reality |
| 22 June 2025, storms over the Cévennes | 0.91 mm of rain on average within 128 km, 0.78 mm according to the weather service |
| 19 August 2025 | 0.23 mm by 19 h, with the first storms at 18 h. The service has 0.13 mm, and 0.5 mm more in the evening |
| 23 May 2023 | 2.3 mm, **little more than half of the 3.9 mm** of the service |
| Best glide in rain, then with 3 mm of ice | Ka 8: 27.0, 26.4, 23.2. Twin III: 36.4, 32.8, 26.4. Discus: 40.4, 34.9, 26.7 |
| Pictures of clouds at 3840 × 2400 on an RTX 3060 laptop | About 2 ms more when there are storms, nothing otherwise |

What it does not do, or not well:

- **Cells of 2 km are coarse for storms.** Their sizes and lives are about right, but not the details: small showers are missing, and no tornado can form. Gusts between the cells are estimated from Kolmogorov's theory.
- **Rain brought by fronts** was missing when these days were compared, and there were only the storms that grow within 128 km. That is why 23 May 2023 was too dry. [Steady rain](#the-steady-rain-of-fronts) is there since 2026-12-28, but storms that a front brings from farther away are not.
- **Lightning never hits the glider, and hail never breaks it.** Both do in life.
- **Water on the wing** has the same effect on every type but for how smooth its wing is. Figures for real gliders in rain were not found, only wind tunnel measurements of aerofoils. How fast the wind blows drops off is estimated.
- **Shapes of the clouds** finer than 2 km are drawn from a pattern, not simulated.

Sources: M. Khairoutdinov and D. Randall, Cloud resolving modeling of the ARM summer 1997 IOP, Journal of the Atmospheric Sciences 60, 2003, for rain and snow; Y.-L. Lin, R. Farley and H. Orville, Bulk parameterization of the snow field in a cloud model, Journal of Climate and Applied Meteorology 22, 1983, for how fast they fall; M. Weisman and J. Klemp, The dependence of numerically simulated convective storms on vertical wind shear and buoyancy, Monthly Weather Review 110, 1982; E. McCaul and others, Forecasting lightning threat using cloud-resolving model simulations, Weather and Forecasting 24, 2009; D. Boccippio and others, Combined satellite- and surface-based estimation of the intracloud–cloud-to-ground lightning ratio, Monthly Weather Review 129, 2001; A. Craig and R. J. Hansman, [An experimental low Reynolds number comparison of three airfoils in simulated heavy rain](https://ntrs.nasa.gov/citations/19870016564), NASA CR-181119, 1987; A. Broeren and others, [Effect of high-fidelity ice accretion simulations on the performance of a full-scale airfoil model](https://ntrs.nasa.gov/citations/20100025845), NASA TM-2010-216344. To reproduce it: `cargo test --release -p soaring-core storm -- --include-ignored --nocapture`, the same with `skin` instead of `storm`, and `cargo run --release -p soaring-core --example storm -- <folder>`.

## 37. How do fog and low cloud come about?

**Decided, 2026-12-25:** there is other weather that pilots meet, beside rain, hail and storms (question 35). Reason: project owner's request.

**Proposed, 2026-12-26:** fog and low cloud belong to it. The wide simulation of question 35 already made them where damp air cools, so it only needed what decides how long they last:

- **Clouds keep the warmth of the ground in,** so it cools less at night under them.
- **Their tops send their own warmth to the sky,** 70 W/m² for thick ones, as measured above low cloud at sea. That stirs and feeds them.
- **Their droplets sink slowly,** about 2 cm/s in dense fog. Without that, fog held up to 0.6 g/m³ by noon, now 0.33.
- **They keep the sun from the ground,** so there are no thermals below them until they are thin.

Each column of 2 km has one layer, with a lower side, a top and the light that it stops. Thermals of 1.4 m/s break it up into cumulus, and those below 0.8 m/s leave it whole. Layers are drawn from the same numbers that the glider meets, with finer shapes from a pattern. In fog below 0 °C, ice grows on the wing.

| Check | Result |
| --- | --- |
| Morning of 16 October 2026, known at the airfield only, against what the weather service says of 36 places up to 160 km away | At 8 h UTC, fog or low cloud in 19 of them. 28 of 36 are right. Saying "none anywhere" would get 17. It shrinks to a third by 11 h |
| The same day at noon | 26 of 36 are right, **no better than saying "none anywhere"**: ours goes too early |
| Morning of 7 December 2026 | **19 of 36 are right, fewer than the 25 of "none anywhere"**: the fog was farther west than ours |
| A usual day with cumulus, at 12:30 UTC | No fog. Whole layers over 6 % of the country, mostly at sea, where no thermals break them up |
| Both eyes of a headset | They differ by less than 0.2 of 255, once shifted |
| Pictures at 3840 × 2400 on an RTX 3060 laptop | 1.5 to 2.4 ms more in or above fog, 0.4 ms on a usual day. 60 pictures a second |

What it does not do, or not well:

- **A real day is known at one place.** Its fog elsewhere comes from the relief and the sea alone, as 7 December shows. Asking for the air at several places would help most. Done [since](#weather-from-several-places), but its fog was not compared again.
- **Narrow valleys** are lost in cells of 2 km, and so is fog less than about 80 m thick.
- **Two layers above each other** are drawn as one.
- **Estimated values:** how many droplets there are, how much warmth thick cloud lets through (20 %), how mist thickens in the last part before fog, and how bright fog looks.

Two mistakes were found on the way, both in what questions 35 and 36 had added:

- **Storms never shaded the thermals,** because their shade was looked up with north and south exchanged. They do now. With that and the points above, the storm days of question 36 were calculated again.
- **A trap in Godot 4.8:** when a variable in a shader has the name of a uniform, even in another file, the uniform is read, without any warning. Far cumulus and the haze in front of clouds were wrong because of it. `python3 tools/shaders.py` looks for that, and must find nothing.

Sources: G. Stephens, Radiation profiles in extended water clouds, Journal of the Atmospheric Sciences 35, 1978, for what clouds do to warmth; B. Stevens and others, Evaluation of large-eddy simulations via observations of nocturnal marine stratocumulus, Monthly Weather Review 133, 2005, for their tops; G. Hänel, The properties of atmospheric aerosol particles as functions of the relative humidity, Advances in Geophysics 19, 1976, for mist. To reproduce it: `cargo test --release -p soaring-core fog -- --include-ignored --nocapture`, and `cargo run --release -p soaring-core --example fog -- <hours>`.

## 38. What comes next?

**Decided, 2026-12-26:** a new interface, better trees and terrain, realistic cockpits and gliders, a panel that players put together themselves, and the whole of France. Reason: project owner's request. The interface should be prettier and more modern, the landscape is still far from the real one, with trees in the place of buildings and too many of them, and gliders look like shapes put together.

**Decided, 2026-12-26:** the order of the [roadmap](roadmap.md). Reason: the project owner agreed to it. How to do each step, and the other ideas for later, are proposed there. Terrain comes before France, because it changes how the terrain of the whole country is prepared.

**Decided, 2026-12-27:** clouds and weather are worked on again. See question 44.

What was measured about trees, and how:

- **Trees on buildings:** in 120 tiles of 441 m chosen at random, 947 of 95,748 trees stand where IGN's [CoSIA](https://www.data.gouv.fr/datasets/cosia) map of 2021 to 2023 has a building.
- **Heights and widths of trees:** from 1,500 tiles chosen at random, with 1.3 million trees.

## 39. How does all of France get to the player?

With the detail of the flying area of 2026, metropolitan France would take about 450 GB, and one download holds 2 GB (question 26).

| Way | For | Against |
| --- | --- | --- |
| **Regions prepared by us,** downloaded when wanted | Works offline, same quality for all | Somebody has to keep and pay for hundreds of GB |
| **The player's computer prepares them** from IGN's data | Nothing to keep, any place in France | Long, and heavy on IGN's servers if many do it |
| **Images asked from IGN during the flight** | Nothing to keep, nothing to wait for | Needs the internet, and tells IGN where one flies, against requirements Q5 and Q6 |
| **A server of the project sends what is needed** | Small first download, same quality for all | Somebody has to run it, and pay for what it sends |

**Decided, 2026-12-26, replaced on 2026-12-30:** a server of the project, if there is too much data for a download. Reason: the project owner offered to run one.

**Limits, 2026-12-30,** from the project owner: the game with its land takes at most 100 GB, and 500 GB of data cannot be hosted.

**Decided, 2026-12-30:** the player downloads the land by region, and the format is made for the whole world, but only France is prepared for now. Reason: agreed with the project owner after comparing sizes and hosts. The free data of the whole world is too coarse near the ground, every country needs its own preparation, and mistakes are cheaper to find in one country.

| Layer | What | Where it comes from |
| --- | --- | --- |
| **Offline base** | Relief, images of 1.6 m, trees, buildings, roads; images of 0.2 m around airfields | Regions that the player downloads before the flight |
| **Online detail** | Images of 0.8 m, then 0.4 m and 0.2 m on the way down | Fetched during the flight and kept for a while, if the player allows it. Off by default |
| **Close to the ground** | Grass, crops, stones, trees and roads that the game draws itself | Offline. Even images of 0.2 m look soft below some 250 m |

| Question | Decision |
| --- | --- |
| What is a region? | A choice of squares about 55 km wide in France, each a tile of zoom 9 of the grid that online maps use, so they are numbered alike all over the world. Around an airfield, a named area, or all of France. Regions that overlap share their squares |
| What is in a square? | A few files, each with one kind of thing: images, relief, cover of the ground, trees and buildings, and what comes from OpenStreetMap. New images don't mean new trees |
| In which form? | [PMTiles](https://docs.protomaps.com/pmtiles/), an open one. Each file knows what is in it, so nobody needs a list of the whole world |
| Who hosts them? | GitHub first: its rules allow it, and its releases have [no limit on size or traffic](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases). But it may slow down or stop [a use that it finds excessive](https://docs.github.com/en/site-policy/acceptable-use-policies/github-acceptable-use-policies), so the address is written in a catalogue and never in the game |
| What may online detail change? | Only the picture. Relief always comes from the offline base, or the ground could move under a glider in flight, and the wind with it |
| Where does online detail come from? | Straight from IGN's open service: at 0.4 m, France takes about 600 GB. IGN then sees roughly where somebody flies, so the game says that first. Its [terms](https://cartes.gouv.fr/cgu/), read on 2026-12-30, allow it without asking anybody: its open services need no account, key or declaration, apps are foreseen, and tiles of images have no limit on use. IGN may slow down or block a use that it finds abusive, and doesn't promise that the service always works. So the game fetches no tile twice while it has it, and flies on without them. The terms don't speak of keeping copies |
| What does it take on the disk? | As much as the player allows, 10 GB by default. Beyond that, the images not used for longest go. It stops when the disk is nearly full, and never touches the regions |
| And other countries? | A catalogue says for each one where its squares are, which service has finer images, and under which licence. Without open images, a country only has the coarse land and what the game draws |

**Order of work:** LFNL in the new form, judged by the project owner beside the old one; a square in the Swiss Alps and one in the southern hemisphere, to prove that nothing is tied to France; online detail; then France, region by region.

**Judged, 2026-12-30:** the project owner finds LFNL in the new form sharp enough, with images of 1.6 m away from airfields. So these sizes stay.

**The square in the Swiss Alps, 2026-12-30:** `9-267-181`, from the lower Goms to the Jungfrau and Zermatt's valley, around the airfield of Münster (LSPU).

| Choice | Reason |
| --- | --- |
| **Data of [swisstopo](https://www.swisstopo.admin.ch/en/conditions-geodata)**, the Swiss survey | Free for any use if it is named, and as fine as IGN's: relief of 0.5 m, images of 0.1 m, the height of trees and roofs, and a map with buildings, roads, glaciers and cable cars |
| **Files, not its map service** | Its [terms](https://www.geo.admin.ch/en/general-terms-of-use-fsdi) ask for that for use without the internet |
| **A country only fetches,** the rest is shared | `swisstopo.py` writes its data in the form that IGN's have. What finds trees, shapes roofs and packs squares is then the same everywhere |
| **Beyond the border, the data of the whole world** | A quarter of the square is Italy. Relief every 30 m, moved to meet the Swiss one, and satellite images of 10 m, in the colours of the Swiss images. The same can later end France's Alps and Pyrenees |
| **Satellite images of single clear days,** straight from [Sentinel-2](https://registry.opendata.aws/sentinel-2-l2a-cogs/) | The ready-made mosaic of ESA WorldCover takes glaciers for clouds, so it has holes there and patches around them. On 8 August 2025 the whole region was 99 % clear, so it has the light of one day |
| **Cable cars, gondolas and chair lifts are there** | They are a danger to gliders in the Alps, and the Swiss map has the height of their supports |
| **Near ice and above 2,500 m, only trees that the map knows too** | The height of trees compares two surveys of different years. Where ice melted in between, 90 hectares of false trees stood on glaciers and moraines, and 63 on a reservoir |

**What was tied to France after all, 2026-12-30:** no change of the game was expected, but this land needed six.

| Found | Now |
| --- | --- |
| **The ready-made days were told for LFNL,** 180 m above the sea. In Münster, at 1,335 m, thermals stopped below most ridges on the usual day, and below the ground on five others | They are lifted with the airfield: thermals, and the moist air of wave clouds, reach as much higher, and the air is 6.5 °C cooler for each 1,000 m, as in the standard atmosphere. Clouds are then as far above the airfield as at LFNL. Estimated: real days over the Alps are deeper than that. At LFNL, nothing changes |
| **Real days had no thermals above 4,000 m** | 6,000 m. The Alps in August and the highlands of Africa need that |
| **From another airfield of the same land, a day kept its numbers,** 25 °C at 900 m as at 100 m | They change with the height of that airfield too, as the day is told for where the flight starts. Real days stay those of the place that the weather service was asked about |
| **The first page named IGN** as the source of its map | Each land says where its data come from |
| **Cumulus on a mountain were taken for fog.** What lies less than 250 m above the ground counted as fog or a low layer. On a summit, that is any cloud that touches it. So grey blocks of 2 km hung on the ridges, a grey veil lay before the other clouds, and there were no real cumulus in these places | What counts is how far the cloud, with those that it is part of, is above the lowest land within 6 km. Fog that fills a valley stays fog up its slopes |
| **Mountains were cut out of the clouds.** The picture of the clouds knows one distance for each point, so land was either wholly before a cloud or wholly behind it. Summits floated in the sky. It showed at LFNL too, on hillsides on foggy mornings | The land fades into a cloud. A map of the relief for 68 km around tells how much of the cloud is before the land. It is only used where land is higher than the lowest clouds, and takes no time that could be measured |

**Measured on the Swiss square, 2026-12-30:**

| | Münster | LFNL |
| --- | --- | --- |
| Size of the square | 395 MB | 501 MB |
| Air prepared before a flight, 10 threads | 156 s | about 95 s |
| Air during the flight, 4 threads | 2.4 times as fast as the flight | 3.2 times |
| Drawing, 1538 × 639 points, RTX 3060 laptop | 1.1 to 2.5 ms for the scene, 1.1 to 3.0 for the clouds | 1.1 to 1.6 and 0.8 to 1.5 |

Pictures of LFNL on the usual day are the same as before the changes: 0.4 % of the points differ at most, by a little. The flying test passes over both. Over the Alps, the lesson "Landing in a field" does not begin, because no field near Münster is both long and open enough. The game says so.

Rough: no trees, houses or roads in the Italian part; the breezes of narrow valleys are lost in the air's cells of 2 km; how far cables sag is estimated.

Still tied to LFNL: the few summits and towns that the pages name ("over Mont Aigoual") are a list in the game. Elsewhere, they name the airfield only. They must come from each square before the first region is published.

**The squares in the southern hemisphere, 2026-12-30:** `9-281-290` and `9-281-291` in Namibia, with the gliding airfields of Bitterwasser (FYBJ) and Pokweni (FYPO), and nothing but free data of the whole world.

| Choice | Reason |
| --- | --- |
| **The Kalahari** | It is a famous gliding country, dry, hot and high, with another season, another sun and another ground than Europe |
| **Two squares** | Bitterwasser lies 1.5 km from the line where they meet. So one can see that squares fit together: neither the images nor the ground show the line |
| **Images of [Sentinel-2](https://registry.opendata.aws/sentinel-2-l2a-cogs/), 10 m,** from single clear days of October to December | The same as beyond the Swiss border. There, Swiss photographs gave the colours. Here, the light that the satellite measured is turned into a picture by one rule for all of the earth, so squares made years apart will match |
| **Relief of [Copernicus](https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM), 30 m** | On the salt pan it is flat to 0.16 m, and dunes of 20 to 30 m are there. Only the runway that flights start from is made smooth |
| **Trees of [Meta and the World Resources Institute](https://registry.opendata.aws/dataforgood-fb-forests/)** | They found the height of trees on satellite images, metre by metre, for the whole world. Single camel thorns stand where they really are: 2.2 million trees |
| **Buildings of [Google](https://sites.research.google/gr/open-buildings/)** | 5,479 of them, down to the huts of the lodge. Their height is estimated. Google covers Africa, Latin America and the south of Asia; elsewhere there would be none |
| **Runways of OpenStreetMap,** 47 besides the one we measured | On images of 10 m, a narrow strip can be seen but not measured |

**What was tied to France this time:**

| Found | Now |
| --- | --- |
| **The ready-made days had the months of the north.** A usual day in June is winter in Namibia | South of the equator, they move by half a year |
| **They began by the clock of France.** "Calm evening" was after sunset in Namibia, and the middle of the night in America | They keep their place between sunrise, noon and sunset, to the next half hour. "Calm evening" begins at 18:00 UTC at LFNL, at 16:30 in Namibia, where summer days are shorter, and at 02:00 in California. The hours that one can choose, and the light on the cards of the weather, move with them. At LFNL nothing changes. In the far west and east of France some move by half an hour or an hour |
| **The calm evening over the Kalahari was grey,** 5 °C too warm, with thermals to 3,400 m instead of 2,100. The air of the country is followed from sunrise on. How cold it may begin was counted from sea level, so high land began too warm. And dry land under a high sun gives 1.5 times as much heat until the evening as at LFNL, more than the shallow air of such a day can hold | The cold of the morning is counted from the airfield. Land gives no more heat before the start than 2.4 times what warms the coldest morning to the chosen day. That is just above what the evening at LFNL gets, where all ready-made days stay the same to the last digit. Thermals over the Kalahari still reach 3,100 m that evening, but the sky is blue with streaks, as at LFNL. Estimated |
| **The pages of a real day** offered the hours from 7 to 19 UTC | They offer the hours of the day there. In America and in the Pacific, part of the day belongs to another date in Greenwich, which is not fetched yet |
| **Names of airfields** kept words such as "Airstrip", "Landing Site" and "Lodge & Flying Club Airfield" | Only the name is left, as with "Aérodrome de" |

**Measured on the squares in Namibia, 2026-12-30:**

| | Namibia | LFNL |
| --- | --- | --- |
| Size of a square | 25 and 24 MB; 66 MB with all the land around | 501 MB |
| Air prepared before a flight, 10 threads | 131 s | 100 s |
| Air during the flight, 4 threads | 2.1 times as fast as the flight | 3.3 times |
| Drawing, 1538 × 639 points, RTX 3060 laptop | 1.0 to 1.3 ms for the scene, 0.9 to 1.3 for the clouds | 1.1 to 1.6 and 0.8 to 1.5 |

The usual day stays as it is told: 17.8 °C and thermals to 2,990 m, for 18 °C and 3,000 m. The flying test passes over Namibia, the Alps and LFNL, over Namibia with all lessons. No seam shows between the two squares.

Rough: no roads, power lines or hedges are drawn, only what the images show of them. Far east of the squares a faint line shows where two passes of the satellite meet, and about 100 km to the north-west some clouds are left in the images. Calm evenings on high land are still warmer than told: by 3 °C over the Kalahari, and by 1 °C in the Alps, where thermals reach 2,550 m instead of 2,100.

**Sharper where images are coarse, 2026-12-30.** The project owner could hardly see the runway in Namibia, and found the ground too coarse. No finer images may be used there: those of [Planet](https://developers.google.com/earth-engine/datasets/catalog/projects_planet-nicfi_assets_basemaps_africa) (4.8 m) are not for commercial use, which the licence of the game allows, and the country's own are not open. So the game draws what a satellite cannot see. It only does so where the finest image has pixels of 4 m or more; LFNL and the Alps look as before.

| What | How |
| --- | --- |
| **Runways** | Drawn as sharp shapes, in the colour that the image has in their middle, a little paler, with darker plants along their sides. Unpaved ones get flat white marks of 1 by 3 m, as in [the international rules](https://assets.publishing.service.gov.uk/media/69cb8d8fb66990e31f67ea1e/RA3517_Issue_3.pdf); every 60 m is estimated. Paved ones get painted lines, but no numbers yet |
| **Bushes, tufts and furrows** | A picture of 224 m, made from chance, says where the ground is darker or paler, by the kind of land that the survey found. It shows from the ground to some kilometres. The plants are not where real ones stand; trees are |
| **Soft edges in the images** | Bent by up to a few metres, so that they are ragged like those of plants |
| **The runway of Bitterwasser** | It was 44 m off: the middle of the graded area was measured, not the pale strip in it |

At the same clock of the graphics card, it takes some 0.2 to 0.4 ms more at 1538 × 639 points.

Still French: houses have shutters and doors as in Languedoc.

**Choosing and downloading land, 2026-12-30.** Asked for by the project owner; how it works is proposed. On the map where one chooses the start ([question 47](#47-what-does-the-new-interface-look-like)), one picks an airfield or any place, then how much land around it: this square, 50, 100 or 200 km, or the whole country. The page says how large the download is, how much room the disk has, and which server it comes from. The same page deletes land and changes its folder. Without any land, the game begins with this page instead of an error. At first, this was a page of its own with a second map. The project owner tried it and asked for a single one, the same day.

| Choice | Reason |
| --- | --- |
| **Nothing begins by itself** | Requirement Q6: before the button is pressed, no server hears of the player. Not even the list of what can be downloaded is asked for: it comes with the game, and "Look for more" brings a newer one |
| **A list of what there is, the catalogue,** apart from the game. It has for each country the address, and for each square its files with their size and SHA-256 | Land can move to another host without a new version of the game. A file that is not exactly what the list says is not used |
| **Airfields in a file of their own** beside it | They come from OpenStreetMap, whose licence would otherwise reach the whole list |
| **Two forms of a square:** whole, and as it is seen from afar | Two rings of coarse squares surround the chosen ones, so the land doesn't end at a wall. They take 4 % more around LFNL |
| **The game opens the land around the airfield of the flight,** up to 500 km | With all of France, the Alps and Namibia on the disk, it would otherwise open them all. Another airfield opens other land within a second or so, without a new start |
| **A download can stop at any moment,** and goes on where it was, also after a new start of the game or without the internet for a while. One can fly meanwhile | The whole of France takes hours |
| **A square counts only when it is complete,** as its description comes last. Files in use are replaced at the next start | A broken download can't damage land that works. Windows doesn't let go of open files |
| **It leaves 500 MB free,** and refuses what doesn't fit | A full disk harms the whole computer |
| **Addresses must be https,** names of files are checked, and nothing outside its folder is written or deleted | The list and the files come from elsewhere |
| **The coasts and borders of [Natural Earth](https://www.naturalearthdata.com)** | In the public domain, 1.4 MB for the whole world |

Nothing is published yet, so the list has no address, and the page says that nobody offers this land yet. `tools/terrain/catalogue.py serve` offers the squares of this computer to a game on the same one, to try it.

**Finer images during the flight, 2026-12-30.** Asked for by the project owner; how it works is proposed. Turned on in the settings or on the page of the start, the game asks the country's own map service for images when the eye comes close to the ground. In France they go from 1.7 m per pixel to 0.2 m, for the ground and for roofs.

| Choice | Reason |
| --- | --- |
| **Off until the player turns it on.** The words beside the switch name the service, and say that it then sees the internet address and where one flies | Requirements Q5 and Q6 |
| **The services:** [IGN](https://cartes.gouv.fr/cgu/) for France, [swisstopo](https://www.geo.admin.ch/en/general-terms-of-use-fsdi) for Switzerland. Nobody for Namibia | Both are open to all without an account or a key, and their terms foresee programs like this one. Swisstopo asks not to collect its images wholesale: the game only asks for what is about to show |
| **The catalogue has the addresses,** not the game | A service can move, and another country be added, without a new version |
| **Only where the land on the disk is sharp already** | Beyond its border, swisstopo sends satellite images blown up, which show nothing more |
| **Six connections, at most 40 questions each second.** What only flits past is not asked for. After a failure it waits 2 seconds, then longer, up to a minute; two minutes if the service says that it is too much | Services are there for everybody. A glider at 35 m/s, 100 m above the ground, needs about ten |
| **The coarser image stays until the finer one is there,** and where there is none. White parts, where IGN has no image, show the coarser one too | Never a hole, and no waiting |
| **Roofs are made again** from the finer images | They looked blurred beside a sharp street |
| **Kept in one file for each 1.8 km of ground,** beside the downloaded land, up to 10 GB; the player chooses from 1 to 100. The ground not seen for longest goes first | Thousands of small files are slow to list and to delete. A file that was cut off loses its last image only, and a damaged image is asked for again |
| **Images on the disk show even when it is off,** or without the internet | They are there already |
| **A second game at the same time** does without them | Both would write into the same files |
| **Relief, trees and buildings stay those of the disk** | The ground must not move under a glider |

Measured on a laptop with an RTX 3060, 35 m/s and 100 m above the villages around LFNL: 110 images, 6 MB, in the first 16 seconds, and no picture took longer than without them. The first look from there takes some 10 seconds to become sharp. From 700 m up, a whole view takes 24 images, 2 MB. The same way once more asks for nothing again.

Rough: when one starts low, the ground gets sharp in steps. Not tried yet: a slow connection over a long flight.

**The land that comes with the game** will be the squares of LFNL: 143 files and 1 GB in all, instead of 58,000 files. Until they are published, versions made by GitHub keep the loose tiles.

What it takes, worked out from the new form of LFNL, so only roughly right elsewhere:

| All of metropolitan France | Size |
| --- | --- |
| Images of 1.6 m, with the coarser ones | 52 GB |
| Trees and buildings | 26 GB |
| Around 200 airfields, up to 0.2 m | 11 GB |
| Relief every 7 m | 10 GB |
| Roads, water, vines and cover of the ground | 2 GB |
| **Together** | **101 GB** |

That is just above the limit for somebody who wants all of France at once. Trees in a better order, and their places rounded to 11 cm, would save 7 GB. To be done before the first region is published, as it changes the form of the files.

**What was measured on 2026-12-30:**

- **Images:** WebP takes about a third less than JPEG at the same sharpness. It keeps colours at half the sharpness, so roofs lost a quarter of theirs to the street. Sharpening the colours before packing gives it back for 3 % more bytes. AVIF would save another tenth, but needs a large library to read.
- **Relief** every 7 m instead of every 3.4 m is off by 0.13 m typically, and by 0.04 m on nearly flat land.
- **IGN's service** sent 0.2 to 0.6 MB each second in a short test. Low and at 100 km/h, a glider needs about 0.5, and at 200 km/h about 1. When it falls behind, the coarser image stays.

Still open: whether France includes its overseas departments. Their data exists, but in other map projections.

## 40. Should it use DLSS, ray tracing and the like?

Asked by the project owner on 2026-12-26.

**Proposed, 2026-12-26:** no DLSS, and nothing that only works with the cards of one maker. Reasons: the licence, and the measurements below.

| What | Can it be used? |
| --- | --- |
| **NVIDIA DLSS** | No. [Its licence](https://github.com/NVIDIA/DLSS/blob/main/LICENSE.txt) forbids any use that would put it under an open source licence, which the GPL does. Godot doesn't have it; only a [trial version of Godot by NVIDIA](https://github.com/NVIDIA-RTX/godot) does |
| **AMD FSR 4** and **Intel XeSS** | No. They come as programs without their source, which may not be taken apart ([FSR](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/blob/main/docs/license.md), [XeSS](https://github.com/intel/xess/blob/main/LICENSE.txt)) |
| **AMD FSR 1 and 2** | Yes. Godot includes them, with their source, for cards of all makers, but only in its heavier renderer |
| **Ray tracing** | Yes. Godot 4.8 has the tools for it, but no ready-made shadows or reflections: all of it would have to be written, and older cards need another way |
| **Finer pictures only where the eye looks** (variable rate shading) | Yes, in Godot, for cards of all makers. Most useful in a headset |

Time to draw each picture at 3840 × 2400 on an RTX 3060 laptop, still air without clouds, camera at rest:

| | Low over a wood | Along the ridge |
| --- | --- | --- |
| Lighter renderer, as today | 7.9 ms | 10.1 ms |
| The same with 0.67 of the lines and columns ("Sharpness of the landscape" in the settings) | 5.3 ms | 7.2 ms |
| Heavier renderer | 9.9 ms | 11.6 ms |
| Heavier renderer, FSR 2 from 0.67 | 11.2 ms | 12.1 ms |
| Heavier renderer, FSR 2 from 0.5 | 9.7 ms | 10.4 ms |

So FSR 2 costs more than it saves here. With less than half of the pixels, two thirds of the time remain: most of it doesn't go into pixels, but probably into the many trees. Fewer and better trees (step 2 of the [roadmap](roadmap.md)) should gain more than any of these.

**To look at again** when the renderer is chosen (step 1), when cockpits get real reflections, which ray tracing does best, or if a licence changes.

## 41. How do trees come closer to real ones?

**Decided, 2026-12-26:** trees become pictures of scanned trees, woods far away become one surface, and what is no tree goes. Reason: project owner's request, as buildings were shown as trees and there were too many. How it is done was proposed, and is still to be tried by the project owner.

**What is a tree.** IGN's [CoSIA](https://www.data.gouv.fr/datasets/cosia) says what covers the ground, in cells of 20 cm. IGN's own names of its classes are not in the pictures its server sends, so they were checked against other data, on 48 squares of 1.8 km:

| Class | What was found there |
| --- | --- |
| Building | 91% lies on a mapped building, and 93% is more than 2 m high |
| Greenhouse | 93% lies on a mapped greenhouse |
| Leaves | 86% lies in broadleaved woods, 86% is more than 2 m high |
| Needles | 66% lies in pine woods, 8% among firs, 89% is more than 2 m high |
| Shrubs | Half of it is lower than 0.5 m |
| Fields and vines | Less than 1% is more than 2 m high |

Leaves and needles make up 93% of all that is more than 2 m high outside buildings. So:

- **A tree must be green** on that map, for a third of its crown at least. Nothing on roofs, roads, bare rock, fields or vines becomes a tree.
- **Leaves or needles** come from it, tree by tree. The forest inventory still tells pines from firs.
- **Bushes** are what the map calls shrubs, and what is lower than 3 to 4 m. Estimated.
- **Buildings that BD TOPO lacks** are added where both the map and the survey have one, of 25 m² at least: 9,621 around LFNL, mostly huts, garden houses, cabins, and extensions of houses. Of 32 chosen at random and seen on the images, nearly all are on a roof; 3 are uncertain.
- **Crowns are no longer split.** Close to the airfield, where the survey was read every 0.9 m instead of 1.7 m, each bough became a tree. That was the reason for too many trees there.

| Around the airfield, 9.5 km² | Before | Now |
| --- | --- | --- |
| Trees | 79,107 | 49,358 |
| In the whole area | 16.5 million | 15.4 million |

**What a tree looks like.** Eight scanned trees and shrubs from [Poly Haven](https://polyhaven.com), in the public domain. They have up to 4 million triangles each, so they are photographed once, by `tools/trees/trees.py`:

- **From 90 m to 2 km,** each tree is one picture on two triangles, taken from the side where the camera is, out of 32.
- **Closer,** it is 16 slices of the tree, each at its place, so that it has depth in a headset.
- **Its size, place and green** stay those of the survey and of the aerial image. The scanned tree is chosen by its kind and by how wide it is.
- **From 500 m on, closed woods are one uneven surface** over the crowns, with the colours of the aerial image. Closed means that crowns cover 60% of the ground around. Estimated.

Time to draw each picture at 3840 × 2400 on an RTX 3060 laptop, in still air without clouds, camera at rest, both versions in turns:

| | 0.2.0 | Now |
| --- | --- | --- |
| Low over a field beside a wood | 8.3 ms | 5.6 ms |
| 160 m above it | 8.4 ms | 5.7 ms |
| Along the ridge | 10.6 ms | 7.1 ms |
| Inside the crowns of a wood | 12.1 ms | 11.1 ms |

There are less than half of the triangles. The pictures of both eyes of a headset agree, and terrain made before still works, with its old trees.

**What could be better:**

- **The scanned trees are not those of the south of France,** as no free scan of a holm oak or an Aleppo pine was found. They are African shrubs, a Scots pine, a fir and trees of islands. Only their shape is seen, not their leaves.
- **Trees don't move in the wind.**
- **Shadows** are still those of simple shapes.
- **In a cliff or on old images,** some real trees may be missing: what isn't green on the map is no tree.

## 42. How do buildings come closer to real ones?

**Decided, 2026-12-27:** buildings are shaped from the laser survey, and the aerial images are laid on their roofs. Reason: the project owner asked for buildings like those of real life, and suggested the images. How it is done was proposed, and is still to be tried by the project owner.

**Shapes.** Up to now, a building was a box with a flat roof, or two slopes when it was rectangular. Now each roof is cut into parts with one, two or four slopes, or none, whichever fits the survey best. Trees above a roof are left out of it, as the land cover map knows them. Tiled roofs may not be steeper than 0.8 metres up per metre: 95% are below 0.73, and those found steeper fitted the survey twice as badly. Where BD TOPO names slate roofs, as in the Cévennes, they may reach 60 degrees.

| Typical distance between a roof and the survey | Before | Now |
| --- | --- | --- |
| Village beside the airfield, 876 buildings | 0.50 m | 0.16 m |
| Around 9 km east of it, 783 buildings | 0.50 m | 0.19 m |
| Mountain village 40 km north-west, 344 buildings | 0.75 m | 0.31 m |

Measured on buildings of 25 m² or more, with the same survey that shaped them, read every 0.6 m. A glider hits the roof that is drawn.

Trees are found in heights every 1.2 m in most of the area. That is too coarse for roofs: it left 0.44 m in the mountain village. So finer heights are fetched wherever the map has a building, 3.6 GB around LFNL instead of 17 for everywhere.

Yards inside a building are open, when they have 9 m² at least: some 760 of them. They come from BD TOPO. The survey shows hardly any other.

**Roofs from the images.** Three things had to be put right:

| Finding | What is done |
| --- | --- |
| Roofs on the images lie up to 2 m beside their outlines on the map, whole groups of houses together. It does not grow clearly with their height | Each roof is looked for on the image, together with its neighbours |
| The sun of the day of the images is still on them: one slope bright, the other dark | Its direction is worked out from pairs of slopes, and evened out. That halves the difference between two slopes of a roof |
| Leaves, streets and shade at the edges | Replaced with what the rest of the roof looks like |

Images show 20 cm within about 5 km of the airfield, and 86 cm further out. Tiles, slate or metal sheets are drawn over them close up.

**Walls** can hardly be seen from above, so they stay invented. The register of BD TOPO says stone, wood, concrete or bricks for some, and how many floors. The rest is estimated, always the same for the same building: render in colours of the region, windows, shutters and doors. Walls that touch another house have no windows. Churches, castles, halls, greenhouses and sheds each have their own look.

**What it costs.** At 3840 × 2400 on an RTX 3060 laptop, flying at 80 m, both versions in turns:

| | Time for each picture, before | Now | More video memory |
| --- | --- | --- | --- |
| Over the village | 7.2 ms | 7.5 ms | 0.13 GB |
| Over Montpellier | 7.3 ms | 9.0 ms | 0.57 GB |

The files of buildings, trees and power lines of the area hold 174 MB, instead of 150 in version 0.2.0. Terrain made for version 0.1.0 still works, with its old buildings.

**What could be better:**

- **Church towers, and roofs of odd shapes,** are only roughly right.
- **Images further than 5 km from the airfield** show 86 cm, so roofs are blurred there from close up. Finer ones would make the terrain much larger.
- **Small buildings under trees,** which neither the survey nor the images show, get a usual height.
- **Real walls** would need photographs taken from the street, with a licence that allows it.

To reproduce it: `tools/terrain/scenery.py`, then `cargo test --release -p soaring-core --lib -- houses paint` and `--test obstacles`.

## 43. Why was it slow at full screen on Linux?

**Decided, 2026-12-27:** full screen must be fluid. Reason: the project owner saw less than 15 pictures per second.

**Found:** the game drew four times as many pixels as the screen has. Godot uses X11 unless told otherwise, and on a Wayland desktop X11 programs go through a compatibility layer. GNOME gives that layer one scale for all screens: the largest of them, rounded up. With a laptop screen at 167% beside a wide screen at 100%, both count as 200%. So a screen of 3440 × 1440 was drawn as 6880 × 2880, and then shrunk.

**Proposed, 2026-12-27:** use Wayland where there is one, and X11 otherwise. The same flight on an RTX 3060 laptop, on that wide screen, with the usual settings and a view of 85°:

| Pictures per second | Through X11, 6880 × 2880 | Wayland, 3440 × 1440 |
| --- | --- | --- |
| 900 m above the airfield | 26 | 129 |
| Final approach, low over trees | 25 | 116 |
| Landscape alone, 80 m above Montpellier | 56 | 181 |

The laptop screen, 2560 × 1600 at 167%, is drawn as it is too. Pictures look the same, and words keep their size.

- **Tried on Wayland,** in a hidden desktop with keys and a mouse that a program moved: steering with both, the menu, the views, pausing, and changing between window and full screen.
- **Headsets stay on X11,** as they were only tried that way. With Monado's simulated headset, the game starts again through X11 and finds it.
- **Not waiting for the screen** doesn't exist on Wayland. There, the screen takes the newest picture instead, so nothing is torn.
- **Sizes given above for a screen of 3840 × 2400** are those that were drawn. That screen was smaller, for the same reason.
- **Only tried with GNOME.** `--display-driver x11` goes back to the old way.

**Found and corrected, 2026-12-29:** on Wayland, the game sometimes stayed in memory after its window had closed, 1 time in 36. This is a [fault of Godot 4.8](https://github.com/godotengine/godot/issues/123059): the thread that listens to the desktop can miss the message that tells it to end, and then waits for ever. It would also have kept the game from starting again for a headset. Until Godot corrects it, `leaving.rs` in `soaring-godot` watches over the end: once the main thread has done nothing for three seconds, it closes the line to the desktop, which wakes that thread. With a delay put into the thread, the game stayed 8 times out of 8 before, and ended 8 times out of 8 after. When it ends by itself, nothing changes.

To reproduce it: `godot --path game -- --fly --start=final --measure=8`, which prints the size that is drawn, with and without `--display-driver x11` before the `--`.

## 44. How do clouds and weather come to feel natural?

**Decided, 2026-12-27:** work on clouds and weather again, until they feel as natural as possible. Reason: project owner's request. On a day with cumulus, the ceiling seems to be the same everywhere, and there seems to be only one layer of cloud, when a real sky may also have stratus, cirrus and others.

**Decided, 2026-12-27:** it is step 3 of the [roadmap](roadmap.md#3-clouds-and-weather), before the new interface, and starts with measuring real skies. Reason: the project owner agreed to it. How to do the rest is proposed there.

**Measured, 2026-12-27.** No publication was found that says how much the bases of neighbouring cumulus differ. So it was measured, with the radars and lidars of [Cloudnet](https://cloudnet.fmi.fi), which look straight up and tell every 30 seconds at which heights there is cloud. From May to August 2025, six stations between Granada and Berlin saw cumulus in 308 hours, on 195 of 721 days, counting those of each station. The simulated clouds were then looked at in the same way: from a fixed point below, for an hour, while the wind carries them over it.

The spread is the height between the lowest and the highest quarter of the clouds of an hour, in metres:

| | A quarter of the hours have less | Half | Three quarters |
| --- | --- | --- | --- |
| Real skies | 45 | 90 | 207 |
| "Cumulus" | 50 | 88 | 169 |
| "High summer clouds" | 64 | 125 | 225 |
| "The wind gets up" | 12 | 25 | 50 |
| "A front comes near" | 0 | 19 | 25 |

What else real skies show:

| On days with cumulus | |
| --- | --- |
| How fast the bases of the cumulus rise | 90 m each hour in the middle case, and between 6 and 147 for the middle half. Ours, in the usual weather from 10:30 to 14:30 UTC: 74 at Pic Saint-Loup, 20 at Montpellier, 109 at Mont Aigoual |
| Other clouds, beginning more than 3,500 m above the ground | On 69% of the days for at least a twentieth of the time. On half of the days, for more than 22% of the time |
| Their heights | Half of them between 5,200 and 8,700 m, a tenth above 9,800 m |
| Two layers of them or more | 16% of the time that there are any |
| Time that a patch of them takes to pass | 14 minutes in the middle case, and between 5 and 40 for the middle half |

So what is missing most is the sky above the cumulus. Bases are too level on some days, not on all. The reasons are [further down](#why-bases-were-too-level).

What these figures don't say:

- **Some large spreads are two kinds of cloud at once,** such as cumulus below a layer of middle height. Without clouds more than 600 m from the others, half of the hours have a spread below 76 m instead of 90.
- **Thin cirrus escapes these instruments,** so there are more high clouds than they count.
- **How bases differ from place to place** at the same hour. The stations are too far from each other: the two nearest that could be used, Leipzig and Lindenberg, had cumulus together in five hours only.
- **The south of France.** No station is there. Those in Spain and Italy gave 45 of the 308 hours.
- **The simulated days** were each looked at in one moment, without clouds growing and dying during the hour.

Reports of airports don't help: except for storm clouds, they usually leave out what is above 5,000 feet, about 1,500 m.

**Proposed, 2026-12-27:** nine of the 13 ready-made days have clouds far above the thermals, which is 69%, as measured. How much of the sky they cover is estimated:

| Day | At 3 to 8 km | Above 8 km | Why |
| --- | --- | --- | --- |
| "Cumulus" | 10% | 30% | An ordinary fine day |
| "High summer clouds" | 20% | | Hot air that lifts moisture high |
| "Storms" | 10% | 30% | Often seen before storms |
| "Mountain wave" | | 20% | Strong wind high up. The clouds of the waves are below |
| "Wave and rotor" | | 40% | The same, with more wind |
| "Low cloud from the sea" | | 40% | Mild, damp air from the south, before a change |
| "Calm evening" | 10% | 40% | |
| "The wind gets up" | 20%, then none | 10%, then none | What a front has left. The dry north wind clears it |
| "A front comes near" | none, then 80% | 30%, then all | As before |
| The four others | | | "Blue thermals", "Sea breeze" and "Strong wind on the ridges" have dry air above. "Fog in the valleys" needs a night without clouds |

- **New shapes.** High clouds are fibres in two sizes, bent alike and smoothly, and thin enough to see the blue through them. Those of middle height are puffs of several sizes with ragged edges. They are still made up, and still flat.
- **They cover what they should.** Some cloud shows on as much of the sky as the weather says, within 6%, measured from 10% to a full sky.
- **Haze.** A pixel may show a near cloud and one far behind it. Their mean distance put both in the haze, so the edges of near cumulus looked grey. The mean is now made of numbers that get smaller with distance, as haze lets less through.
- **What they do to the air.** They keep 4 to 14% of the sunlight from the ground at the start. On "Cumulus", at the start and an hour later, the air at eight places differs by 0.4 °C at most. On "Storms", storms still grow: until 16:00 UTC, clouds reach 12,800 m instead of 12,400.
- **What they cost.** 0.1 to 0.3 ms more for each picture than the old shapes, at 3076×1283 on an RTX 3060 for laptops. Without high clouds, nothing changes.
- **Tried** on all 13 days, and with both eyes of a headset, which agree as before. Not with a real headset, nor with Monado.
- **Not good yet:** with a low sun, as on "Calm evening", they look dull and brown, because they get the light of the air near the ground. Solved [since](#several-layers-from-the-air).

To reproduce it: `godot --path game -- --photos=<folder> --day=Cumulus --only=ground,below,level`, and the `storm` and `places` examples of `soaring-core` with `MIDDLE=0.1 HIGH=0.3`.

### Why bases were too level

**Measured, 2026-12-27.** Three reasons were found, by changing one thing at a time:

| Reason | How it was found |
| --- | --- |
| **Little room for clouds.** On both days, thermals stopped 150 to 370 m above the height where clouds begin. Clouds then are thin, and little dry air comes down between them | "The wind gets up" with 460 m of room: a spread of 175 m instead of 25. "Cumulus" with only 150 m: 25 instead of 88 |
| **The air near the glider was too even at the start.** It was simulated for 44 minutes before the flight, but it takes hours before some places are drier than others (de Roode and others, 2004) | Two hours more: 34 m instead of 12, and 31 instead of 25 |
| **Differences of the country were lost.** The wide simulation knows that the air is drier or warmer inland, over woods or on high ground: within 10 km, its cloud bases differ by 40 to 75 m. Only its wind reached the air near the glider | That air had 0 to 40% of these differences |

Real skies agree with the first reason. Thin clouds have level bases, deep ones don't:

| Depth of the clouds | A quarter of the hours have less | Half | Three quarters |
| --- | --- | --- | --- |
| Less than 250 m | 31 | 50 | 83 |
| 250 to 500 m | 39 | 90 | 202 |
| More than 500 m | 62 | 127 | 247 |

What does **not** count: the rise of the bases during the hour (without it, 72 m instead of 78), and how green the plants are. Their greenness, measured by satellites in cells of 250 m, was tried as a source of moisture. It made no difference to the bases, so it was left out.

**Proposed, 2026-12-27:**

- **Two hours of stirring** before the flight, in coarse cells, so that thermals make some places drier than others by themselves.
- **The country decides how warm and moist the low air is from one side of the square to the other.** Smaller differences are left to the thermals. Weather models are held to what is around them in the same way (von Storch and others, 2000). A test checks it: over 5 km, the air is 0.77 °C warmer inland, and 0.79 in the country. Before, it was 0.5 °C *colder*.
- **More room for clouds on two days:** thermals stop at 1,800 m instead of 1,700 on "The wind gets up", and at 2,000 m instead of 1,800 on "A front comes near".
- **A mistake corrected:** the air near the glider follows the country's average fast and its details slowly. It was the other way round.

| Spread of the bases, m | A quarter | Half | Three quarters | Depth of the clouds | Sky covered |
| --- | --- | --- | --- | --- | --- |
| Real skies | 45 | 90 | 207 | 486 | 5 to 60% were counted |
| "Cumulus" | 50 | 94 | 156 | 450 | 25% |
| The same, an hour and a half later | 200 | 300 | 414 | 350 | 30% |
| "The wind gets up" | 62 | 100 | 169 | 350 | 44% |
| "A front comes near" | 25 | 38 | 62 | 375 | 32% |
| "High summer clouds" | 25 | 50 | 102 | 388 | 23% |
| "Sea breeze" | 30 | 50 | 75 | 206 | 25% |

So all days now are within what real skies show at the start, and two of them are in the middle. Later on "Cumulus", the spread goes up and down without growing for ever: in coarser cells, 159 m at the start, 88 after 45 minutes, 225 after 90 and 162 after 150. When it is large, some clouds have spread out below the warm air that stops them, 2,200 m high, as real ones do on such days. "Strong wind on the ridges" has too few clouds to measure, 3% of the sky.

- **What it costs:** preparing the air of a new day takes 76 s instead of 69 (Ryzen 5 5600H, 4 threads). During the flight, nothing.
- **Each sky was looked at once,** except "Cumulus".

To reproduce it: the `bases` example of `soaring-core`, with `DAY`, `WARM`, `TOP` and others for the weather and `LATER` for minutes of flight, then `tools/skies.py ours`.

### Several layers, from the air

**Measured, 2026-12-27:** how much cloud there is in air of a certain moisture, far above the thermals. The clouds that five Cloudnet stations saw from May to August 2025, in 12,748 hours without rain, were compared with the moisture that Open-Meteo gives for the same air. What counts is how full of water the air is compared with what it can hold beside *ice*, at all heights from 3.5 to 12 km alike:

| Moisture | 50 to 60% | 60 to 70% | 70 to 80% | 80 to 90% | 90 to 95% | 95 to 100% | Full |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Part of the time with cloud at that height | 4% | 7% | 13% | 24% | 36% | 48% | 59% |

One rule says it well: 0.62 × moisture⁵. (Taking all heights together, 0.56 fits best. 0.62 was kept because it fits nearly full air better, where most of the cloud is.) Clouds 1,000 m above each other are there independently.

| | Error, 3 to 8 km | Above 8 km | How well it follows, 3 to 8 km | Above 8 km |
| --- | --- | --- | --- | --- |
| This rule, from the moisture alone | 0.26 | 0.25 | 0.76 | 0.71 |
| The amounts of cloud that the service gives itself | 0.33 | 0.30 | 0.63 | 0.67 |

So the moisture that the game already asks for tells more than the amounts of cloud that it also asked for. The service has numbers for cloud at each pressure too, but they are four times too small: 2% of the time, when 8% is seen. Jülich was left out, because its weather model gives moisture over ice.

**Proposed, 2026-12-28:**

- **Clouds are where the air is moist,** up to four layers between 2.5 and 12.5 km, each with its own height, thickness, cover and wind. On real days they follow from the moisture at each height. On ready-made days, the two sliders make the air up there moist, and the clouds follow from that. Nothing says any more by itself where a cloud is.
- **The wide simulation carries that moisture,** so a layer is denser on one side of the country than on the other. What is finer than its cells of 2 km is made up: puffs below 6.5 km, fibres of ice above.
- **The simulation and the picture have the same patches.** Before, clouds far above weakened the sun equally everywhere. Now the sun of each place is what comes through the patch in its way, seen from the side of the sun. In a test on flat grass, with a cover of 40%, the ground gives 222 W/m² to the air in the shade and 287 in the sun, and 93% of the places have both within 40 minutes. Patches pass in 9 to 46 minutes for the middle half, 19 in the middle case. In real skies it is 5 to 40, and 14.
- **Their shade shows** on the ground, on trees and buildings, on cumulus and in the cockpit. Shadows get soft under thin cloud, and go away under thick cloud, while light from all sides grows.
- **Light by height.** Each cloud gets the sunlight of its own height. In the evening, high clouds are still bright when the ground is not, and cirrus has a faint ring 22° from the sun.
- **No rows.** Seen from above, the same patches came back every 33 km. Places are now pushed aside, and some have more cloud than others.
- **What they cost.** For the graphics card, 0.4 ms more at most at 3440×1440, on an RTX 3060 for laptops, and 0.1 to 0.2 less in other views. For the processor, 12 µs for each picture, and 80 ms every 6 s on a thread of its own. The air is saved in a new form, so it is prepared once more.

What stays estimated: how many times such clouds stop light, how thick a layer is when only its cover is chosen, and all shapes. They are still drawn flat.

**Measured, 2026-12-28: should a layer also be higher in one place than in another?** Its amount differs across the country, but its height does not. In January, April, July and October 2025, by day, the lower side of a layer was 400 m higher or lower 100 km away in the middle of the cases, and 1,300 m or more in a quarter of them. It changes as much in 3 hours at the same place, which the game does follow. What counts more is how much of the sky is covered, and that comes out well with a single height:

| Cover of the sky 100 km away | Error | How well it follows |
| --- | --- | --- |
| Heights from the middle, amounts from the air of each place, as in the game | 0.12 | 0.96 |
| The same sky everywhere | 0.27 | 0.76 |

So it stays as it is: 400 m in 100 km cannot be seen from a glider, and nobody would notice it but those who fly far at the height of the layer. There is a little too little cloud far away, 46% instead of 52%, because layers that are not above the middle are missed.

To reproduce it: `tools/skies.py fetch`, then `layers`, and the tests of `layers.rs`; for the heights, `tools/skies.py apart`.

### The soil of a real day

**Proposed, 2026-12-28.** Dry ground warms the air, wet ground evaporates water instead, so thermals are weaker on days after rain. The water that a weather service puts in the soil can't be compared with ours. But it also tells how the ground shares out its heat, between warming the air and evaporating water. Our own ground does the same sum, so it can be done backwards: how wet must the soil be to share out the heat like that?

Compared for LFNL and eight places around, each day from March to October 2025:

- **The mean of a month is about the usual one of our table,** though both come from different models: at LFNL 0.49 in June (table: 0.43), 0.31 in July (0.37), 0.25 in August (0.33). In March, the service has more, 0.76 against 0.47.
- **A single day differs from its month by 0.14** in the middle of the cases, a third of the whole. The next day is like it (correlation 0.74). That is what was missing.
- **From place to place it differs even more:** on 6 September 2025, from 0.14 in the south-west to 0.72 in the north.

So each of the nine places has its own soil on a real day, and in between it is mixed. The sea has none, and on days when the sun hardly warms the ground, the usual one is taken. The ground of the service's model is taken for grass or fields, which is an estimate. Kept days don't have these numbers: ask for them again.

### Less perfect cumulus

**Measured, 2026-12-28:** pictures of "Cumulus" from a dozen places show what was missed: shreds, ragged sides, old clouds that spread out, bases at several heights. Since the air is stirred before the flight, they come by themselves. One thing was still too perfect: seen from less than 100 m below, wide clouds had a smooth ceiling.

The cause is what is too small for the simulation. Just above the bases, the droplets of places 40 m apart differ by 1.1 × 10⁻⁴ kg/m³ on average, about what turbulence gives from those 160 m apart. But the calmest cells had much less, and there the underside was drawn flat. Each cell now has at least that average difference inside it, which moves the underside by 30 m or so. It costs nothing.

### Weather from several places

**Measured, 2026-12-28:** how much the weather of one place says of those around. Between April and September 2025, by day, places 100 to 140 km from LFNL differ from it by 0.9 to 2.2 °C, by 15 to 22 points of humidity and by winds of 4.4 to 7.2 m/s, at the heights where gliders fly. When the sky is grey at LFNL, one of the places around has an open sky in 78% of the hours.

**Proposed, 2026-12-28:**

- **A real day is asked for at nine places,** 100 km apart, with the airfield in the middle, all in one question. The wide simulation begins with what they say, its sides follow them, and so does the average of each 32 km inside, over 2 hours. Everything finer comes from the simulation: thermals, breezes, clouds, storms.
- **Fronts come from one side.** On a real day, because the places say so. On a day of one's own with a second column, changes move over the land with half of the wind at 5,000 m, and at 4 m/s at least. "Some hours later" is the time when they reach the airfield. Forecasters use such a rule for lows and their fronts; the half is estimated.
- **Below 300 m above the ground,** places only differ as they do at 300 m. The lowest air tells more of hills and of the hour than of the weather.
- **Files that were asked for before** still work, with one place.

The simulation was compared with what the service says at 24 places, on four days of 2025 (27 May, 25 June, 12 July, 6 September), at 9, 12, 15 and 18 h UTC. Eight of these places were told to it, and 16 lie in between. How wrong it is, before and now:

| Pressure, and height | Places that were told | In between |
| --- | --- | --- |
| 850 hPa, 1,500 m | 2.0 → 1.4 °C, 19 → 12 points, 5.4 → 2.8 m/s | 1.6 → 1.2 °C, 16 → 13 points, 4.7 → 3.3 m/s |
| 700 hPa, 3,000 m | 0.8 → 0.6 °C, 14 → 6 points, 4.3 → 2.4 m/s | 0.7 → 0.7 °C, 15 → 12 points, 3.7 → 3.0 m/s |
| 500 hPa, 5,600 m | 0.7 → 0.5 °C, 25 → 8 points, 4.4 → 2.7 m/s | 0.6 → 0.6 °C, 19 → 13 points, 4.2 → 3.3 m/s |

- **A mistake found on the way.** On 25 June, the simulation failed: over the sea, cold air lay under much hotter air, and swung faster than a time step of 40 s can follow. Steps are now shorter wherever that happens. This could have happened on other days before.
- **Tried and left out:** the weight of the air of such places, which pushes the wind. The square of the simulation has no real ends, so the push went on for ever.
- **What it costs.** The answer of the service is 150 kB, and comes in 1.5 s. A kept flight of a real day is 170 kB larger. Preparing the air takes as long as before.

**Pressure differs from place to place too,** since 2026-12-28, so an altimeter drifts on the way as it would: by about 9 m for each hPa. On a real day, the nine places tell the pressure. On a day of one's own, a front brings its pressure with it, and the wind above the thermals says the rest: it follows the lines of equal pressure, with the low on its left in the northern half of the world. A wind of 36 km/h goes with 1.2 hPa in 100 km.

On the same four days, places 70 to 140 km away differed from LFNL by 1.1 to 2.0 hPa. Between the nine places, 0.6 to 0.7 of that remains. The rule for the wind would hardly have helped (1.1 to 1.8 remain): the wind was light, and mountains and warm land counted for more. So on days of one's own, the pressure differs by about as much as it should, but nobody should expect more from it.

To reproduce it: `tools/skies.py around <day> <file>`, then the `elsewhere` example of `soaring-core`, with `SAME=1` for one place.

### Layers seen from their own height

**Proposed, 2026-12-28,** after pictures of a real day from 1,200 to 9,000 m. Layers are drawn flat, which showed in three ways:

- **Puffs seen from the side** left white dashes at the horizon. Real ones hide the gaps between them. Far away, where a pixel covers more than one puff, their average is now drawn, denser the more it is seen from the side.
- **Puffs seen from above** were white all over. Each is now shaded by the next one towards the sun.
- **A pink band at the horizon** came from the haze in front of clouds hundreds of kilometres away, worked out as if the sun shone on all of that way alike. From 40 km on, clouds now melt into the sky that is behind them, which takes the round earth into account.

It costs nothing that could be measured. How thick puffs are compared with their distance, 6%, is estimated.

**Found and corrected, 2026-12-28:** a layer disappeared for eyes less than 2.5 km above or below it, so whoever climbed in a wave below a closed sky suddenly saw blue. That was the only way to cross something flat. Now the eye divides the layer in two. The part above it and the part below it are drawn on two surfaces, which it never reaches, and each has as much cloud as is left on its side. Around the eye there is mist as dense as the cloud is there. In a thick grey layer nothing can be seen. It gets brighter with height, until one comes out above it. In a veil of ice, one still sees some kilometres. Clouds of droplets now wet the wing, or put ice on it below 0 °C: 0.03 g/m³ in the middle of the usual closed layer. The colder they are, the more of them is ice, which does not stick.

### Cumulus at the horizon

**Found and corrected, 2026-12-29:** whole rows of distant cumulus were missing just above the horizon, most of all for eyes at the height of the clouds, where one usually flies. A band of empty haze was there instead. Pictures drawn with steps five times as short showed it.

To draw cumulus, each point of the picture follows a ray through them, in 160 steps at most. Most steps went through clear air: a ray only knew how far away the nearest cloud was on a map, so it crept along wherever a cloud was above or below it. Rays that stay level with the clouds had used up their steps long before the horizon.

Now a ray knows how far away the nearest cloud is in any direction. The simulation works this out for blocks of 2 × 2 × 2 cells, and it goes to the graphics card with the clouds, in one or two more levels of them. A ray may take 320 steps, which is enough for all of them. Far away, steps are half as long again, which can't be seen. Times of the graphics card for the clouds, on the same laptop at 3076 × 1283, twice each in turns:

| Seen from | Before | After |
| --- | --- | --- |
| The ground | 4.3 ms | 2.8 ms |
| 900 m, below the clouds | 3.4 ms | 3.2 ms |
| 1,380 and 1,500 m, level with them | 3.7 and 4.1 ms | 4.5 and 5.0 ms |
| 3,000 m, above them | 4.0 ms | 3.1 ms |
| A flight of 25 s, "Cumulus" | 3.0 and 3.4 ms | 3.3 and 3.5 ms |
| A flight of 25 s, "Grey sky" | 4.6 and 4.8 ms | 4.7 and 4.9 ms |

So it only costs more where clouds were missing. With the finest setting for clouds, it costs up to half as much again there. Clouds flicker as little as before, and both eyes of a headset agree.

To reproduce it: set `STEPS` in `clouds.gdshader` to 160, and photograph the same place twice with `--photos=<folder> --only=at_1 --at=43.80,3.78,1380,45,8`.

### Storms seen from outside

**Found and corrected, 2026-12-29.** From above or from the side, storms looked wrong on the day "Storms" in the afternoon. Dark slabs with straight sides stood among them, brown mounds lay at their feet, and their own walls were straight too. These were six separate errors:

- **Storms were drawn twice, once as fog.** The map of fog and low cloud took any cloud with its base below 2,500 m for a flat layer, if no thermals break it into cumulus. The rain of a storm ends the thermals, so its own column counted, from 1.5 to over 10 km high. Now what belongs to a storm is left out, and clouds that the country itself lifts are not layers if they are thicker than 1,000 to 1,500 m. Layers of simulated days with fog or low cloud from the sea are up to some 800 m thick. The thick sheets that the weather has stay.
- **The clouds at their feet were flat.** Where their cold air spreads and lifts the air around, the country makes low clouds. Now they are part of the picture of the storm, as far as its wind reaches (14 km), so they have bumps, light and shade like it. Fog on the ground stays fog.
- **Low clouds had the light of another place.** All of them got the sunlight that passes the high clouds *above the eye*, as strong as at sea level, and none lay in the shade of storms. So when a streak of ice stood before the sun, every low cloud in sight turned brown. Now each gets the light of its own place and height, like cumulus.
- **Straight walls.** The country knows storms in cells of 2 km, and their sides showed. Waves of 9, 4.5 and 2.5 km now bend them by up to half a cell. The wind, the rain and the water of storms are bent in the same way, so one meets them where one sees them.
- **Bumps that jumped.** Every five minutes, a new picture of the storms comes. Their bumps were counted from the corner of that picture, so they jumped by as far as the storms had come. Now they go with them.
- **Grain.** The surfaces of storms, and the veils of ice above them, were full of dark dots. At its surface a cloud is thin, so rays took a step of up to 2 km there and ended deep inside, each elsewhere. Now steps are shorter in droplets. In the veils, the shapes slowly got wider with the height, counted from far away: that sheared them by up to some 40 m for each metre of height. Now one kind of shape fades into the other.

**Measured,** on the same laptop, for clouds at 2146 × 1069, twice each in turns, before and after: 1.4 → 1.9, 2.2 → 2.6, 1.7 → 2.3, 3.6 → 3.8, 2.7 → 3.0 and 2.4 → 2.7 ms with storms in view, and the same as before in a flight without them. Fewer points flicker than before (0.36% instead of 0.45%), and both eyes of a headset agree.

At 16:30 on such a day, 191 of the 16,384 columns of the country still have a low layer, instead of 1,235. They are where old cold air lifts cloud further from the storms.

**Found and corrected, 2026-12-29:** the same smooth banks lay over the country on days without storms, such as "Cumulus" and "Sea breeze" in the afternoon. From below, they looked like huge grey lenses. The map of low layers made them of clouds at the top of thermals, thinner where these are stronger, but a dense cloud hides as much with a third of its droplets. Fog and low cloud from the sea are very different in the simulated country:

| | Connected columns of 2 km | Lower side above the ground |
| --- | --- | --- |
| Low cloud from the sea | 7,100 to 7,800 | 150 m |
| Clouds at the top of thermals | 1 to 67 | 400 to 2,000 m |

So low clouds that begin more than 250 to 600 m above the ground are now lumps with gaps between them, as under grey skies: the more gaps, the stronger the thermals are and the less such cloud there is within 7 km. Where they would cover less than 40% of the sky, there are only the cumulus of the other picture, which used to be missing there. Both in the same place would stick out of each other. The edges of real layers fray in the same way. It takes no more time: 136 and 138 pictures per second instead of 137 and 139.

To reproduce it: `godot --path game -- --photos=<folder> --only=at_1,at_2 --fly --start=high --day=Storms --set=hour:16.5 --at=43.80,2.80,6000,270,-3/43.80,2.80,3000,275,3`. A test makes a stormy afternoon and looks for fog in storms.

### Does lift repeat every 10 km?

**Measured, 2026-12-28.** The simulated square is 10.2 km wide, and the air that a glider leaves behind comes back in front of it. Flights of 60 km straight ahead at 28 m/s, 900 m above the ground, tell how much the lift is like that of one square earlier. 1 is the same lift, 0 has nothing to do with it:

| Heading | Above flat grass | Above real ground |
| --- | --- | --- |
| 0° | 0.62 | |
| 2° | 0.33 | |
| 4° | 0.18 | |
| 8° | 0.03 | |
| 17° | 0.04 | |
| 45° | 0.06, but 0.29 after 14.8 km | |
| 80° | | 0.10 |
| 90° | 0.54 | 0.20 |

Other distances give 0.1 to 0.2 by chance. So lift repeats only within about 3° of north, east, south and west, which is 7% of all headings, and only for those who fly 10 km without turning. Real ground, with its own warm and cool places, takes most of the rest away.

**Proposed: leave it.** Moving the air that comes back to one side would not help: with the same shift each time, lift repeats at another heading, and clouds would be cut 5 km from the glider. A wider square costs far more.

To reproduce it: the `repeats` example of `soaring-core`.

### After sunset

**Proposed, 2026-12-28.** High clouds were already lit from below by a sun under the horizon, as the light at each height is worked out. But hardly anybody could see it: two minutes after sunset, everything was almost black. The ground had no light at all from the sky then, and eyes, which get used to the dark, were only allowed for by day.

- **Light on the ground** now comes from the simulated sky too. It gives 102,000 lux at noon in summer, 590 when the sun disappears and 6 when it is 6° below the horizon. Usual figures are 100,000, 400 and 3.4.
- **Eyes get used to the dark:** from the light of a sun 2° high down, things look only as much darker as the light to the power of 0.25. That number was chosen by eye. Nothing changes by day.

Half an hour after sunset, one can still find an airfield and land, as outside.

### Sheets of low cloud

**Found, 2026-12-28:** days that were grey came out blue. The game only knew the moisture at each height, in steps about as thick as a sheet of stratocumulus, and that alone did not make one. On 20 March 2025, low clouds covered 82% of the sky around LFNL, and 2% of the simulated one. That is no rare day: from March to October 2025, they covered more than half of the sky all day long on 16% of the days, and more than 80% on 7%.

**Measured** in 3,600 hours at 25 places around LFNL, on six days of 2025: how much low cloud the service gives for the moisture of its moistest low level.

| Humidity | below 60% | 60 to 70 | 70 to 80 | 80 to 85 | 85 to 90 | 90 to 94 | 94 to 97 | 97 to 99 | above 99 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Low cloud | 3% | 8% | 12% | 21% | 26% | 41% | 59% | 69% | 90% |

In 7% of the hours when more than 80% of the sky was covered, no low level was moister than 80%. So moisture alone can't tell, and the amount is asked for.

**Proposed:**

- **The service says how much, the air says where.** A sheet lies in the moistest of the air below 2,500 m, or on the hills that reach it. It is 150 to 550 m thick, the more it covers the thicker. Real ones are mostly 200 to 500 m thick, and a half of them more than 420 m at our latitudes.
- **Its droplets increase from its lower side to its top,** as in air that rises. It holds about 180 g of them above each square metre: real ones, 50 to 200.
- **Less than 40% is left to the cumulus** on real days, because the service counts them as low clouds too. From 60% on, all of it is a sheet.
- **It has gaps and lumps,** carried by the wind and the same in the air and in the picture. The sun comes through the gaps, thin parts are brighter from below, and thick ones are dark. Gaps that thermals have opened count too.
- **On days of one's own,** a slider chooses it, and there is a 14th ready-made day, "Grey sky".
- **Days that were asked for before** don't have the amount: the table above then gives it from the moisture.

| Low cloud over 25 places up to 140 km from LFNL, mean of 9, 12, 15 and 18 h UTC | Service | Before | Now |
| --- | --- | --- | --- |
| 20 March 2025, a grey day | 82% | 2% | 53% |
| 19 October 2025, grey and broken | 55% | 8% | 28% |
| 12 July 2025, mostly cumulus | 29% | | 15% |

Much of what is still missing lies between the nine places that the game knows. Where the service says 100% at one of them, it is mostly 85 to 98%. Knowing the air at 25 places instead would take three times as much from a free service. Simulating a finer grid of its weather in between changed nothing.

**Measured:** on the day "Grey sky", the strongest twentieth of the air rises at up to 2.2 m/s, and at 3.3 m/s if the sheet is taken away. At 3440×1440, a picture of it takes the graphics card of the development computer 10 ms from the ground, 12 ms from above and 14 ms with the eye inside the sheet, instead of 5 ms for the same day without the sheet. A half to two thirds of that increase is the sheet, the rest its cumulus, which fill more of the air. Shapes from a picture made beforehand and fewer looks into each lump had already saved up to a fifth. A half of the steps would save 2 ms more, but edges would be coarser.

**Found and corrected, 2026-12-29:** compared with a picture made with very short steps, the sheet was smeared. Its lower side was smooth instead of lumpy, and its edges had streaks like combs, because neighbouring points of the screen looked at different distances. Now:

- **All look at the same distances,** every 50 m near the eye and every 2% of the distance further away. Where they meet a lump, the last step is halved twice, because one sees little more than the surface of a dense cloud.
- **Sheets and fog are drawn in a smaller picture,** like the cumulus. Only points of the screen that show something standing in the layer, such as a mountain in cloud or a valley in fog, still follow their own light.

| Graphics card, "Grey sky" at 3440×1440, scene and clouds | Before | Now |
| --- | --- | --- |
| On the airfield | 8.8 ms | 7.9 ms |
| At 600 m, below the sheet | 9.5 ms | 8.3 ms |
| At 2,600 m, above it | 7.9 ms | 7.0 ms |
| Among trees in the cloud | 12.4 ms | 12.8 ms |
| At the height of its top, among mountains | 15.3 ms | 16.9 ms |

In flight below the sheet, whole pictures take 8.3 ms instead of 9.6. In pictures taken every 5 m, points change a little less evenly than with steps five times as short, by 13%, and up to twice as many jump, almost all on edges that move. Both eyes of a headset see the same. Still wrong: at exactly the height of the top, a cumulus that stands in the sheet is cut by a few level lines.

To reproduce it: `--photos=<folder> --day="Grey sky" --at=43.80,3.78,600,160,2`, with `FOG_NEAR` at 10 and `FOG_FAR` at 0.004 in `fog.gdshaderinc` for the picture to compare with, and `FOG_LOOKS` at 400.

**Found and corrected** on the way: water was first added to the air without cooling it. What condensed then heated the air, and below the grey sky there were stronger thermals than on a blue day: 3.4 m/s instead of 0.9 in the wide simulation. The test `a_grey_day_is_cool` now watches over that.

Source: R. Wood, Stratocumulus clouds, Monthly Weather Review 140, 2012. To reproduce it: the `elsewhere` example of `soaring-core`, with `MAP=1`; the `bases` example with `DAY=76 HOUR=12.5 FROM=300 WIND=5.56 ALOFT=8.33 WARM=13 DEW=6 TOP=1500 LOW=0.8`; and `cargo test --release -p soaring-core sheets`.

### The steady rain of fronts

**Measured, 2026-12-28.** The simulator only had rain from storms. But near LFNL, most of the rain is of the other kind, from thick clouds of middle height in calm air. In 2024 from June to October, and in 2025 from March to October, 70% of the wet hours by day were like that at two places, with 85% of the water. Such an hour has more than 0.3 mm in half of the cases, and more than 2.9 mm in one case of ten.

It is far from even. In AROME, the fine weather model of Météo-France with cells of 1.5 km, over 100 km around LFNL, in 50 such hours on five days of 2025:

| Rain on average, mm/h | Part of the land that stays dry | Spread, compared with the average | The same in the simulator |
| --- | --- | --- | --- |
| 0.1 to 0.3 | 69% | 2.4 | 65%, 2.0 |
| 0.3 to 1 | 46% | 1.9 | 42%, 1.6 |
| 1 to 3 | 16% | 1.1 | 14%, 1.2 |
| more than 3 | 2% | 0.8 | 2%, 0.9 |

**Proposed:**

- **The weather says how much water condenses, the simulated air does the rest.** The air of a front rises a few centimetres each second over hundreds of kilometres. The simulated country is too small for that, so the amount is given. From there on, nothing is new: the water falls as snow, melts, partly dries up in dry air, cools it, and wets the ground. Thermals then end by themselves.
- **A pattern that the wind carries makes it uneven,** as much as in the table, and about as much alike at places 10, 20 and 30 km apart: 0.60, 0.30 and 0.11, where the model has 0.59, 0.31 and 0.15.
- **On a real day,** it is the rain that Open-Meteo gives at the nine places, without its showers, if clouds of middle height cover more than half to four fifths of the sky and the air has little energy for storms. That takes 86% of the water by day. The simulated storms are for the rest. Days that were asked for before don't have it.
- **On days of one's own,** a slider chooses it, up to 5 mm/h. "A front comes near" ends in rain after two hours.
- **It makes no lightning.** Air must rise faster than 4 to 7 m/s for that (Zipser and Lutz). At first, quiet rain had 92 flashes in half an hour.

| Asked for, mm/h | Condenses over this country | Reaches the ground |
| --- | --- | --- |
| 0.3 | 0.18 | 0.14 |
| 1 | 0.73 | 0.56 |
| 5 | 3.98 | 3.67 |

The second column differs from the first because the country has only a part of the pattern, sometimes a drier one. The air takes no longer to prepare.

What it does not do yet, or not well:

- **Real days get a little too little.** The service tells what reaches the ground, and here that is what condenses. In the example above, a tenth to a quarter of it dries up on its way. In a test with 0.4 mm/h, 40% did in moist air and 88% in dry air.
- **A sharp line of heavy rain** at a cold front is only there if storms make it.
- **Between the nine places** the average is guessed, as for low cloud.
- **Snow on the ground** does not show, however cold it is.

Sources: [Open-Meteo](https://open-meteo.com), CC BY 4.0, with the model AROME of Météo-France; E. Zipser and K. Lutz, The vertical profile of radar reflectivity of convective cells: a strong indicator of storm intensity and lightning probability?, Monthly Weather Review 122, 1994. To reproduce it: `tools/rain.py`; `cargo test --release -p soaring-core front -- --include-ignored --nocapture`; and the `storm` example with `RAIN=1`.

### Broken lumps of low cloud

**Found and corrected, 2026-12-29:** from above, lumps of low cloud with wide gaps between them looked like pebbles. Real ones that break up are ragged, and closed sheets are smoother. So the outline now depends on how much of the sky they cover: the smallest shapes count four times as much as before where there are few, and a little less in a closed sheet. The tufts on their sides are larger too, but at most about 60 m, or thick sheets look like torn paper. All by eye, compared on "A front comes near" and "Grey sky", from above, inside and below. Lumps cover as much of the sky as they should, as before, and take as long to draw (4.7 ms at 3440×1440, for all clouds of "Grey sky").

### Cumulus under a sheet of low cloud

**Found and corrected, 2026-12-29:** under a closed sheet, some cumulus were dark and hard against it, and others shone blue and white. They got the full light of the sun and of the clear sky, as if there were no sheet above, while the land and the sheet itself were shown as eyes see them that are used to a grey sky. Cumulus now get the light that the sheet lets through, on average around their place, and are seen with the same eyes. Above the sheet and on days without one nothing changes, both eyes of a headset agree, and it costs nothing that could be measured.

### Tops of cumulus that were cut

**Found and corrected, 2026-12-29:** from above, some large cumulus had smooth flat patches on their tops. Clouds were only looked for up to 400 m above the highest thermals that the country is expected to have, because the levels of the simulated air are equally thick up to there. Some cumulus shoot higher. On "Cumulus", in the half hours after 12:30 and 15:00 UTC, up to 614 of the 65,536 columns had cloud in the last level that was looked at.

The simulated air goes on for another 2,200 m, in thicker levels. Clouds are now looked for up to 1,500 m higher, as far as there are any. They went 30 to 90 m higher on that day. It takes 54 ms instead of 51 every few seconds, away from the display. The test `a_cumulus_that_shoots_up_is_not_cut` keeps it so.

### The horizon seen from above the haze

**Found and corrected, 2026-12-29:** from above the top of the haze, for example at 1,700 m on "Calm evening", far land was a flat grey band with a sharp edge under a bluer sky. The haze in front of things was worked out as if all the air on the way were mixed. In truth the clear air near the eye covers the grey air further away, and the sun shines brighter and bluer there. The picture of the sky takes that into account, so land and sky did not meet.

Now the air above the top of the haze and that below it are worked out one after the other, each with a light of its own. Compared with following each ray exactly, for places 5 to 130 km away, with the sun low and high, in five kinds of haze, in steps of a screen that has 255:

| | Before | Now |
| --- | --- | --- |
| Eye above the haze | 6.5 on average, 75 at most | 2.0, 32 |
| Eye in the haze | 3.1, 47 | 2.7, 38 |

The largest differences are close to the sun, away from it 9 at most. It takes no measurable time, and both eyes of a headset agree as before. A test compares the two ways: `cargo test --release -p soaring-core --lib sky`.

### Light under a closed sky

**Found and corrected, 2026-12-28.** Three things were wrong under grey skies, and showed most in rain:

- **The haze was lit as if there were no clouds,** so a bright glow stood around the hidden sun. Now it gets the sunlight that the layers and the fog let through. What they turn aside comes from the whole sky, but only from above, so it counts for 0.6 of that from all sides, with what the ground sends back up.
- **The ground was violet.** Light that has come through a cloud was multiplied by the colour of a blue sky, and numbers for the screen were added as if they were amounts of light. Now it has the colour of the sun, and the picture of the blue sky counts only as much as one can see of it.
- **It was darker than it looks to people.** Below layers that let less than 60% of the light through, eyes get used to it. Everything is then drawn brighter, by the light to the power of -0.25. By eye.

Days with a clear sky or scattered high clouds look as before. The shade is the average of the region: single patches don't show in the haze, but it doesn't flicker either.

### How long the air takes to prepare

**Measured, 2026-12-28,** on a laptop with a processor of 6 cores, with the usual cells of 32 m. Stirring the air for two hours before a flight had made players wait almost twice as long, which nobody had noticed:

| | Usual day | 27 May 2025, from 11:00 UTC |
| --- | --- | --- |
| Before | 135 s | 177 s |
| Shorter warm-up | 101 s | 120 s |
| Published versions, compiled with more care | 86 s | 104 s |

Version 0.2.0, without the stirring, takes 112 s for the usual day.

**Proposed:**

- **A warm-up of 20 minutes instead of 40** on cells of 64 m, and of 2.5 minutes instead of 4 on those of 32 m, but 140 minutes of stirring instead of 120, which costs little. The warm-up dates from before the stirring. At three hours of the same day, the strength of lift at three heights, the width of thermals and the amount of cumulus differed by less than from one hour to the next.
- **Cells of 60 m are stirred too,** the "Fast" choice, on cells of 120 m. Clouds were more alike there.
- **Published versions are compiled as a whole,** by `tools/package.py`. The air is then simulated 15% faster, in flight too. While developing, that would make each change take 80 s instead of 24.

Three fifths of the time goes to moving wind, warmth and water from cell to cell. Smaller or larger blocks of cells for each thread make no difference, and arrays aligned with the lines of the processor's fast memory save 4%, which is not worth the unsafe code.

**Measured, 2026-12-29:** days with strong wind take longer. With cells of 40 m, "Wave and rotor", with 115 km/h aloft, needs 107 s where "Cumulus" needs 65. A step may not be longer than the wind takes to cross a cell, so there are 2.5 times as many. Late starts take longer too: the country around is simulated from the morning on, which took 1.6 times as long for 18:18 UTC as for 13:00 on "Grey sky", whatever the width of the cells. Nothing was changed: players may choose wider cells.

To reproduce it: the `prepare` example of `soaring-core`.

**Found and corrected, 2026-12-28:** prepared air was kept, but on some days refused, so that the same day was prepared again before each flight. How high the thin levels of the air reach depends on the highest thermals of the whole country, and was worked out again from a country that had meanwhile changed. That height is now kept with the air. `game/tests/flying.gd`, which plays the game without a display, found it: on the days that it tries, kept air must now be ready within 30 s.

Still open:

- **Low cloud between the nine places** of a real day is a guess, and only one low layer is drawn above each place.

Sources: S. de Roode, P. Duynkerke and H. Jonker, Large-eddy simulation: how large is large enough?, Journal of the Atmospheric Sciences 61, 2004; H. von Storch, H. Langenberg and F. Feser, A spectral nudging technique for dynamical downscaling purposes, Monthly Weather Review 128, 2000; Cloudnet, of the European research infrastructure ACTRIS, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/): stations of Granada, Jülich, L'Aquila, Lindenberg, Munich and Palaiseau, products "classification" and "weather station"; [Open-Meteo](https://open-meteo.com), CC BY 4.0, for the air above them. To reproduce it: `tools/skies.py`, with the `bases` example of `soaring-core` for the simulated days, and `places` for how bases rise.

## 45. What if files are damaged, or the weather makes no sense?

**Proposed, 2026-12-28:** whatever is read makes sense, or it is left out, and the rest goes on. Files are cut short when a computer stops or a disk is full, copied badly, or written by another version. Each is checked where it is read, not where it is used.

**Found and corrected, 2026-12-28,** by damaging files at random:

| File | Before | Now |
| --- | --- | --- |
| Settings | One value of the wrong kind, and pages of the menu stayed empty | That one is as usual. They are also written whole or not at all |
| Kept flights | One damaged description hid all the good flights | Only that flight is left out |
| Flight from a recorder (IGC) | One wrong time lost all lines until that time, or made hours out of minutes | Only that line is lost |
| Prepared air | Not checked: one wrong number would have spread through the whole air | It carries a checksum. If it is wrong, the air is prepared again |
| Weather of a real day | One word instead of a number stopped the reading, and any number was believed | Levels that no air on earth has are left out, and the rest is brought within what weather on earth can be |
| Terrain | A damaged list of tiles was believed | It is refused, with a message |
| Windsocks, runways and lines | One wrong digit could hang a cable across the world, on endless poles | That line is left out |

**Found and corrected, 2026-12-28:** the wind far above the thermals could reach twice that at 5,000 m only 1,000 m higher, if the thermals went up to 4,000 m. Now it reaches that at the height of jets, 9,500 m, at the earliest. Trying weathers at random found it. Since then, 36 of them were flown through for five minutes each, up to 6,000 m, and all were fine: at most 67 m/s of wind, and 12 of lift.

To reproduce it: `crates/soaring-core/tests/damaged.rs` and `game/tests/damaged.gd` for the files, and `crates/soaring-core/tests/weathers.rs`, which sets the sliders of the weather at random, half of the time at one of their ends, and flies through the air that comes out.

## 46. How do hedges, roads, water and fields come closer to real ones?

**Decided, 2026-12-29:** hedges, roads and water are drawn from the lines of the map. Reason: the project owner asked for it. They left it open whether crops should follow. Of these, **only vineyards** are done, because they matter most to a glider here: 22,000 hectares were declared in the area, some of them right beside the runway, and until now one could land on them as on a stubble field. How it is done was proposed, and is still to be tried by the project owner.

**Hedges.** BD TOPO has them as lines. The survey shows how high they are, so bushes fill them down to the ground. Where the survey shows nothing but both the map and the images have a hedge, it gets a usual height of 2 m, which is estimated. A few gaps remain where neither survey nor images show more than grass.

**Roads and water** come from BD TOPO as lines, and each tile gets a small picture of how far every place is from their edges. Between two points of such a picture the distance changes evenly, so the edge is sharp from any height, where the images are blurred. The land cover map corrects two things:

| Finding | What is done |
| --- | --- |
| Roads on the images lie some 0.7 m beside those of the map | Each is moved onto its asphalt |
| Many rivers of the map are dry beds of stones on the images | Water is only drawn where the land cover map has some, or where trees hide it |

**Water** mirrors the sky and the sun. How much depends on the angle, and how wide the glitter is on the wind near the ground, as measured from the air by C. Cox and W. Munk. It does not mirror hills, trees and single clouds.

**Rows of vines** are found on the images: for each field, which way they go, how far apart they are and where they stand.

| Check | Result |
| --- | --- |
| Rows found on images of 86 cm and of 20 cm | The same in 99% of fields or more, so the coarse ones, which cover the whole area, are enough |
| Rows found, against those seen on the images | Half of them within 3 cm, 95% within 11 cm |
| Laser survey, which was not used for it | 0.62 to 0.64 m high on the rows, 0.55 m between them |

Fields whose rows don't show clearly get none and stay flat, such as those of young plants.

**What a pilot sees and feels.** Up to 170 m around, each row stands where it is, some 1.6 m high. Further away, the ground takes the colour of the leaves, the more the lower one looks at it: seen from above, there is soil between the rows, and seen from the side there is none. A glider that lands among them breaks, and stops within some 20 m. The height of the rows and how they hold a glider back are estimated.

**What it costs.** At 3440 × 1440 on an RTX 3060 laptop, in turns: 0.7 to 0.9 ms more for each picture right above vineyards, and 0.2 to 0.4 ms over a village, a lake and the coast. The files of roads, water and vineyards hold 15 MB. Hedges add 3.1 million bushes to the 15.4 million trees and shrubs, and 27 MB to their files.

**What was left out:**

- **Other crops.** Wheat or sunflowers may be bare soil, stubble or 2 m high, depending on the month. The images show one day of one summer, so crops that stand would seldom fit what one sees.
- **Orchards and olive trees.** Those above some 2 m stand already where the survey and the land cover map have a tree. Their rows are not looked for.

Sources: C. Cox and W. Munk, Measurement of the roughness of the sea surface from photographs of the sun's glitter, Journal of the Optical Society of America 44, 1954. To reproduce it: `tools/terrain/scenery.py`, `tools/vines.py` for the picture of a row, then `cargo test --release -p soaring-core --lib -- ways` and `--test obstacles`.

## 47. What does the new interface look like?

**Decided, 2026-12-29:** as below. Reason: the project owner approved the design and its drawings. It is step 4 of the [roadmap](roadmap.md#4-new-interface).

| Question | Decision |
| --- | --- |
| The look | "Open sky": the running landscape fills the screen, and a few large words stand on it at one side, which is darkened. Panels are dark grey glass, only where words would be hard to read. Two others were drawn: a solid white panel, which hides 40% of the landscape, and an instrument panel, which has room for few words |
| The pages | The first page starts the last flight again with one click, any other day with three. The page with three tabs disappears |
| Waiting for the air | Players may fly at once in still air, if the flight begins in the air. The wind of the prepared air then comes in over some 30 seconds |
| Air prepared behind the first page | That of the last weather, with a setting to turn it off, because the processor works hard for one to four minutes |
| Colours | Those of handles in real gliders (CS 22.780), below. Yellow takes the place of orange |
| Letters and icons | Barlow and Lucide |
| When players get it | All together, as version 0.4.0. Since later on 2026-12-29, that version waits for more features, still to be chosen, because the project owner doesn't want to rush it |

| Colour | In a glider | In PicSim |
| --- | --- | --- |
| Yellow | Cable release | The one next step on a page, and the frame around what the keyboard is on |
| Blue | Airbrakes | Airbrakes, and the second of two things that are compared |
| Green | Trim | Trim, and what went well |
| Red | Emergency release of the canopy | Danger, limits, and removing something. Nothing else |
| White | Opening the canopy | Words, and what is chosen |

A word or an icon always says the same as the colour. The threads of wind keep theirs, because they belong to the landscape.

**What was found in version 0.3.0:**

| Finding | Measured |
| --- | --- |
| One page made the words of all pages small | The weather page needed 989 pixels of height, and all words shrank to make it fit. In a window of 1280 × 720, they were 12 pixels high instead of 17 |
| Everything asked for numbers or names | 26 sliders for the weather, 108 gliders and all airfields as lists, 24 settings in one column |
| Waiting was empty | A percentage, for one to four minutes |

**What was tried before deciding,** on an RTX 3060 laptop:

| Question | Result |
| --- | --- |
| What do blurred panels cost? | Twelve of them take 2.3 ms more for each picture at 1920 × 1043 than plain ones, so there are none in flight. The pages of step 1 have one each, which takes some 0.5 ms at 3076 × 1283 |
| Can one fly while the air is prepared? | Yes. For 80 seconds it stayed at 60 pictures per second. One picture in a hundred took more than 23 ms, and a single one 142 ms |
| Does the glider jump when the simulated air arrives? | On a calm evening, it gained 3 km/h. In strong wind it lost 22 km/h at once, with a load factor of 0.39, close to its stall. So the wind must come in slowly |

**Order of work.** After each step the game works fully.

1. The look, for all pages of today.
2. The first minute: first page, very first start, "Your flight", the waiting page, flying in still air.
3. Weather: a section through the sky, cards, all values, a real date.
4. Gliders in the scene, as pictures by family, and two side by side.
5. Start, on a map.
6. In flight: messages, figures, keys, pause, end of the flight.
7. Lessons, debrief, logbook and replay.
8. Settings and controls, then television and headset.
9. A trial with people who have never seen it.

Steps 1 to 8 were done on 2026-12-29. Each page was compared with its drawing, at the same size.

**What was found while building it:**

| Question | Answer |
| --- | --- |
| Where do the hills of the weather pictures come from? | From the relief itself: a cut through the airfield, in the direction in which the land climbs most. The sea ends where less than two thirds of the way has been water, because ponds and banks of sand lie between it and the land |
| Where do the names on the map come from? | Airfields are those of the terrain. Thirteen towns and summits are in `game/places.gd`, from general knowledge, to about a kilometre. The height of a summit is that of the relief |
| How does it know how long the air takes? | It remembers how long this computer took for each detail of the air. Before the first time, it takes the seconds measured on a laptop with an RTX 3060 |
| What did the figures of a glider cost? | 223 ms each time a page asked for them. They are kept now, and worked out by several cores at once. Pages that show a glider open in 130 to 230 ms, the others in less than 15 ms |
| Can the pages be read in a headset? | Not those through which the landscape shows: soft words vanished before a bright sky. There, all pages have a dark background, and the panel has room for whole pages. Both eyes agree, seen with Godot's simple stereo; Monado was not available |
| What happens if a glider hits a tree in the air? | The page about the landing failed, because there was no landing. It now says what broke, and a test covers it |
| What if one watches a flight, or leaves it, before its air is ready? | The air began from nothing again, which took minutes. Now its preparation goes on, and a flight can be watched at once, without clouds until they are there |

**One map for every start, 2026-12-30.** Reason: the project owner asked for it, after trying two maps: one of the open land, for the start, and one of the world, for downloads. How it works is proposed.

| Choice | Reason |
| --- | --- |
| **One map from the whole earth down to a single runway.** The wheel of the mouse or three buttons make it larger and smaller | Asked for |
| **A flight starts anywhere in the sky.** At an airfield, it can also start behind a winch or an aeroplane, in the circuit or on final approach | Asked for. Elsewhere there is no runway |
| **One start in the sky, 200 to 4,000 m above the ground,** instead of two at 900 and 2,500 m | The same slider serves everywhere. Settings and kept flights that still say 2,500 m are understood |
| **It begins towards free air.** The glider heads south-east as before, or else for the nearest of eight directions with 120 m of room over the next 3 km | One can now start beside a mountain |
| **Coarse land is good enough for the sky,** that is up to two squares around those in full detail. The page says that it is blurred from low down | One could already fly there from a runway. It also makes the choice much larger: 280 km around LFNL instead of 110 |
| **Where there is no land, the same panel downloads it.** Where there is some, "Scenery" is beside "How you begin" | One place for both, without a second page |
| **A place has a name:** over a summit, or so many kilometres from the nearest airfield. Farther than 150 km from any, latitude and longitude | People say it like that |
| **Lessons still begin at an airfield,** the nearest one | They need its runway. The flight computer leads back there too |

**Land is called scenery, 2026-12-30.** Reason: the project owner did not see what the page meant. In English, "Land around it" and "How much land" on a page about starts read like places to land. The page now says "Scenery" everywhere, begins with what that is, and says how much of it is "on this computer". The folder and what it all takes on the disk moved to the settings, in a new group "Scenery" with the finer images.

**Still open:** who takes part in the trial, and whether a function is missing from the new pages. Reading a map with the headset, or with a cockpit's buttons only, has not been tried.

Sources: European Union Aviation Safety Agency, [Certification Specifications for Sailplanes and Powered Sailplanes (CS-22)](https://www.easa.europa.eu/en/downloads/131414/en), paragraph 22.780; [Barlow](https://github.com/jpt/barlow), SIL Open Font License 1.1; [Lucide](https://lucide.dev), ISC licence.

## 48. What shows before the first page?

**Decided, 2026-12-29:** an icon and a start screen of its own, and on Linux a launcher. Reason: the project owner asked for them, before more features. Until then the game had no icon, and showed the grey screen of the engine for some three seconds, then empty haze for two more, until the ground was there.

| Question | Decision |
| --- | --- |
| The picture | Pic Saint-Loup and the cliff of Hortus from the east, with the Twin III. The skyline is worked out from the relief of the game, and drawn 1.65 times steeper than it is. `tools/pictures/pictures.py` draws it |
| Until when it stays | Until no tile of the landscape is missing, six seconds at most. Any key or click ends it. A line under the name fills meanwhile |
| In a headset | It doesn't show: there, the first page opens at once |
| The icon | The same mountain, and the Twin III with half its span, so that it can still be told at 16 pixels |
| The launcher | A switch in the settings, under "General", which was called "Language and words". It is off until the player wants it, because a game that comes as a folder should not write elsewhere by itself. When the folder has moved, the launcher follows at the next start |

**What was found while building it:**

| Question | Answer |
| --- | --- |
| Does the picture jump when the game takes over from the engine? | No. Photographed from outside at 1600 × 900, only the line differs |
| Does the icon show on the window? | On GNOME, only once the launcher is there: that desktop takes icons from launchers, and doesn't let a program set one |
| Do launchers work in any folder? | GNOME refused one with a percent sign in the name of the folder. It then starts through `env`. Spaces, quotes and other signs are tested too |

## 49. How do gliders and cockpits come to look real?

**Decided, 2026-12-29:** the Twin III first, outside and inside, made in Blender without photographs of our own. Reason: the project owner asked for it as the next step, and chose Blender from the ways proposed. Blender is only needed to change a model, not to play or to build the game.

**Decided, 2026-12-29:** players will replace instruments by others in the milestone after this one. So each instrument is an object of its own from the start, and holes have the usual sizes. Reason: project owner's request.

| Question | Decision |
| --- | --- |
| How a model is made | A script, `tools/models/twin3.py`, takes the hull that the simulation flies and builds the rest around it. So anybody can see where each size comes from, and change it. See [its README](../tools/models/README.md) |
| What is measured and what is estimated | The two boards and their holes are from drawings to scale in the flight manual of the Twin II, colours and canopies from photographs. Seats, side walls and depths are estimated |
| Instruments | All faces are drawn in one picture, each in a place of its own. A `Dial` shows one of them in a hole, a little behind its glass. A table says which one is in which hole |
| Which are in the holes | Those of the manual. Where it leaves a hole open, or puts the control unit of a variometer, one that the game already has |
| Light | How much of the sky each place sees, with what the other surfaces send back, is worked out in advance in Blender. The sun is not: it comes through the canopy, and frames and pilot throw shadows that move |
| The pilots | Both have hands on the stick and feet on the pedals, which move with them. The first pilot's left hand takes the airbrakes, and goes back to the knee 2.5 seconds after they are closed |
| Wings and tail | Still drawn from the outlines, as for all gliders, because they bend and turn. The Twin III has got its tips, which are turned down and have a small wheel |
| The other 107 gliders | Keep their computed hull and cockpit, now with the same separate instruments. Changed on the same evening: see below |

**What was found while building it:**

| Question | Answer |
| --- | --- |
| Does it need the heavier renderer of the engine? | No. Pictures of the same cockpit from both could not be told apart, so the lighter one stays |
| Does the model stay what flies (F11)? | Yes: `tests/cockpits.gd` compares them, and fails beyond 2.5 cm. The build stops if a part from inside sticks out. It found a fist and a shoe that did |
| Do shadows in the cockpit spoil those on the ground? | No. Both share one picture of shadows, but the ground with and without them differs by less than half a percent, and nothing of it can be seen |
| How far do they reach? | 3.5 m around the seat, so that they are fine enough for a hand. From outside, as far as the whole glider |
| Do both eyes agree? | Yes, tried with the engine's simple stereo, looking at the board, the hands and the side walls |
| Does it make the game slower? | A little. With the Twin III and the new pages, each picture takes 0.45 ms more on the graphics card than in version 0.3.0 and 0.25 ms more on the processor, of the 16.7 ms that 60 pictures a second allow. The model and its shadows take most of it. Every 8 seconds a few pictures come late, up to 20 ms, as they already did in 0.3.0: that is still to be looked into |
| In front of a real cockpit? | Nothing of the drawn one shows, only the dials that were chosen, and the shadow of the hull stays |

**Decided, 2026-12-29, after the project owner had tried it:** all gliders must look real, not only the Twin III. The people looked like dummies, with hats instead of a bob, the interior was sparse, nothing was mirrored in the canopy, and only one type had a board of its own. This comes before all of France.

| Question | Decision |
| --- | --- |
| What paint and glass mirror | The sky that is drawn, the simulated clouds, the haze and the ground, worked out in the shader for each point (`around.gdshaderinc`). The engine's own reflections knew no clouds and no ground. On a page, which has no sky, they see a plain studio |
| Why it looked like a toy | Mostly because white paint in the sun was drawn as pure white, which has no shape. It is darker now, waves a little, as real skins do, and gets blue light from above and brown from below |
| The canopy from the seat | Has a look of its own: fine scratches that light up around the sun, and a weak mirror of the cockpit. Since 2026-12-30 that mirror shows what is really there. The game photographs the cockpit once from above, without light, when the view from the seat opens, and the canopy lights this picture with the present sun. So it costs almost nothing in flight, but hands do not move in it |
| The people | Three real human shapes from [MakeHuman](http://www.makehumancommunity.org), a man, a woman and a younger man, with skin, eyes, hair and clothes that the community gave to the public domain. The bob, soft with a short sloping brim, and the four belts are made here. They have a skeleton: hands take the stick and the levers, feet the pedals, and the head looks where the player looks |
| One cockpit for each glider, or one builder for all? | One builder, `game/interior.gd`. It fits seat, side walls, stick, pedals, levers, canopy frame and lining into the hull that the simulation flies, by the way the type is built: glass fibre, wood, or steel tubes with fabric. So all 108 have the same detail, and one that is added later has it by itself. Hand-made models of 108 types were never within reach |
| The model of the Twin III | Only its hull, frame and glass are still made in Blender. Its cockpit comes from the builder, with the boards of the flight manual |
| Which board | Each type has its own entry in `game/boards.json`: shape, holes, colours and the instruments it is delivered with. The Twin III and the Twin II have those of the manual. Since 2026-12-30, others follow photographs of the board of that type on Wikimedia Commons, measured against the known size of a dial: 25 since 2027-01-01. The remaining 81 are **estimated**, most of them after the closest relative of the same maker and age. `source` in each entry says which |
| What if a board does not fit | The outline gives way to hull and legs, and a hole moves to the nearest place where it lies on the board and beside the others. The test stops if one finds none. Screws, switches, fuses and type plates take what is left |
| What each eye sees mirrored in a headset | Paint, skin and lining mirror for each eye, as in life. The canopy from the seat does not: it is a hollow mirror so near that both eyes would get pictures too far apart to join, which tires. So it is worked out once, from the middle between the eyes, and lies on the glass. Tried on 2026-12-30 with the engine's simple stereo, not yet in a real headset |
| What is on the outside | Since 2026-12-30: registration on both sides and below the left wing, its last two letters and a small flag on the fin, and the name of the type. All of it is drawn into one picture for each glider and laid on by the shader of the paint. Registrations follow the French pattern, are **invented** from the name of the type, and may be those of a real glider by chance |
| Wheels and small parts | Real wheels, in a well with doors where they fold away. A seam around the canopy and around closed doors. White tape on the gap of the wing and a tube for the total energy on the fin of glass-fibre gliders, a tube on the nose of older ones, a rubber-sprung skid of ash, and a little dirt below and behind the wheel, most on old gliders |
| Open cockpits | The head sits 20 cm ahead of the wing, not below it, behind a small windscreen with a metal edge. The opening of the Grunau Baby begins 14 cm further forward than on its drawing, or the pilot could not see the board |
| Who sits in it | Whoever fits. The hull is given, and a short nose has no room for long legs, so the builder tries the three people and takes the first who can stretch theirs under the board. Behind sits somebody else |
| Light inside | How much sky each point sees, and what the other surfaces send back, is worked out by the simulation library when the glider is built (`daylight.rs`), no longer in Blender. People get theirs from a coarse field in space, since they move |
| How long that takes | 0.6 s for a single-seater and 1.1 s for a two-seater, when a flight begins; 0.25 to 0.4 s on the page of a glider; 0.15 to 0.2 s for a small picture in the list, which has no levers |
| Does it make the game slower? | A little. Measured on 2026-12-30 at 1920×1080 on a laptop, in turns with the state before this work: from the seat of the LS4 each picture takes 0.5 ms more on the graphics card and 0.1 ms more on the processor, in the Twin III 0.4 and 0.15 ms, of the 16.7 ms that 60 pictures a second allow |
| Is it proven for all types? | `tests/cockpits.gd` builds each one: no part goes through the hull, hands and feet are where they should be, and every dial has its hole. It found hands that did not reach the stick in about half of the types |

**Decided, 2026-12-30:** gliders are the most important part of the game, and must be as good as the real ones, for look and for physics. Reason: project owner's request. The way there is better data for each type and one better builder, not a model made by hand for each. Reason: what the Twin III has more than the others comes from a script, which the game can follow for all, and 107 more models of 1.4 MB would add 150 MB to the download. What was found and the order of work are in the [roadmap](roadmap.md#gliders-and-cockpits).

**Decided, 2026-12-31:** fairings and a smooth hull are made by the game, from the data of each type, for all 108. Reason: this is what the Twin III had more than the others, and one builder for all was already decided.

| Question | Answer |
| --- | --- |
| Why hulls looked uneven | Their points were joined by a curve that passed exactly through each. Points read from a drawing are a few millimetres off, so the curve waved, and paint that mirrors the sky shows every wave. Now the hull is the smoothest curve that stays within 5 mm of each point, or 10 mm where the points are estimated. It is worked out in `looks.rs`, so what flies has the same one (F11) |
| How a smooth hull is recognised | Stripes instead of paint, as car makers do it: they must run on without a corner. They now do so over the canopy and on hulls with flat sides |
| Wing roots | A hollow corner runs around the root of each wing and ends behind it in a thin edge on the hull. It is large on glass fibre and about half as large on wood and metal, which is **estimated**. Where a wing lies on top of the hull, as on the Grunau Baby or the SGS 2-33, a saddle fills the gap that was open before |
| Fairings of wheels | The ASK 21, ASK 23, Twin II, Twin III, Marianne and Fox have one around the main wheel, the Twin II, Twin III and DG-500 one around the nose wheel. Which types have one, how deep it is and how far a fixed wheel stands out is in the `gear` lines of `shapes.csv`. Only that of the ASK 21 was measured on a drawing. The others are **estimated** by eye, from photographs on Wikimedia Commons |
| Tail wheels | They sit in a small fairing. On about 25 types they were below the rudder, and are now ahead of it, where the hull carries them |
| The model of the Twin III | Follows the same curve, and leaves its fairings to the game. So it is a little smaller, and `tests/cockpits.gd` still compares it with what flies |
| What changes in flight | Next to nothing: hulls are up to 1 cm thicker or thinner in places, so the drag was fitted again. The same 43 of 48 polars are within the limits |

**Six types finished one by one, 2027-01-01:** ASK 21, Ka 6 CR, LS4, Discus, ASW 27 and Duo Discus. The project owner compares them with photographs before the others follow. The builder stays the same for all. These six only give it more data, so what was added works for any type.

| Question | Answer |
| --- | --- |
| How a glider is compared with a photograph | Camera for camera. Points that can be told apart on both, such as nose, wheels and wing tips, show from where the photograph was taken. The game then takes its picture from there. In this way, sizes can also be read from photographs, to one or two centimetres |
| What shape they have now | Hulls are cut across as on the drawings: widest above the middle, with fuller sides than an ellipse. The canopy of the Ka 6 stands on its hull and is narrower. Wings are as thick as measured, and have the section of laminar ones. Each wing sits at its own angle on the hull, 5 degrees on the Ka 6. The Duo Discus bends upwards in three steps. Tips, winglets and the corners of the tails have their own form |
| The LS4 | No drawing of it was found, so its hull and tail were measured on four photographs |
| What they stand on | Wheels have the size and the place of the real ones, and the Ka 6 has its skid at the tail. It is the same in flight |
| Paint and names | After photographs: the stripe of the ASK 21 with its gaps and white letters, those of the LS4 and the ASW 27, and the written names of the Discus and the Duo Discus. The letters come from fonts that are in the game already, so they are close, not the same |
| Where the pilots sit | Eyes were measured through the canopy, on photographs from the side. Heads are 5 to 10 cm from where they were estimated |
| Their boards | The LS4, the ASW 27 and both seats of the Duo Discus now have their own, each measured on a photograph of that board instead of shared with relatives. Those of the ASK 21 and the Discus were moved to their real place. Boards in narrow noses have instruments of 57 mm, so the altimeter, the electric variometer and the averager now exist in that size too |
| Which photographs | On Wikimedia Commons: of the ASK 21 by Alan Wilson (CC BY-SA 2.0), Alf van Beem (CC0), Michael Henke (CC BY 3.0) and FotofliegerHE (CC BY-SA 3.0); of the Ka 6 by Alf van Beem (CC0); of the LS4 by Ad Meskens (CC BY-SA 3.0), Stahlkocher (CC BY-SA 3.0), J. Reen (public domain), Aleksandr Markin (CC BY-SA 2.0) and LukiASK23 (CC BY-SA 4.0); of the Discus by Stahlkocher (CC BY-SA 3.0), Junkyard kahrs (CC BY 3.0), John Kahrs (public domain), Moussa157 (CC0) and Frank Friedrich Schneider (CC BY-SA 3.0); of the ASW 27 by Jmcc150 (CC BY-SA 3.0) and Eber 8255 (CC BY 3.0); of the Duo Discus by Merom (CC BY-SA 3.0 de) and Juergen Lehle (CC BY-SA 3.0). Only sizes and colours were taken from them. None is in the game |

**The first family, 2027-01-01:** ten by Schleicher were finished in the same way: ASK 13, Ka 7, Ka 8, ASK 23, ASW 15, ASW 19, ASW 20, ASW 24, ASW 28 and ASG 29. The ASK 18, ASW 17, ASW 22, ASW 28-18 and the Pégase, which is a sister of the ASW 19, got their measured hull on the way. Reason: the project owner asked for the others by family, and these are in many clubs.

| Question | Answer |
| --- | --- |
| Hulls of steel tubes | Those of the ASK 13, Ka 7, Ka 8 and ASK 18 were drawn as smooth as glass fibre. In truth, fabric is stretched over long battens, flat in between, with an edge along each. The drawings of the maker show where they run, and the game now makes hulls that way: `fabric.rs` cuts them across, and a test checks that they are flat and never fold |
| Skids | The runner of ash below the nose has the curve of its drawing, on a cushion covered with dark cloth, and a sole of steel. The glider rests on it in the same place |
| Tails | The foot of a rudder rises to the rear, so that it stays clear of the ground. All gliders of glass fibre have that now |
| Paint | After photographs: the blue rear edge on the rudder of the Ka 8, the stripes of the ASK 23, ASW 19 and ASW 20, the red nose and rudder of the ASW 15 |
| Boards | Ka 7, ASK 23 and ASW 19 follow photographs. The ASW 20 has that of the ASW 19, and the ASW 24, ASW 28 and ASG 29 that of the ASW 27, as each pair has nearly the same hull: **estimated**. No photograph was found for the Ka 8 and the ASW 15 |
| Which photographs | On Wikimedia Commons: of the ASK 13 by Sandy Hawkyard (GFDL) and, of its board, Olga Ernst (CC BY-SA 4.0); of the Ka 7, whose page names no author (CC BY-SA 3.0 de); of the Ka 8 by Ad Meskens (CC BY-SA 4.0); of the ASK 23 by Merlijn Blok (CC BY-SA 3.0) and LukiASK23 (CC BY-SA 4.0); of the ASW 15 by Joerg.Bachmann and ErezS (CC BY-SA 4.0); of the ASW 19 by Stahlkocher (CC BY-SA 3.0) and, of its board, M. Zwilling (public domain); of the ASW 20 by Peter Bakema (GFDL 1.2) and André Gerwing (CC BY-SA 4.0); of the ASW 24 by S.curio (CC BY-SA 4.0); of the ASW 28 by Mike Burdett (CC BY-SA 2.0); of the ASG 29 by Dieter F. Heinlin (CC BY-SA 2.0 de). Only sizes and colours were taken from them, no picture is in the repository |

**Hulls and wings of 58 more types, 2027-01-01:** until then, most shared a body drawn by eye. Each now has its own.

| Question | Answer |
| --- | --- |
| Where they come from | Three-view drawings, as in `drawings.csv`: the outline of the hull from the side and from above, the glass of the canopy with its frames, wheels and skids, and the edges of the wing were read from them by a program, and laid over the drawing to check. They agree within 2 to 3 cm |
| Thickness of the wings | That of the sections named in the articles of English and German Wikipedia about 37 of the types, at each place where they are named |
| Which ones are not drawn yet | No free drawing was found of the SHK and Mini-Nimbus, whose hulls were then traced from photographs (see below), nor of the Nimbus-3, Ventus, LS6, LS7, LS10, DG-400, DG-600, DG-800, Pégase, Marianne, SZD-55, Jantar 2B, L-33, Rhönbussard, T.21, Edelweiss, M 200, LAK-12, LAK-17, SGS 1-34, Eta, EB 28, JS1 and Fox. The others have the hull of a close relative, until photographs say more |
| Where the pilots sit | It follows from the hull. In the Bocian, the Nymphale, the Bergfalke and the Calif it put them too far forward, so their places were **estimated** by the canopy on the drawing |

**The second family, 2027-01-01:** by Grob, the Astir, Twin Astir and Twin II; by Schempp-Hirth, the SHK, Cirrus, Standard Cirrus, Mini-Nimbus, Nimbus-2, Nimbus-3, Janus, Ventus, Ventus-2, Discus-2 and Arcus.

| Question | Answer |
| --- | --- |
| Compared from the same place | Twelve photographs were laid beside pictures of the game, taken from where the photographer stood. That place follows from points that both show, such as the nose, the canopy and the tail: on the average they fall within 2 to 6 pixels of 960, and within 9 on the SHK, whose tail can hardly be marked |
| Hulls from photographs | Those of the Mini-Nimbus and the SHK were traced from the side, and the width is that of the Standard Cirrus and **estimated**. The Mini-Nimbus turned out to have the fuselage of the Standard Cirrus to within 2 cm, and not that of the Mosquito, as the game had it. The Nimbus-3, Ventus and Arcus still have the hull of a close relative |
| Paint | Grob: a red nose with a blue line below it, bars or chequers on the rudder, and red airbrakes. Schempp-Hirth: the name in the joined letters of the maker, as high as on the photographs |
| Glass | The dust on the canopies was three times too bright, in all gliders: cockpits looked milky from outside. On photographs of clean gliders they are dark |
| Boards | The Janus follows a photograph of its board. Colours of the Mini-Nimbus and the shape of the Astir's board too, but their instruments stand as in their family: **estimated**, as are the boards of the others |
| Which photographs | On Wikimedia Commons: of the Astir by Florian Danker (CC BY-SA 3.0 de) and, of its board, Stichweh883 (CC BY-SA 4.0); of the Twin Astir by Jelle Vandebeeck (CC BY 2.0); of the Twin II by RubenImhoff (CC BY-SA 4.0); of the SHK by TSRL (CC BY-SA 3.0); of the Cirrus by Alan Lebeda (GFDL 1.2); of the Standard Cirrus by Aleksandr Markin (CC BY-SA 2.0); of the Mini-Nimbus by Nimbus227 and J. Reen (CC BY-SA 3.0) and, of its board, Byby (public domain); of the Nimbus-2 by Eric Friedebach (CC BY 4.0); of the Janus by Jelle Vandebeeck (CC BY 2.0) and, of its board, VegaAtoo (attribution); of the Ventus-2 by Olfertc (CC BY-SA 4.0); of the Discus-2 by FotofliegerHE (CC BY-SA 4.0); of the name on an Arcus by Grzegorz Nadolny (CC BY-SA 3.0). Only sizes and colours were taken from them, no picture is in the repository |

**The third family, 2027-01-01:** the LS1, LS3, LS6, LS7, LS8, LS8-18 and LS10 by Rolladen-Schneider; the DG-100, DG-200, DG-300, DG-400, DG-500, DG-600, DG-800 and DG-1000; by Glasflügel, the Libelle 301, Club Libelle, Hornet, Mosquito, 304 and 604.

| Question | Answer |
| --- | --- |
| Compared from the same place | As the second family. Places on the real hull can now be read from a photograph, too: on the LS8, they agree with the drawing to about 1 cm |
| Canopies | On the DG-100, DG-200, DG-400, DG-500 and DG-1000, the lower edge had been read 3 to 11 cm too low from the drawings. It follows photographs now, as do the wide white frames between the panes of two-seaters. The DG-400 has a canopy in one piece |
| The DG-600 | Its hull was estimated. Now it has the outline of a photograph in flight, with the width of the DG-300. The DG-800, which has no side view, has that of the DG-600: **estimated** |
| Paint and names | Stripes with a thin line below them, the slanted letters of DG and LS, a nose whose paint ends in a point on each side, and red ailerons on the Club Libelle. Colours of the LS7, LS10 and Hornet are **estimated** |
| Airbrakes at the trailing edge | On the Club Libelle and Hornet, a part of the trailing edge turns until it stands across the wing. It leaves an open slot, with bare resin and its arms inside, as on a photograph. On the Mosquito, 304, Mini-Nimbus and Calif, a plate in front of the flap stands up around its rear edge, while the flap goes down. That is how a photograph of the Calif shows it. For the others it follows a description of the Mosquito on all-aero.com; angles are **estimated** |
| Boards | The DG-100, DG-400 and DG-500 follow photographs of their cockpits. The others are **estimated**, after those and the LS4 |
| Which photographs | On Wikimedia Commons: of the LS1 by Uli Elch (CC BY-SA 4.0) and Stahlkocher (CC BY-SA 3.0); of the LS3 by Uwe Wahlig and Malosse (CC BY-SA 3.0); of the LS6 by Andreibarbos (CC BY-SA 4.0); of the LS7 by Ras (CC BY-SA 4.0); of the LS8 by Jelle Vandebeeck (CC BY 2.0) and one whose page names no author (CC BY-SA 3.0 de); of the DG-100 by Tobi217 (CC BY 2.5) and, of its cockpit, Jmcc150 (CC BY-SA 3.0) and Cemx86 (CC0); of the DG-200 by Alain Bourque (CC BY 2.0); of the DG-300 by Carsten Karge (CC BY 4.0) and Alan Wilson (CC BY-SA 2.0); of the DG-400 by Alan Lebeda (GFDL 1.2), Frawer (CC BY-SA 4.0) and, of its cockpit, ThomasStolze (CC BY-SA 4.0); of the DG-500 by Christian Guthier (CC BY 2.0), FotofliegerHE (CC BY-SA 4.0) and, of its board, StromBer (CC BY-SA 3.0); of the DG-600 by Alf van Beem (CC0); of the DG-800 by Richard Mayer (CC BY 3.0); of the DG-1000 by New York-air (CC BY-SA 4.0) and Carsten Karge (CC BY 4.0); of the Club Libelle by RocketDog (CC BY-SA 3.0 and public domain); of the Libelle 301 by L293D (CC0) and Pterozaurus (CC BY-SA 3.0); of the Hornet by Olfertc (CC BY-SA 3.0); of the Mosquito by Stahlkocher (CC BY-SA 3.0); of the 304, by an unknown author (public domain); of the 604 by Jjolly (CC0); of the Calif's airbrakes by Moritz Driver (CC BY-SA 4.0) |

**The fourth family, 2027-01-01:** the other types by Schleicher: ASG 32, ASH 25, ASH 26, ASH 30, ASH 31, ASW 22 and ASK 18; the Centrair 101 Pégase, built under their licence; and the eta. The ASW 17 and the EB 28 wait: no free photograph of them was found, so their paint is still **estimated**.

| Question | Answer |
| --- | --- |
| Compared from the same place | As the families before. The hulls of the ASH 26 and ASH 31 lie within about 2 cm of the photographs |
| The eta | It had a hull by eye. Now two photographs, solved together and scaled with its length of 9.75 m, give its hull, canopy, tail and wheel, to some 5 cm. Traced on its own, the front of its hull came out within 3 cm of those of the ASH 25 and ASH 30. The EB 28 has the same hull: **estimated** |
| Doors of the main wheel | They had one size for all. They were measured beside the wheel on photographs: from 30 cm long on the Standard Cirrus to 75 cm on the eta. 29 types have such a measure, some of them one for a whole group with the same hull. Close relatives have that of their sister; all others have the mean. Where doors begin behind the front of the opening, a plate on the leg closes the rest, as on the ASH 26 |
| Doors over an engine | The ASH 26 E, ASH 30 Mi, ASH 31 Mi, eta and DG-400 show them on the back of the hull, the first four with black slots along their edges. The EB 28 and DG-800 have those of a relative; those of the Antares are **estimated**. The engine itself is not simulated |
| Seats | The front seat of the ASH 25 was 13 cm too far forward, and the knees hid the board. Its place is **estimated**, from that in the ASH 30 and ASG 32 |
| Boards | The Pégase follows a photograph of its cockpit. The others are **estimated**; the seats of the ASW 22, ASH 26 and ASH 30 have the colours of photographs |
| Which photographs | On Wikimedia Commons: of the ASG 32, by an author who wants no name (CC BY-SA 3.0 de); of the ASH 25 by Carstenrun (CC BY-SA 3.0); of the ASH 26 by Balcer (CC BY 2.5); of the ASH 30 by Manfred Münch and Bergfalke2 (CC BY-SA 3.0); of the ASH 31 by Joschi71 (CC BY-SA 4.0) and Bergfalke2 (CC BY-SA 3.0); of the ASW 22 by Uli Elch (CC BY-SA 4.0); of the ASK 18 by TSRL (CC BY-SA 3.0); of the Pégase by dhalsim44 and happy days photos and art (CC BY 2.0) and, of its cockpit, Luna04 (CC BY-SA 3.0); of the eta by Eta-fliegen (CC BY-SA 3.0) and Britta Pulz (CC BY 3.0). Doors also on those of the families before |

**The fifth family, 2027-01-01:** those from Poland: Puchacz, Junior, Perkoz, SZD-55, Pirat, Foka, Jantar Standard 2, Jantar 2B, Bocian 1E, Diana 2 and the Fox.

| Question | Answer |
| --- | --- |
| Compared from the same place | As the families before: within 1 to 4 pixels of 960 on eight of them, 5 on the Foka, 5 to 8 on the Pirat and 10 on the Diana, whose smooth nose has few marks |
| Hulls from photographs | Those of the Fox and the SZD-55. Both had hulls by eye |
| Manuals with drawings | A Polish flying club has the flight manuals of the Jantar 2B, Bocian 1E and Pirat on its site. The Jantar 2B has its own hull, wing, tail and airbrakes from there, instead of those of a relative. The drawing of the Bocian in the OSTIV papers, which the game followed, shows its wing tips half a metre too far forward. That of its manual agrees with the balance and the mean chord that the manual gives, to 1 cm |
| The wing of the SZD-55 | Its type certificate gives the chord at the hull, the mean chord, where that begins, and the area. They only fit together if the trailing edge is straight and the leading edge curves back over the outer half. So it looks on photographs, too. Its tailplane was a fifth too small |
| Balance, speeds and polar | From the same papers. The Jantar 2B now follows the polar in its manual, which calls it measured, to 1%. The Bocian may fly 185 km/h, not 200 |
| Airbrakes | The manuals of the Bocian and Pirat have a curve for flight with open airbrakes, and that of the Jantar 2B a figure. Ours sink as fast to within 15%, and the Pirat to within 3% up to 90 km/h: a test compares them. The Bocian is older than the rule that open airbrakes must hold the greatest speed in a dive of 30 degrees. By the drag that Zacher measured, the real one doesn't, so that test leaves it out |
| Paint and names | Two stripes on the Perkoz and SZD-55, names in handwriting on the Pirat, Junior, Diana and Jantar 2, and red ends of wings, tailplane and fin on the Puchacz. The small windows behind the canopy of the Puchacz, Perkoz and Fox are there. Only photographs in black and white were found of the Foka: its red and black are those of the later Foka 5, **estimated** |
| Seats | In the Puchacz, Perkoz, Bocian and Fox, the front seat was 11 to 27 cm too far forward, and the knees hid the board. On photographs, the board ends where it is now |
| Boards | The Pirat and the Diana follow photographs of their cockpits now, as the Jantar Standard, SZD-55 and Bocian did before. The Diana has a flight recorder where the real one has the screen of its computer. The others are **estimated** |
| Which photographs | On Wikimedia Commons: of the Puchacz by Alec Wilson (CC BY-SA 2.0), Rafael Kage (CC BY 2.0) and TSRL (CC BY-SA 3.0); of the Junior by Kawior (CC BY-SA 3.0) and Zorro2212 (CC BY-SA 4.0); of the Perkoz by Kamil Czaiński (CC BY-SA 4.0); of the SZD-55 by Kawior (CC BY-SA 3.0); of the Pirat by Przemysław "Blueshade" Idzkiewicz and Fortepan/MHSZ (CC BY-SA 3.0) and, of its board, Zalasem1 (CC BY 4.0); of the Foka by K. Kobrzyński and others (public domain) and Fortepan/MHSZ (CC BY-SA 3.0); of the Jantar Standard by Alan Lebeda (GFDL 1.2) and Aleksandr Markin (CC BY-SA 2.0); of the Jantar 2 by Macdriver (Bartek Wawraszko) (CC BY-SA 3.0); of the Bocian by Reloc85 and Matti Blume (CC BY-SA 4.0) and astro_matt (CC BY-SA 2.0); of the Diana by Dianasailplane (CC BY-SA 4.0) and, of its board, Kawior (CC BY-SA 3.0); of the Fox by ZL Marganski and Marek Studnicki (CC BY-SA 4.0) and Aleksandr Markin (CC BY-SA 2.0) |

**The sixth family, 2027-01-01:** the metal ones from Kunovice, L-13 Blaník, L 23 Super Blaník and L 33 Solo, and nine of wood or of steel tubes and fabric: Bergfalke II/55, L-Spatz 55, SF 27, Olympia Meise, Weihe, Grunau Baby, T.21, Rhönbussard and Dart 17R.

| Question | Answer |
| --- | --- |
| Compared from the same place | As the families before: within 1 to 8 pixels of 960 on most photographs, 10 on the Weihe and 13 on one of the SF 27. One photograph of the Dart and one of the Bergfalke gave no certain place |
| Hulls from photographs | Those of the L 33, T.21 and Bergfalke, and the nose and canopy of the Meise. The Bergfalke was a mix of two versions. It is the II/55 now, in shape, masses, speeds and balance. Its wing is swept forward by 4 degrees |
| Wings | The L-13 and the L 23 have the same wing. Its root chord, mean chord and area are in their certificates, which fixes its taper and its sweep. The T.21 has the round tips of its photographs. The Dart's tips were drawn too narrow |
| A wing on a neck, and seats side by side | The wing of the T.21 stands on a narrow neck of the hull. Its two people sit side by side, each behind a windshield of their own |
| Paint and names | The stripe of the L 23 turns up the fin along the hinge of the rudder, and its letters stand behind it. "Blanik" and "Solo" are in their handwriting. The fin of the SF 27 is red on top. The colours of the Bergfalke, Weihe and Dart are **estimated**: their photographs are black and white, or show hardly any trim. Military roundels and the paint of the Rhönbussard's rudder are left out |
| The seat behind | It was as high as the one in front, in all gliders. Now it follows the canopy, up to 12 cm higher, as in the Blaník |
| Seats | In the Blaníks and the Bergfalke, they were measured on photographs or follow the flight manual. It lists equipment with its distance from the wing: the boards of the L 23 are 0.55 m and 1.81 m behind the tip of the nose |
| Boards | The L-13 follows photographs of two boards, the L 23 the drawings in its flight manual, and the Bergfalke a photograph of both of its boards. The instruments behind the front seat of the L-13 are **estimated**, as are the boards of the others, after their relatives |
| Balance and speeds | From type certificates, the flight manual of the L 23 and the tables of "The World's Sailplanes", which makers filled in. For the Grunau Baby, Rhönbussard and T.21, none gives a balance: it is still **estimated** |
| The airbrakes of the L 33 | Its certificate says that they come up by 70 mm. In this model, that is too little: the glider would reach 1.11 times its greatest speed in a dive of 30 degrees, which the rule that it was certified to forbids, and could not approach more steeply than 1:15. They rise by 14 cm instead: **estimated** |
| Which photographs | On Wikimedia Commons: of the L-13 by Aeroprints.com (CC BY-SA 3.0), Leksey (CC0), Aleksandr Markin (CC BY-SA 2.0) and, of its board, Rudolf H. Boettcher (CC BY-SA 4.0); of the L 23 by TravelingOtter (CC BY-SA 2.0), Arjun Sarup (CC BY-SA 4.0) and Aeroprints.com (CC BY-SA 3.0); of the L 33 by Kunszabo (CC BY-SA 4.0); of the Bergfalke by Livno1950 (CC BY-SA 4.0), unknown authors (public domain) and, of its boards, Bjørn Fjørtoft (CC BY 4.0); of the Spatz by Bertrand Labévue (CC BY-SA 4.0), Alf van Beem (CC0), Valder137 (CC BY 2.0) and Alan Wilson (CC BY-SA 2.0); of the SF 27 by D-3222 (CC BY-SA 3.0), Borderglider (CC BY 3.0) and Zala (CC BY-SA 4.0); of the Meise by Alec Wilson and Alan Wilson (CC BY-SA 2.0); of the Weihe by Mike Burdett (CC BY-SA 2.0) and Zala (CC BY-SA 4.0); of the Grunau Baby by Mike Burdett (CC BY-SA 2.0) and an unknown author (public domain); of the T.21 by Alan Wilson (CC BY-SA 2.0), Jelle Vandebeeck (CC BY 2.0) and Nimbus227 (public domain); of the Rhönbussard by Dwilkens (CC0 and CC BY-SA 4.0) and Aleksandr Markin (CC BY-SA 2.0); of the Dart by TSRL (CC BY-SA 3.0) and Ahunt (public domain) |

**The seventh family, 2027-01-01:** the French ones, and one from Italy that was built in France too: Bijave, Squale, Edelweiss, Marianne, Nymphale, Fauvette and M-200 Foehn.

| Question | Answer |
| --- | --- |
| Compared from the same place | As the families before: within 2 to 9 pixels of 1280 on most photographs, and 15 on the only one of the M-200. Of the Marianne, only a dark picture against the sky was found, of the Fauvette one in black and white |
| Hulls and wings | The Bijave was drawn as its prototype. Now it follows the drawing of its maker, with the swept fin and 9.50 m of length. Marianne, M-200 and Edelweiss have a hull, wing and tail of their own, from drawings. The drawing of the Edelweiss shows the prototype, so four photographs solved together gave its shorter nose, its canopy and its larger tail |
| Wheels and flaps | The data said that the wheels of Squale and Nymphale don't fold, and that the Nymphale has no flaps. They do, and it has: from -6 to 25 degrees. The steps in between are **estimated** |
| Airbrakes of the M-200 | They are a row of eight pointed plates above and below each wing. They are drawn that way, half as large as one plate of the same height. How the real ones move is not known: ours come straight out |
| Rudders | The top of some reaches ahead of the hinge, to make the pedals lighter: on the M-200, it is the whole top of the fin. The Squale has a weight on an arm there, and the Edelweiss one at each end of its tail |
| Paint and names | After photographs: the red nose and airbrakes of the Bijave, the lightning of the Squale, the red ends of Nymphale and Edelweiss, and the black and yellow of the M-200. The Marianne follows a drawing. The blue of the Fauvette is **estimated**. The bird on its nose and the flames on the rudder of the M-200 are left out |
| Spins | The maker of the Fauvette forbids them. Ours comes out of a short one, but not of one held for 20 seconds, so that test leaves it out |
| Balance | Bijave and Fauvette from "The World's Sailplanes". That of the others was not found: **estimated** |
| Boards | All **estimated**, after relatives |
| Which photographs | On Wikimedia Commons: of the Bijave by KRILLOE and Bertrand Labévue (CC BY-SA 4.0) and Romainbehar (CC0); of the Squale and its sister Espadon by Richard Ferriere (CC BY-SA 4.0) and "happy days photos and art" (CC BY 2.0); of the Edelweiss by Alf van Beem (CC0) and Duch.seb (CC BY-SA 3.0); of the Nymphale and the M-200 by Bertrand Labévue (CC BY-SA 4.0); of the Fauvette by Bohdan Ułanowski and Irena Ułanowska (CC BY-SA 3.0); of the Marianne by an unknown author (public domain) |

**The eighth family, 2027-01-02:** those by Schweizer, of the United States: SGS 1-26, 1-34, 2-32 and 2-33.

| Question | Answer |
| --- | --- |
| Compared from the same place | As the families before: within 2 to 8 pixels of 1280 |
| Which 1-26 | The B, the one of 1956 with a wing of metal, because a polar was measured in flight on one. It weighs 272 kg, not 318, which is the E |
| Hulls and wings | The 2-33 follows the drawing for weight and balance in the manual of its maker: its wing was 16 cm too far aft. It is set at 6 degrees on the hull, so the nose hangs in fast flight, as that of the real one does. The 1-34 and the hull of the 1-26 follow small drawings on all-aero.com. Of the 1-34, drawing and photographs put the wing 15 cm apart: ours is set between them |
| Airbrakes | Doors that turn on their front edge, with slots at the foot. Photographs of a 1-34 and a 2-32 show them. Those of the 1-26 have no slots, and stand on the upper side only |
| The dive of the 1-34 | Its manual says that open airbrakes hold it at 228 km/h in a vertical dive. Ours reaches 227 |
| The approach of the 2-33 | It reaches 1.08 times its greatest speed in a dive of 30 degrees with open airbrakes, more than today's rules allow. It was certified to American rules of 1962, which are not in the test. Its manual gives the same limit with and without airbrakes |
| Tail wheel | That of the 2-33 stands on a leaf spring behind the rudder |
| NASA's stalled 1-36 | The test that compares with it starts from our 1-34. It asked for 15 degrees of elevator, but the old 1-34 gave only 12, so the elevator seemed weaker than it was. With the real travel, it works 0.8 to 1.4 times as strongly as measured, instead of 0.6 to 1.0. In a slip at 40 degrees of attack, the glider now turns 2.0 times as strongly, instead of 1.8: the limits of the test follow. Measurements of the same flights differ by up to a third |
| Paint and names | After photographs: the red front edges of a 1-26, the red and black of a 2-32, and the yellow with a dark flash of the gliders of the Canadian cadets. The names of schools and the numbers are left out. The fin of the 2-32 is white here: the maker's has brown and gold lines |
| Boards | The 1-26 follows a photograph. Its airspeed indicator shows knots here, and miles per hour on the real one. The others are **estimated** |
| Balance and speeds | 1-26 and 2-33 from the American type certificate and the manual, the limits of the 1-34 from its manual. The balance of 1-34 and 2-32 was not found: **estimated** |
| Which photographs | On Wikimedia Commons: of the 1-26 by The Aeronaut (CC0), Richard Weil (CC BY-SA 4.0), Ahunt and the United States Air Force (public domain); of the 1-34 by Ahunt (public domain) and Mbghy8 (CC BY-SA 4.0); of the 2-32 by Lisa Goetze (CC BY-SA 4.0) and Ahunt (public domain); of the 2-33 by D. Miller (CC BY 2.0), Alistair Cunningham (CC BY 3.0), Abolishedtemple (CC BY-SA 4.0), Giancarlo Casem and Ahunt (public domain) and Michael Pereckas (CC BY-SA 2.0). The colours of the 2-32 follow a picture of its maker on all-aero.com |

**Judged, 2027-01-01:** the project owner finds the six and the ten good enough to go on with the other families. Two things had to be better, in all gliders:

| Question | Answer |
| --- | --- |
| The left hand was inside the leg | It lay on a line that was guessed, and real thighs are 2 to 3 cm thicker. They were measured on the three people, and each finger now settles on the cloth. `tests/cockpits.gd` checks it in every seat |
| The rod of the airbrakes ended in the air | It was shorter than the way of the lever. Now it slides out of a tube on the wall and never leaves it |
| How the hand gets there | It lifts, comes from behind with open fingers, closes them around the grip, and only then does the lever move, in half a second altogether. It turns around the grip as the lever comes nearer. In flight, the airbrakes themselves don't wait for the hand |
| The airbrakes on the wing | They were bare plates. Now their blades stand on two arms that swing up, so that they move along the wing while they rise, as those of Schempp-Hirth and of the DFS do. They leave a real opening, and closed ones show only as a fine seam. On old types there is one blade with a gap below it, as on photographs of the K 8 by Stahlkocher and RubenImhoff, the Capstan by TSRL and the R-26 by VargaA on Wikimedia Commons. Those of the Pirat are red with holes, as on a photograph by Przemysław Idzkiewicz. Which way modern ones move along the wing is **estimated** |

**Still open:** whether a pilot of the type recognises it, and how it looks in a real headset. Boards of the 81 estimated types need a manual or photographs. Many old gliders had a skid of metal or rubber at the tail, where ours have a small wheel.

## 50. How do players choose their instruments, and which flight computer is there?

**Decided, 2026-12-29:** players put together their own panel on a page of its own, and the real [XCSoar](https://github.com/XCSoar/XCSoar) runs in the cockpit as the flight computer. Reason: the project owner asked for it, ideally with XCSoar running as if it belonged to the game, and approved a design with drawings after a trial had shown that it works.

| Question | Decision |
| --- | --- |
| Which flight computer | XCSoar itself, shipped with the game. Its licence, GPL 2 or later, allows that, as long as we offer its source with our changes. A simple computer of our own would do far less |
| How it runs | As a program of its own, without a window. The game sends it flight data over the network of the same computer, shows its picture on a device in the cockpit, and passes on touches. If it stops, the flight goes on |
| What it knows | Only what instruments measure, with their delays and errors, and the polar and weight of the glider. Never the exact wind: it works that out itself, as in real life |
| Where it sits | On an arm beside the board, in all 108 gliders. The Twin III has a second board, with the computer upright in its middle: see below. Since the evening of 2026-12-29, the arm looks for the place where it hides no dial, for each type |
| Is it there from the start? | Only in the panel for cross-country flights. "As delivered" stays like the real glider |
| Its map | Made from the terrain of the game, so that both show the same hills. Airspace files are not ours to pass on: XCSoar downloads them when the player asks, or the player adds a file |
| How a panel is kept | As one small text file, for each glider, which players can send to each other. An instrument that the game does not know becomes a blank plate |
| Which instrument fits where | Holes have the sizes of real ones. A smaller instrument goes into a wider hole with a ring around it |
| Sound | The beeping belongs to the electric variometers. A panel without one is silent, as in real life |
| Our changes to XCSoar | Offered to that project once they have proven themselves, after asking the project owner again |

**Order of work:** panels as files, XCSoar on the arm, the page to choose instruments, new instruments and units, real cockpits, the second board of the Twin III.

**What the trial of 2026-12-29 showed**, with a development version of XCSoar:

| Question | Answer |
| --- | --- |
| Does it start fast? | First picture after 0.1 s, the flight on its map after 2 s |
| What does it cost? | 0.5% of one core and 67 MB of memory; with a picture twice as sharp, 4% and 120 MB |
| Does the game get slower? | Usual pictures took as long as before, at 60 a second, the limit of that test |
| Does it work on Windows? | The program was built and ran through Wine. A real Windows computer is still to be tried |
| What needs care? | It does not accept that time goes back, so the same flight again needs a fresh start of it. On Linux, its closing question offers to switch off the computer, which must never happen. It expects letters that not every system has |

**How XCSoar came into the game, 2026-12-29:**

| Question | Decision |
| --- | --- |
| Which version | 7.47.1, always the same one, so that every player has what was tried. `tools/xcsoar/build.py` builds it for both systems with our changes, which are in one file beside it |
| What does it ask for on the internet? | Nothing by itself: during a flight, it only spoke to the game on the same computer. Its page for the Wi-Fi finds no way to that of the real computer, because a game must not change it |
| Which units | Those of the dials, metres and km/h, until the player changes them there. By itself, it would take those of the country |
| What the altimeter says before the weather is ready | The still air at the start now has the pressure and the warmth of the day. It had those of the standard atmosphere before, and XCSoar was 40 m too high |
| Its map | 5 MB around LFNL. Its hills, lakes, rivers, roads and towns come from the terrain of the game and from the same sources. The airfields are in a file apart, because of their licence |

**How the page to choose instruments came out, 2026-12-29:**

| Question | Decision |
| --- | --- |
| How the board is shown | From the eyes of the pilot, with the picture moved aside instead of the head turned. Nothing hides the board, and dials stay round |
| Where the computer is at the ordinary board | Under the last of the upper dials. Beside them, as in the Twin III, it covered the altimeter in all of the other 107 gliders, whose cockpits are too narrow for it |
| When a change counts | Once the player says that they are done. Leaving earlier asks first, because changes may have taken a while |
| What a change to a ready-made panel does | It starts the player's own, one for each glider. If there is one already, the game asks before replacing it |
| A panel without airspeed indicator or altimeter in front | A note says that a real glider must carry both. It still flies |
| Setting up XCSoar without a flight | It opens over the menu, with the same menus as in flight, and keeps what the player changes |
| Units | Each instrument has its own, as real ones do: km/h or knots, metres or feet, m/s or knots. The plate with the speeds and the usual units of XCSoar follow those in front |
| The turn indicator | A gyro that rolls over against a spring, with the scale of an [ordinary one](https://www.faa.gov/regulations_policies/handbooks_manuals/aviation/instrument_flying_handbook): one width of the needle is 3° per second. In a tight thermal it is at its end, as in life. How fast its spring and its dashpot answer is estimated |
| Where the button to this page is | At the bottom of the page of the glider, beside "Compare with another". Among the figures, both were out of sight on usual screens |

**How it helps real cockpits, 2026-12-29:**

| Question | Decision |
| --- | --- |
| Which large dials are shown | The round ones of the panel in front, from left to right as on the board, as many as have room. Compass and slip ball are always in the middle |
| The flight computer on another screen | In a window of its own, which stays open between flights, so that it stays where it was put. It costs no time: 60.1 pictures a second with and without it, at the limit of that test |
| How a real device hears the flight | It connects to the game with TCP on port 4353, where XCSoar looks for a simulator by itself. It hears the same sentences as the computer in the cockpit, those of Condor 3, which XCSoar never sends on to live tracking |
| Is that safe? | It is off until the player turns it on. The game only speaks, throws away what it hears, and serves at most eight devices. One that hangs is let go and never holds up a picture |

**The second board of the Twin III, 2026-12-29:**

| Question | Decision |
| --- | --- |
| Which screen | The upright one of 5 inches: nothing wider fits between the dials. Another screen goes to the arm by itself |
| What makes room | The dial at the top and the one below the ball. The ball goes under the screen, because pilots look at it in every turn. The upper dials move up by 5 mm and the lower ones outwards by 4 mm: then no instrument covers another one, not even with a ring around it, which `tests/cockpits.gd` checks |
| What happens to those that made room | They stay in the panel, and are there again when the computer goes back to the arm |
| Is it usual? | No. "Cross-country" keeps it on the arm, as in all other gliders. The player chooses it under "Where" |
| Is there such a board? | This one is estimated, not measured on a real glider |

## 51. Which tests run where?

**Decided, 2026-12-30:** few on the computer of whoever changes something, all of them on GitHub after each push. Reason: the project owner found that far too much time went into waiting for tests. It was a quarter of the working time, and the same tests then ran again on GitHub.

| Question | Decision |
| --- | --- |
| Which are left out | Those of the simulation that take more than about 10 seconds, 29 of them. They are marked `#[ignore = "slow"]`, and `cargo test` passes over them. `-- --include-ignored` runs them all, and `-- --ignored` only those |
| When they run | On GitHub, on Linux, after each push and before a version is published. After changing the physics that one of them tries, also here |
| Two that GitHub cannot try | `the_weather_of_one_place_tells_that_of_others` and `fog_lies_where_it_lay` need the real terrain, which GitHub doesn't have. They run here after each change to the physics of the air |
| How GitHub is quicker | Its jobs run side by side, and the game that plays itself is in four parts. Windows tries only the quick ones |
| What it costs | A mistake in the air or in a whole flight may only be found after the push. No version can be published with it, because that needs every check to pass |

## 52. When is a glider as good as the real one?

**Decided, 2026-12-31:** its sink is compared with polars measured in flight, and may differ from them by 3% in slow flight, 3% in cruise and 5% in fast flight. Reason: the project owner wants it as strict as is realistic. The first proposal, of 2026-12-30, was 5%, 5% and 8%.

| Part of the polar | Speeds | Limit for the mean difference in sink |
| --- | --- | --- |
| Slow | From the lowest sink to the best glide | 3% |
| Cruise | Up to 1.45 times the speed of the best glide | 3% |
| Fast | Above that | 5% |

| Question | Decision |
| --- | --- |
| Where the limits come from | From the measurements. [Laurson and Zacher](https://ts.ostiv.org/index.php/op/article/view/1770) give 2% as the accuracy of a polar, and up to 4.8% for a single point. Where the same type was measured twice, by other people or on another glider, the two usually differ by 3%, and by less than 8% at nine speeds in ten. That is why a mean of each part is judged, and not single points |
| Which polars count | Those measured in flight. Those of the makers count only where no measured one was found, as for the LS4, the LS8, the DG-300 and the L-13: they are often a little optimistic. When both exist and disagree, the measured one is right |
| Which ones we have | 65 polars of 50 types from 19 sources, in `crates/soaring-core/data/polars.csv`, each with its source. Two types were only measured in another version, which is shown but not judged by. For the other 58 types, nothing usable was found yet |
| Aren't they in the flight manuals? | In some. On 2026-12-31, six more manuals were read. The LS8-18 gave two polars, with 15 and 18 m, and the L-13 one: its speeds are 10 km/h too low in the manual, says an [order of the Norwegian authority](https://www.luftfartstilsynet.no/globalassets/dokumenter/ldp/seilfly-og-ballong/let.pdf) from 1974, and the chart itself agrees. Those of the SZD-51 Junior and the SZD-50 Puchacz were left out: a wing with such a polar would have the least drag close to the stall. The chart of the L-23 is too coarse, and that of the DG-500 is for a version with 20 m, while ours has 18. More manuals can be public that were not found yet |
| Why not more | Only openly published ones are here. Idaflieg has measured many more types, and gives those polars to people who ask, but asked a website to remove its collection of them. **Decided by the project owner, 2026-12-31:** we don't ask for them. This project is open source, so what may not be published is of no use to it |
| Why not stricter | Below 2% it would mean nothing, as that is the accuracy of the measurements. Real gliders of one type, measured by different teams, are 4 to 5% apart in the mean of a part, and up to 11%. Ours can be closer than that to the measured one, because its drag is fitted to it |
| And types that nobody measured? | They have no limit, only the published glide and sink of their makers, which `tests/gliders.rs` checks. How far off they are can be estimated: when the measured types are fitted in the same way, without looking at their polars, they are usually 4% off in each part, 9 in 10 of them less than 14%, and 32 of 44 less than 10%. `cargo run --release -p soaring-core --example fit -- blind` shows it |
| What keeps it so | `tests/polars.rs`. It has a list of the types that are not good enough yet, which may only get shorter: it also fails if one on the list has become good |
| What shows it | A check sheet for each type, with its outline over a drawing or a photograph, its polar beside the measured ones, and where each figure comes from or that it is estimated. `python3 tools/drawings.py`, then `cargo run --release -p soaring-core --example sheets` writes them to `data/sheets` |
| May we use those drawings? | We may look at them, but not pass most of them on. So `drawings.csv` only says where each one is and where the glider lies on it. The pictures stay on the computer of whoever fetches them |

**What was repaired, 2026-12-31:** 40 of the 45 types are now within the stricter limits. Before, the ASW 28 alone was. With the three types whose polar came from a manual afterwards, it is 43 of 48.

| Repaired | How |
| --- | --- |
| Drag did not depend on speed | Friction now falls with the fifth root of the Reynolds number, as Prandtl found for turbulent flow: with speed, with the depth of the wing, and with the density of the air. This was why most types sank too much in fast flight. A drag curve fitted to each polar was usually 3.0% off without it, and is 1.7% off with it. High up, gliders now have a little more drag for the same indicated speed, as real ones do |
| Drag was fitted to two points | It is now fitted to the whole measured polar, and only to the published glide and sink where there is none. Three numbers are found for each type: its lowest drag, and where the smooth flow ends in fast and in slow flight. The usual difference in each part is now below 1% |
| Published figures that measurements contradict | The measured ones win. The Cirrus now glides 39 to 1 instead of 44, the B4 32 instead of 35 and the Bergfalke 23 instead of 28. Makers are 2% too optimistic, in the middle, and 16% at most. The Club Libelle flies a little slower than published, as it was measured at its lowest sink where ours stalled |
| Behaviour close to the stall | It depends on drag, too, so the estimates for it were chosen again until all stalls, rolls and spins came out as pilots reported. How some types stall is on a knife edge. In a spin with flaps, the test pilot now puts them to neutral, as pilots report: a few types, such as the ASH 25, would otherwise take too long to stop |

**Tails of their real size, 2026-12-31:** until then, every type flew with the tail of the Twin III in proportion to its wing, and most were drawn by eye. Now fin, rudder, tailplane and elevator have the size, the shape and the place that the drawings show, in flight and in the picture.

| Question | Answer |
| --- | --- |
| Where they come from | 79 of the 108 types were measured on a three-view drawing: most of them by the maker, on its website or in a flight manual, or in the OSTIV's books "The World's Sailplanes". Where an area is published too, ours is off by 1 to 3 cm of depth. 12 have the tail of a sister type, and 17 are still estimated by eye: SHK, Nimbus-3, LS4, DG-800, Marianne, SZD-55, Jantar 2B, L-33, Rhönbussard, T.21, Edelweiss, M 200, LAK-12, Eta, EB 28, JS1 and Fox |
| What was wrong before | Some tails were even of the wrong kind: the Perkoz has its tailplane low and behind the fin, not on top of it. The rudders of the Foka, the L-13, the SGS 1-26, the 2-32 and the 2-33 stand above the hull |
| What changes in flight | How strongly each type holds its nose straight, how much its elevator and rudder do, and how it stalls and spins. The elevator and the rudder work by the depth of theirs, from thin aerofoil theory. Polars hardly change: the same 43 of 48 types are within the limits |
| What had to be chosen again | Four estimates for the stalled wing, tail and hull, in `aero.rs`: with real tails, two types never left a long spin, and the ASK 21 came out too late. The new values agree with NACA's and NASA's measurements about as well, and with small changes of each, all tests still pass. Every type now leaves a spin of ten seconds within five. The Ka 6 sinks away gently at last, as pilots report. Question 33 has the figures |
| What is still estimated | The angle at which each tailplane is fixed, and the travel of most elevators and rudders |

**Ailerons, airbrakes and flaps of each type, 2026-12-31:** until then, they stood at the same place on every wing, were as deep and as strong as on the Twin III, and all flaps had the same settings. Now they have the place, the depth and the kind of the real ones, in flight and in the picture.

| Question | Answer |
| --- | --- |
| Where their places come from | 74 of the 108 types were measured on a three-view drawing, 9 have those of a sister type, and 25 are estimated: SHK, Nimbus-3, Janus, Ventus, Ventus-2, LS4, LS7, DG-600, DG-800, Pégase, Marianne, SZD-55, Jantar 2B, L-33, Rhönbussard, T.21, Dart, Edelweiss, M 200, LAK-12, LAK-17, Eta, EB 28, JS1 and Fox |
| Which kinds there are | Airbrakes come out of the top of the wing on 63 types and of both sides on 38. On 7, they are a part of the trailing edge that turns up: Club Libelle, Hornet, Mosquito, Mini-Nimbus, Glasflügel 304, Squale and Calif. The LS3, LS6, LS10 and Diana have flaps and ailerons in one piece |
| How high airbrakes rise | No drawing shows it. For 14 types it comes from the areas in "The World's Sailplanes", and for five from the dives in their flight manuals. The others are estimated: 20% of the chord on top, 24% on both sides, or as much more as they need to hold their greatest speed in a dive of 30 degrees and to approach at 1:7, as the rules CS 22.73 and 22.75 ask. How far that is right only pilots can say |
| What airbrakes do | They have the drag of what stands out of the wing, with the coefficient that German rules counted on, and take lift away. For those on top, that was [measured in Stuttgart](https://ts.ostiv.org/index.php/op/article/view/1840). Those at the trailing edge only brake |
| What ailerons and flaps do | They follow thin aerofoil theory by their depth, as tails do. The strength of the ailerons is then found from the measured rolls. In the middle they do 78% of what the theory says, which has no friction |
| Settings of the flaps | Of the 38 types with flaps, 13 have published ones, some with a setting only to land. Then the ailerons can rise again: to 8 degrees up on the ASW 20, at 55 degrees of flap. For the ASH 26 and the Diana, one of them is published. Those of the 23 others are estimated or those of a relative, as is most of what lies between two published ones |
| How far ailerons move | 21 types have published figures. The others have the mean of those of their kind: 30 degrees up and 13 down for wood and metal, 24 and 13 for glass fibre |
| What changes for the pilot | Open airbrakes take away more lift than before, three times as much on the Twin III: the slowest flight is about 7% faster, and the glider sinks at once when they open. Gliders with trailing-edge brakes come down much steeper. Polars hardly change: the same 43 of 48 types are within the limits |
| Which tests had to change | Those that opened all the airbrakes without rounding out, or always used the same half of them. The pupils who land in the tests now open them a little more or steer more calmly. The Grunau Baby slips by 6.4 degrees when it rolls into a turn, so 7 are allowed instead of 6: its ailerons are the deepest |

| Compared with real ones | Real | PicSim |
| --- | --- | --- |
| Dive at 30 or 45 degrees with open airbrakes, seven cases from flight manuals | 220 to 250 km/h | 6% slower to 1% faster |
| Vertical dive, seven types | 188 to 258 km/h | 9% slower to 26% faster, 9% faster on average |
| Drag of open airbrakes on five types, by [H. Zacher](https://ts.ostiv.org/index.php/op/article/view/1510) | 0.55 to 1.06 m² | 6% more on average. Four of them within 3%, the Ka 7 45% more |
| Lift that they take away, on the same | 6 to 31% | 6 to 11%. He doubts his highest figures himself |
| Slowest flight with open airbrakes: DG-1000, Duo Discus, L-23 | 7.2, 8.5 and 9.0% faster | 6.5, 7.3 and 5.3% faster |
| Approach with open airbrakes, 1.3 times the slowest speed, all but eight old types | 1:7 or steeper, by the rules | 1:9 or steeper. With the highest brakes that would fit their wings, some large ones stay flatter than the rules want |

`tests/brakes.rs` keeps it so. Not simulated yet: flaps that also move with the ailerons (ASW 20, Glasflügel 604), those that slide backwards (L-13), and parachutes at the tail.

**Six types finished one by one, 2027-01-01:** ASK 21, Ka 6 CR, LS4, Discus, ASW 27 and Duo Discus, beside their manuals and type certificates.

| What | Real one | PicSim |
| --- | --- | --- |
| Slowest speed of the ASW 27 at 300 kg, flaps at 3b, 4 and 5 | [70, 67 and 65 km/h](https://www.alexander-schleicher.de/wp-content/uploads/2016/11/270_TM06_E_HB.pdf) | 70, 67 and 65 km/h |
| The same with flaps at 1, 2 and 3a | 83, 78 and 70 km/h | 77, 77 and 74 km/h |
| Slowest speed of the ASK 21 at 470 and 600 kg | 65 and 74 km/h | 65 and 73 km/h |
| Slowest speed of the Duo Discus at 585 kg | [78 km/h](http://thesoaringpage.com/docs/JohnsonDuoDiscus.pdf) | 76 km/h |
| Mean chord of the ASW 27 | 0.643 m | 0.640 m |
| Height of its tail with the wheel | 1.30 m | 1.30 m |

| Question | Answer |
| --- | --- |
| Where their weight is | In the middle of what the [type certificates](https://www.easa.europa.eu/en/document-library/type-certificates) allow, as on the Twin III. It was estimated before, 2 to 6 cm too far forward. The ASG 29 got its own too: it sat at the foremost place allowed, where it stalls more gently than its manual says. The others keep the estimate until theirs are read |
| Angle of the tailplane | It is counted from that of the wing. Since some wings now sit at their real angle, the tail would else have pushed the nose down too much: the Ka 6 dropped a wing where pilots report that it sinks away gently. That of the ASW 27 is from its maintenance manual, that of the ASK 21 is estimated from its spins |
| Flaps of the ASW 27 | Have their real settings, from -2.5 to 24 degrees, and 47 to land. They were estimated before. The flight recorder shows the angle that the maker gives |
| Marks on the airspeed indicator | The ASK 21, Discus, ASW 27 and Duo Discus have those of their manuals. For the others they follow from the stall speed, as the rules ask |
| The first family, 2027-01-01 | The ten by Schleicher of [question 49](#49-how-do-gliders-and-cockpits-come-to-look-real) have the balance of their certificates or data sheets, too, except the ASG 29, which already had it. The ASK 13, Ka 7, ASK 23 and ASW 19 have the marks seen on photographs of their own airspeed indicators, and the Ka 8, ASW 20 and ASW 28 the greatest speed in rough air from their handbook, data sheet or certificate. That of the ASW 15, ASW 24 and ASG 29 is still estimated |
| All the others, 2027-01-01 | The balance of 57 more types, their greatest speed and that in rough air were read in [their type certificates](https://www.easa.europa.eu/en/document-library/type-certificates), and for the Nimbus-3 in the flight manual of the Nimbus-3 T. `gliders.csv` names each certificate. 35 types still have the estimate, because their certificate could not be found or does not say where the weight may be: among them the SHK, Cirrus, Nimbus-2, Mini-Nimbus, Janus, ASW 17, Pégase, Marianne, SZD-55, Jantar 2B, B4, those by Schweizer, and most old ones of wood |
| How far the stick goes back | With its weight in the right place, further back, the ASW 19 dropped its nose more than its test pilots say. It swings past the angle where it would stay at rest. The `fit` example now tries the stall in flight, as the test does, and limits the elevator until the report is met |
| The Duo Discus | Is still 5% off in slow flight, as its measured points are scattered there by more than that. Its slowest speed and its roll were measured by R. H. Johnson in the same flights, and agree |
| Still estimated | How fast the LS4 and the ASW 27 roll, how the ASW 27 stalls, and the travel of its ailerons. Where the centre of gravity of the Ka 6 may be |

| Still outside | Why |
| --- | --- |
| ASH 26, Duo Discus | Their measured points are scattered by more than the limits, so no smooth curve can follow them |
| Pirat, SF 27 | Measured at five speeds only, they lose drag faster in fast flight than friction explains |
| Calif | 5% too little sink in slow flight |

**What was found on 2026-12-30,** with the limits of that day:

| Finding | Measured |
| --- | --- |
| Within the limits | 8 of the 45 types that can be judged: Twin III, ASK 13, ASK 21, ASW 28, Ka 8, DG-100, LS4 and SGS 1-26. For the Twin III, whose drag was fitted to the polar of its maker, the comparison with R. H. Johnson's own measurements is an independent one: 0%, +4% and -5% |
| What is wrong most often | Fast flight. Of the 37 others, 20 sink too much there, by up to 29%, and one too little |
| What else is wrong | The Duo Discus, the Mosquito and the DG-1000 cannot fly slowly enough: near their lowest sink, they are 25 to 36% off. The Cirrus, the B4 and the Bergfalke sink 10 to 20% too little in slow flight, because we took their published glides of 44, 35 and 28 to 1, while 37 to 39, 31 and 23 were measured |
| Polars of XCSoar | Not good enough to judge by. Beside its polar there, the Discus-2 seemed to be the worst of all in fast flight, with 84%. Beside the one that Idaflieg measured, it sinks 4% too much there |
| Shapes | 41 types can now be laid over a drawing or a photograph. 32 of those have a hull that was estimated by eye, and the difference is plain: fins too tall or too narrow, hulls too thin. The same drawings can be measured to repair that |

**Still open:** there is no such limit for the shape yet. The sheets show the difference, and the eye judges.
