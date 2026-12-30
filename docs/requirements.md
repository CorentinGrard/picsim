# Requirements

These describe what the simulator does, not how it is built.

**Confirmed** means that the project owner asked for it. **Proposed** means that it is a suggestion to accept, change or remove.

Priority: **1** = first milestone, **2** = first public version, **3** = later.

## Confirmed

| ID | Requirement |
| --- | --- |
| G1 | It is a glider simulator, comparable in purpose to Condor. |
| G2 | It is open source, under the GNU General Public License, version 3 or later. |
| G3 | It aims to be better than Condor in some areas. |
| G4 | It is as realistic as possible. |
| G5 | It is mainly for teaching. |
| G6 | The terrain matches the real place. The first area is LFNL (Saint-Martin-de-Londres) and its surroundings. |
| G7 | It can later grow to the whole of France, and possibly the world, so nothing may tie it to a single area. |
| G8 | It runs on Linux and on Windows. Whether others follow is still open. |
| G9 | It supports VR. |
| G10 | The first glider is the Grob G 103 C Twin III. |
| G11 | Flight, weather and air are as realistic as possible, based on published research where it exists. |
| G12 | Trees and what else stands on the ground show at low altitude, from the French LiDAR survey if possible. |
| G13 | Mountain wave is simulated. |
| G14 | The cockpit is realistic. Its instruments are accurate, with the delays and errors of real ones. |
| G15 | There are as many gliders as possible. |
| G16 | There is a real game menu. |
| G17 | OpenStreetMap completes the other data where it helps. |
| G18 | It can be used in several languages, starting with French and English. |
| G19 | Rotors are simulated under mountain waves. |
| G20 | Each glider looks like the real one, as exactly as possible. |
| G21 | It can be flown from any real or home-made cockpit, with its stick, pedals and levers, and a television or a VR headset. Nothing is made for one installation only. |
| G22 | The wind can be made visible, as threads that flow smoothly with it, like on weather sites such as Windy. |
| G23 | Words are easy to read on any screen: their size follows its size and density. |
| G24 | Its source is public, with what visitors need to understand it, try it and take part, including pictures and a film. |
| G25 | Each version is built and published automatically from its tag, and numbered by semantic versioning. |
| G26 | It is fluid, without giving up quality for it. |
| G27 | The air near the ground is disturbed by woods and buildings. Wings are flexible. The yaw string looks like wool. The sky and the haze look real. |
| G28 | With the free camera, time stands still for the glider, the clouds and the sun, however fast it moves. The threads of wind follow it wherever it goes. In a replay, time goes on. |
| G29 | Flights are recorded, and can be shown again. |
| G30 | Real flights can be brought in from their IGC files. |
| G31 | Gliders are launched by winch and by aeroplane. |
| G32 | There are prepared lessons. |
| G33 | The weather of a real day can be used. |
| G34 | Clouds look as real as possible. What is heavy to draw has several levels of quality in the menu. |
| G35 | The ground looks real close up. Trees and buildings cast shadows, and there are several kinds of trees. Far and high clouds are drawn. |
| G36 | Each glider handles in its own way. |
| G37 | The weather changes during the flight. |
| G38 | The weather differs from place to place, instead of being the same everywhere, and the wind of the sea comes inland. |
| G39 | The moisture of the ground follows the seasons. There is rain, hail, storms and other weather that pilots meet. |
| G40 | The whole interface is redesigned, to be prettier and more modern. |
| G41 | Trees, buildings and ground come closer to the real place: no building shown as a tree, and no more trees than in life. Several sources of data may be combined. |
| G42 | Cockpits and gliders look real, not like simple shapes put together. Real photographs may help. |
| G43 | Players choose the instruments on their panel. |
| G44 | The whole of France can be flown. The game with its land takes at most 100 GB. Nothing in it may stand in the way of the whole world later. |
| G45 | Clouds and weather feel as natural as possible. The bases of cumulus are not the same everywhere, and there are other clouds, such as stratus and cirrus, in more than one layer. |
| G46 | It has an icon and a start screen of its own. On Linux, it can be put among the applications of the desktop. |
| G47 | There are flight computers in the cockpit, ideally XCSoar itself, as if it belonged to the game. |
| G48 | A flight can start anywhere in the sky, and at an airfield also on the ground. All of that is chosen on one map, which reaches from a runway to other places of the world. |
| G49 | Gliders are the most important part. They are as good as the real ones, in look and in flight. |

Everything below is **proposed**.

## Flight

| ID | Requirement | Priority |
| --- | --- | --- |
| F1 | In still air, a glider sinks like the real one: within 5% of polars measured in flight, on average from the lowest sink to the best glide and in cruise, and within 8% in fast flight. Two real gliders of one type differ as much. See question 52. | 1 |
| F2 | The controls feel right: adverse yaw, sideslip, and heavier or lighter controls with speed. Where test pilots measured how fast a glider rolls, it rolls as fast, within 6%. See G36. | 1 |
| F3 | Each part of the wing feels the air around it, so a thermal lifts one wing before the other. | 1 |
| F4 | The flight behaves the same whatever the display's frame rate. | 1 |
| F5 | Airbrakes and trim work. | 1 |
| F6 | Stall, spin entry and spin recovery are realistic. Gliders sink gently or drop a wing as their test pilots reported, and shake before that. With its weight as far back as in the real tests, the ASK 21 spins as slowly and as steeply as there. See G36. Without orders to pull, the keyboard never leads to a spin. | 2 |
| F7 | Landing works on a runway and in a field, with ground effect, rollout, crosswind, wheel brake, and damage when it is too hard, in the wrong place, or when something is hit on the way. | 2 |
| F8 | Winch launch and aerotow are available, and as high, fast and long as published ones. Cables and weak links can break. What happens depends on how the pilot flies. See G31. | 2 |
| F9 | Flaps, retractable gear and water ballast work on gliders that have them. | 1 |
| F10 | A new glider can be added from published figures, without changing the simulator. In flight, its best glide stays within 3% of them and its lowest sink within 8%. See G15. | 1 |
| F11 | What is drawn and what flies have the same wing, hull and tail. The simulator says which shapes were measured on drawings and which are estimated. See G20. | 1 |
| F12 | Seen from outside, control surfaces, airbrakes and wheel move, and the wings bend with the load. See G20. | 2 |
| F13 | Wings bend and swing with the load, as fast as measured on real ones, and the pilot feels it. See G27. | 2 |

## Air

| ID | Requirement | Priority |
| --- | --- | --- |
| A1 | Ridge lift and the sink behind the ridge come from the wind and the real relief. | 1 |
| A2 | Thermals have a core, surrounding sink, a top, and drift with the wind. | 1 |
| A3 | Thermals are born, grow and die. | 2 |
| A4 | Cumulus clouds show where the thermals are, with a believable delay. Their base and amount follow from temperature and moisture, and their shade cools the ground. | 2 |
| A5 | Thermals start depending on sun, slope and ground cover. | 2 |
| A6 | There is a wind gradient near the ground, and turbulence. | 2 |
| A7 | The weather of a real day, past or forecast, can be loaded, with the wind, temperature and moisture at all heights. It is asked for only when the player wants it, and only a place, points around it to know the weather there and to find the sea, and a date are sent. See G33. | 3 |
| A8 | The simulated lift can be compared with recorded flights from the same day. See G30. | 3 |
| A9 | Mountain waves come from the real relief, the wind and the temperature at each height. Smooth clouds mark their crests when the air is moist. See G13. | 1 |
| A10 | Under strong waves, rotors form by themselves near the ground: rough air, sink, and wind that turns back. High waves that break are rough too. See G19. | 1 |
| A11 | Behind woods, hedges and buildings, the wind is weaker and rougher, as far as measured behind real rows of trees. See G27. | 2 |
| A12 | During the flight, the wind, the pressure, the high clouds and, on real days, the temperature and moisture change as the weather says. Thermals, cumulus, ridge lift and mountain waves follow, without any jump that a glider would feel. Changes such as fronts cross the land from one side. See G37 and G45. | 2 |
| A13 | Temperature, moisture, low wind, height of thermals and cloud base differ between the sea, the coast, plains and high ground, as the sun, the sea and the relief make them. On hot days with little wind, a sea breeze comes inland, with a front that lifts and lower thermals behind. Far clouds show it. See G38. | 2 |
| A14 | Showers and storms grow where the air and the ground let clouds get tall. They bring rain, hail, lightning, thunder, strong lift, strong sink and gusts ahead of them, and they move, grow and die. On a real day, they come only if its air allows them. See G39. | 2 |
| A15 | Rain makes the wing worse, above all a smooth one, and ice makes it much worse and stalls it earlier, as far as measured in wind tunnels. The pilot sees and hears rain, hail and ice on the canopy. See G39. | 2 |
| A16 | Fog and low cloud form where damp air cools or the sea brings it, and lie in valleys and on plains below the hills. They keep the sun from the ground, so there are no thermals under them, and the sun thins them. See G39. | 2 |
| A17 | Bases of cumulus differ from cloud to cloud and from place to place as much as in measured skies, because the ground and the air differ. See G45. | 2 |
| A18 | Several layers of cloud can lie above each other, where the air is moist, each with its own height, thickness and wind. Their shade passes over the ground and weakens the thermals there for a while. Whoever flies through a thick one sees nothing, and gets ice below 0 °C. See G45. | 2 |
| A19 | On days when sheets of low cloud cover much of the sky, they do in the simulator too: about as much as the weather service says at the places that it was asked for. They have gaps, weaken the thermals and can be flown over. See G45. | 2 |
| A20 | Fronts bring steady rain for hours from thick clouds, as much on average as the weather service says, and as uneven as in a fine weather model. It moves with the wind, partly dries up on its way down, cools the air and wets the ground, and it has no lightning. See G45. | 2 |

## World

| ID | Requirement | Priority |
| --- | --- | --- |
| W1 | LFNL and its surroundings with real relief (see G6). The size of the area is still open. | 1 |
| W2 | Aerial images on the ground, good enough to choose a field to land in. | 2 |
| W3 | All data may be redistributed, and its sources are credited. | 1 |
| W4 | Adding an area is a documented process that anyone can repeat. | 2 |
| W5 | Trees, buildings and high-voltage lines stand where they really are, at their real size, and the glider can hit them. Nothing built is shown as a tree, and bushes are shown as bushes. Roofs have their real slopes, and look as they do from the air. Hedges are closed and reach the ground. See G12 and G41. | 2 |
| W6 | Windsocks, other airfields, masts, water towers, wind turbines and small power lines stand where OpenStreetMap has them. See G17. | 2 |
| W7 | The brightness of the sky, the haze and its top follow from the height of the sun, the visibility and the inversion. See G27. | 2 |
| W8 | Cumulus have flat bases, round tops, and shade of their own that follows the sun. Whatever the quality chosen, clouds stand in the same places with the same shapes. See G34. | 2 |
| W9 | While landing, the ground shows its height and speed: grass, soil or stone where the land cover has them, in the colours of the aerial image. See G35. | 2 |
| W10 | Shadows of trees and buildings follow the sun. Pines, firs and leafy trees stand where the images and the forest inventory have them. See G35. | 2 |
| W11 | The higher clouds of a real day are where its air is moist, and cover as much of the sky as real ones do in such air. Far away, no pattern of clouds repeats visibly, and near the glider each cumulus stays on its lift. See G35. | 2 |
| W12 | Storms can be seen from afar: their towers, their tops spread by the wind, their rain and their lightning. Lightning never makes the whole view flicker fast. See G39. | 2 |
| W13 | Fog hides the ground, the trees and the cables as much as its water says. Hills stand out of it, and the light under it is grey and without shadows. See G39. | 2 |
| W14 | Under a closed sky, the ground, the haze and the clouds all get the grey light that comes through, with no glow where the sun is hidden. Eyes get used to it, so everything can still be seen well. See G45. | 2 |
| W15 | The edges of roads, rivers and lakes are sharp from any height. Water mirrors the sky and the sun, ruffled by the wind, and shows from afar as in life. Beds that are dry on the images stay dry. See G41. | 2 |
| W16 | Vines stand in rows, each where the images show it, and wreck a glider that lands among them. So a pilot must tell them from fields to land in. See G41. | 2 |
| W17 | The closer to the ground, the finer it looks, down to grass and stones. What is fetched during a flight never changes the shape of the ground. See G44. | 2 |

Sources for France, from IGN under the Etalab 2.0 open licence:

- **Relief:** [LiDAR HD terrain model](https://www.data.gouv.fr/datasets/mnt-lidar-hd), 50 cm grid. Checked on 2026-12-24: data was present at all 42 points sampled within 50 km of LFNL. [RGE ALTI](https://geoservices.ign.fr/rgealti) (1 m, no longer updated since 2024) can fill any gaps.
- **Aerial images:** [BD ORTHO](https://www.data.gouv.fr/datasets/bd-ortho-r), 20 cm.
- **Trees:** [LiDAR HD height model](https://geoservices.ign.fr/lidarhd), 50 cm grid. It covers the whole flying area around LFNL.
- **Buildings and high-voltage lines:** [BD TOPO](https://geoservices.ign.fr/bdtopo).
- **What covers the ground,** and buildings missing from BD TOPO: [CoSIA](https://www.data.gouv.fr/datasets/cosia), cells of 20 cm.
- **Kinds of woods:** [BD Forêt](https://geoservices.ign.fr/bdforet).
- **Hedges, roads and water:** BD TOPO, corrected with CoSIA.
- **Vineyards:** the [register of fields](https://www.data.gouv.fr/datasets/rpg-2022-registre-parcellaire-graphique) that farmers declare, and CoSIA. Their rows are found on BD ORTHO.

What IGN lacks comes from [OpenStreetMap](https://www.openstreetmap.org/copyright), under the Open Database Licence.

## Cockpit and controls

| ID | Requirement | Priority |
| --- | --- | --- |
| C1 | Airspeed, altitude, vario and wind are readable. | 1 |
| C2 | The vario has sound. | 1 |
| C3 | It can be flown with a joystick, or with keyboard and mouse. A keyboard alone is enough to circle in a thermal and to land. Without pedals, turns can be coordinated automatically. | 1 |
| C4 | You can look around freely, including into the turn. | 1 |
| C9 | In front of a real cockpit, the picture shows no other cockpit, but the dials of the player's panel, large enough to read from the seat. A flight computer can be on a screen of its own, or a real one can hear the flight. The player knows how large things look compared with life. See G21. | 1 |
| C5 | Stick, pedals, levers and buttons can be assigned and calibrated from the seat of a cockpit, without a keyboard, even if they are on several devices. A control that is unplugged or silent never makes the glider do something unexpected. See G21. | 1 |
| C6 | There is a yaw string, a compass and a simple final glide indicator. | 2 |
| C8 | Instruments work from what real ones measure: pressures, the earth's field, acceleration. Exact figures can be hidden. See G14. | 1 |
| C7 | In a VR headset, the pilot sees the cockpit and the landscape in life size, the picture keeps up with the headset, menu and messages can be read, and the flight stops when the headset is taken off. The same flight goes on without a headset. See G9. | 2 |
| C10 | Head tracking without a headset is supported. | 3 |
| C14 | Players fit instruments into the holes of their panel, for each glider, with mouse, keyboard, headset or the buttons of a cockpit. A panel can be kept and shared. See G43. | 2 |
| C15 | A flight computer only knows what instruments measure. It can be read and touched in flight, and never stops the flight. See G47, C8. | 2 |
| C11 | Showing the wind doesn't change it. The threads follow the same air that the glider flies in, and tell rising from sinking air. They surround whoever looks, even far from the glider. See G22, G28. | 1 |
| C12 | At any screen size from 1280 × 720 up, each page of the menu fits, and the player can make words larger or smaller. A long page never makes the words of another one smaller. See G23. | 1 |
| C13 | Yellow, blue, green, red and white mean the same in the menu as on the handles of real gliders, and no meaning rests on colour alone. Words over the landscape can be read under the brightest sky. See G40. | 2 |

## Flying sessions

| ID | Requirement | Priority |
| --- | --- | --- |
| S1 | You can pause, restart, and start in the air or on the ground. See G48. | 1 |
| S8 | A menu gives the choice of glider, load, weather, airfield and start, and of settings for picture, sound and controls. It works with keyboard or mouse, and remembers the last choice. The last flight starts again with one click, any other day with three. See G16, G40. | 1 |
| S9 | While the air is prepared, a flight that begins in the air can already be flown, in still air. The simulated wind then comes in little by little. See G40. | 2 |
| S2 | Flights are saved as IGC files that say they were simulated, and IGC files of real flights can be shown. See G29, G30. | 2 |
| S3 | Flights can be shown again exactly as they were flown, from any side and at any speed. The player can fly on from any moment. See G29. | 2 |
| S4 | Lessons cover speed, turns, stalls, thermals, both launches, the circuit, a cable break and an outlanding. Each ends with a debrief that says what was good and what to do better. See G32. | 3 |
| S5 | Cross-country tasks can be set and scored. | 3 |
| S6 | Several people can fly together online. | 3 |
| S7 | Online results can be checked, because anyone can modify an open-source program. | 3 |

## Quality

| ID | Requirement | Priority |
| --- | --- | --- |
| Q1 | It runs on Linux. | 1 |
| Q2 | It also runs on Windows. Both are tested before each version, which is only published if they pass. See G25. | 1 |
| Q8 | It can be copied to a computer as a folder, and starts without installing anything. Its first land comes with it, and more is downloaded by region. | 1 |
| Q3 | It stays at 60 frames per second or more on a mid-range gaming laptop. | 2 |
| Q4 | Flight and air behaviour are tested automatically, without a display. | 1 |
| Q5 | It works offline once the land of a region is there. Finer images may come during the flight, but only if the player allows it, and never more than fits the room given to them. See G44. | 2 |
| Q6 | No account and no tracking. Before another service can see where somebody flies, the game says so and asks. | 1 |
| Q7 | The interface is in French and English, and follows the computer's language unless told otherwise. Another language can be added without changing the simulator. See G18. | 1 |
| Q9 | Damaged files, and weather that makes no sense, never stop it: what is wrong is left out, and the rest goes on. See question 45. | 1 |
