# Roadmap

What comes next, in the order that the project owner agreed to on 2026-12-26. Step 3 was added on 2026-12-27, also with their agreement. What the simulator must do is in the [requirements](requirements.md); what was decided and why is in the [open questions](open-questions.md).

**Asked** means that the project owner asked for it. **Proposed** is a suggestion to accept, change or remove. How each thing would be done is proposed. There are no dates.

| | Step | Why at this place |
| --- | --- | --- |
| 1 | [Try it for real](#1-try-it-for-real) | The engine is still on trial, and everything below is built on it |
| 2 | [Trees, buildings and ground](#2-trees-buildings-and-ground) | It changes how terrain is prepared, so it must come before preparing all of France |
| 3 | [Clouds and weather](#3-clouds-and-weather) | The sky is half of what a pilot sees and all that they fly in. Longer flights need weather that differs on the way |
| 4 | [New interface](#4-new-interface) | The panel editor and the choice of a place in France need it. Its weather cards show what step 3 brings |
| 5 | [Gliders, cockpits and panel editor](#5-gliders-cockpits-and-panel-editor) | The new cockpit decides where instruments can go |
| 6 | [The whole of France](#6-the-whole-of-france) | It needs steps 2 to 4 |
| 7 | [Later](#7-later) | |

Steps 3, 4 and 5 don't depend on step 2, so they can go on at the same time.

## 1. Try it for real

**Proposed.** Little work, but it can change the rest of the plan.

- **A real headset, a real Windows computer and a real stick with pedals.** None has been tried. The engine is final only once a headset shows the landscape at its full rate ([question 4](open-questions.md#4-which-technology)).
- **Glider pilots,** above all of the Twin III, to say what doesn't feel right ([question 8](open-questions.md#8-who-tests-how-it-feels)).
- **Files of real flight recorders,** and real flights around LFNL to compare the lift with (requirement A8).
- **The way of drawing.** The game uses the lighter of Godot's renderers. Find out what the heavier one brings to cockpits and trees, and what it costs in a headset, before new models are made for either. On a screen, it takes 1.5 to 2 ms more for each picture ([question 40](open-questions.md#40-should-it-use-dlss-ray-tracing-and-the-like)).

## 2. Trees, buildings and ground

**Asked:** the landscape is still far from the real one, some buildings are trees, and there are too many trees. Several sources may be combined.

What was found around LFNL on 2026-12-26:

| Finding | Measured |
| --- | --- |
| Some "trees" are buildings | About 1% of trees stand where IGN's land cover map has a building: some 160,000 of 16.5 million. 8% of its building area is missing from the map we use, or stands a little beside it. Seen over the aerial image: a house and a hut covered with trees |
| Bushes are drawn as trees | Anything above 2 m becomes a tree. 10% of them are less than 3 m high, and 30% less than 5 m |
| All have the same shape | Every crown is made from one ball. 76% are wider than high |
| Woods are balls side by side | In closed woods there are about 70 round crowns per hectare, often 10 to 14 m wide. Real ones form one uneven surface |
| Places are right | Over the aerial image, most circles fall on real crowns |

So removing trees at random would not help.

**Started on 2026-12-26** ([question 41](open-questions.md#41-how-do-trees-come-closer-to-real-ones)): no more trees on buildings, 9,621 missing buildings added, woods as one surface, bushes, and trees from scans. It also turned out that crowns were split into several trees close to the airfield. **Buildings followed on 2026-12-27** ([question 42](open-questions.md#42-how-do-buildings-come-closer-to-real-ones)): real roof shapes, with the aerial images on them. **Hedges, roads, water and vineyards followed on 2026-12-29** ([question 46](open-questions.md#46-how-do-hedges-roads-water-and-fields-come-closer-to-real-ones)). What remains is below. Of these, the shapes of trees can wait: the project owner said so on 2026-12-29.

- **Real shapes of trees.** Several models for each common kind: holm and downy oak, Aleppo pine, cypress, plane tree, poplar, fir, beech. The free scans found so far are of other trees.
- **Buildings.** Church towers and other shapes that the survey shows badly. Solar farms. Real walls would need photographs taken from the street.
- **Fields.** Orchards that stand in rows, as vines do now. How high other crops stand, from the [register of fields](https://www.data.gouv.fr/datasets/rpg-2022-registre-parcellaire-graphique), so that a student learns to choose one to land in. It depends on the season, which the images don't follow.
- **Images without their old shadows,** and colours that follow the season.

The same land cover would tell the air how fast the ground warms, and the wheels what they roll on.

| Source | For | Licence |
| --- | --- | --- |
| IGN LiDAR HD, heights and points | Woods, trees, roofs | Etalab 2.0 |
| IGN CoSIA | Land cover, trees that are none, missing buildings | Etalab 2.0 |
| IGN BD TOPO | Buildings, roads, water, hedges, airfields | Etalab 2.0 |
| Register of fields (RPG) | Crops | Etalab 2.0 |
| OpenStreetMap | Kinds of single trees, details of villages, solar farms | ODbL, so kept in a file of its own |

**Done when** nobody can point at a tree that is a house in the villages around LFNL, pictures from the same places are compared with real photographs, and it is as fluid as before.

## 3. Clouds and weather

**Asked:** work on them again, until they feel as natural as possible. On a day with cumulus, the ceiling seems to be the same everywhere. There seems to be only one layer of cloud, when a real sky may also have stratus, cirrus and others.

What was found on 2026-12-27 ([question 44](open-questions.md#44-how-do-clouds-and-weather-come-to-feel-natural)):

| Finding | Measured |
| --- | --- |
| Most days had nothing above the cumulus | At the start, 12 of the 13 ready-made days had no middle or high clouds, though two sliders can add them. In real skies, 69% of the days with cumulus have some, at all heights from 3.5 to 10 km. **This is the largest difference** |
| Bases were too level on some days | On "The wind gets up" and "A front comes near", those of neighbouring cumulus differed by 19 to 25 m. In real skies it is 90 m, and less than 25 m in one hour of ten only |
| On other days, they are right | 88 m on "Cumulus", and 125 m on "High summer clouds". In the usual weather from 10:30 UTC on, they rise about as fast as real ones, and four hours later they are 440 m higher over Mont Aigoual than over Montpellier |
| The soil is equally moist everywhere | One number for the whole country, except where simulated rain has fallen. Only the land cover, the relief and the sea make a difference. Solved for real days on 2026-12-28 ([question 44](open-questions.md#the-soil-of-a-real-day)) |
| Higher clouds were two flat sheets | One between 3 and 8 km and one above, with made-up shapes. They weakened the sun equally everywhere, so no patch of shade ever came over a thermal |
| Low clouds of a real day were left out | Days that were grey came out blue: low clouds covered 2% of the sky instead of 82% on 20 March 2025. Solved in part on 2026-12-28 ([question 44](open-questions.md#sheets-of-low-cloud)) |

**Proposed,** in this order:

- **Measure real skies first.** Done on 2026-12-27, with the summer of 2025 above six European stations. `tools/skies.py` measures real and simulated skies in the same way.
- **A sky above each ready-made day** that suits it. Done on 2026-12-27: nine of the 13 have one, with new shapes for both kinds of cloud.
- **Bases that differ, for real reasons.** Done on 2026-12-27: thermals stir the air for two hours before the flight, and it is drier, moister, warmer or cooler from place to place as in the wide simulation.
- **Less perfect cumulus.** Done on 2026-12-28: shreds, ragged old clouds and spreading come by themselves since the air is stirred before the flight. Undersides are uneven too, instead of flat to within 2 m.
- **Several layers at once, from the air.** Done on 2026-12-28: up to four between 2.5 and 12.5 km, where the air is moist, each with its own height, thickness, holes and wind. How much cloud there is in moist air was measured. Only what is finer than the cells of 2 km of the wide simulation is made up.
- **Grey skies.** Done on 2026-12-28: the weather service says how much low cloud there is, and the air at which height. Such a sheet has gaps and lumps, and weakens the thermals. Between the nine places that are asked for, much of it is still missing.
- **Shade that moves.** Done on 2026-12-28: patches of higher cloud pass over, the ground below cools, and the thermals come back with the sun. The simulation and the picture have the same patches.
- **Real days, layer by layer.** Done on 2026-12-28: the layers come from the moisture at each height, which agrees better with real skies than the amounts of cloud that [Open-Meteo](https://open-meteo.com/en/docs) gives. The air is asked for at nine places, so clouds and storms are nearer to where they were, and fronts come from one side ([question 44](open-questions.md#weather-from-several-places)).
- **Fronts that come from one side,** with their clouds, instead of everywhere at once. Done on 2026-12-28.
- **The steady rain of fronts.** Done on 2026-12-28: as much as the weather service says, and as uneven as in a fine weather model ([question 44](open-questions.md#the-steady-rain-of-fronts)).
- **Grey light under a closed sky,** on the ground and in the haze. Done on 2026-12-28 ([question 44](open-questions.md#light-under-a-closed-sky)).
- **Lift that doesn't repeat** every 10 km. Measured on 2026-12-28: it only does for those who fly straight to within 3° of north, east, south or west, and hardly above real ground, so nothing was changed ([question 44](open-questions.md#does-lift-repeat-every-10-km)).
- **Light between layers:** the shade of one on the next, light of its own height for each, and a ring around the sun behind thin cirrus. Done on 2026-12-28, with undersides that glow after sunset, when eyes get used to the dark.

Since 2026-12-28, the weather page and the manual give a range of bases, such as "between about 1,450 and 1,650 m", and the height of each layer above.

**Done when:**

- on each day with cumulus, neighbouring bases differ by 45 to 210 m, as in the middle half of the hours that were measured, and are higher where the ground is drier;
- about seven of ten days with cumulus have other clouds above them, and these are in two layers or more for about a sixth of the time;
- on real days above one of the stations, the layers have about the heights and amounts that it measured, more often than now;
- glider pilots who see pictures of ten skies find them natural;
- it is as fluid as before, with levels of quality for what is heavy.

## 4. New interface

**Asked:** redesign all of it, to be prettier and more modern.

Until version 0.3.0, everything was one dark window full of text, sliders and lists. It could do much, but the player had to read all of it.

**Decided on 2026-12-29,** with drawings of all pages: the look, the pages, and nine steps ([question 47](open-questions.md#47-what-does-the-new-interface-look-like)). The first eight are done. The last is a trial with people who have never seen it. Players get it as version 0.4.0, together with more features that are still to be chosen: the project owner said on 2026-12-29 not to rush it.

- **Flying in three clicks.** The first page offers to fly again, take a lesson, choose a day, or watch a flight. Details come only for those who open them.
- **Gliders in pictures:** a large model that turns, cards by family, and figures that can be compared side by side.
- **Weather as cards** for typical days, with a drawing of clouds, wind and thermals. The sliders stay, one level deeper.
- **A map** to choose the airfield, the start and, later, a task.
- **While the air is prepared,** something to read, or to fly already in still air.
- **During the flight,** short messages that don't hide the view, and a pause page that looks the same as the rest.
- **An icon and a start screen** of its own, instead of those of the engine. Done on 2026-12-29 ([question 48](open-questions.md#48-what-shows-before-the-first-page)).
- **One look for all pages,** with its own letters, icons, colours and movements, kept in one place instead of in each page.

It must keep what works: French and English, readable words on any screen, keyboard, mouse, buttons of a cockpit, and headset.

**Done when** a person who has never seen it flies within a minute without help, and each page fits from 1280 × 720 to 4K.

## 5. Gliders, cockpits and panel editor

### Gliders and cockpits

**Asked:** they look like shapes put together. They must look real, perhaps by using real photographs.

This was because they were: each one was computed from a few outlines, a ball, some cylinders and boxes, and plain paint. 12 of the 108 have a hull measured on a drawing, their own or that of a close relative.

**Built so far, on 2026-12-29 and 30:** the hull of the Twin III, then people, cockpits, boards and light in all 108 ([question 49](open-questions.md#49-how-do-gliders-and-cockpits-come-to-look-real)). 25 boards follow a manual or photographs, 83 are estimated, mostly after a relative. Registration, names, seams, wheels with doors, tape and dirt came on 2026-12-30.

**Asked, 2026-12-30:** gliders are the most important part of the game, so they must be as good as the real ones, for look and for physics.

What was found on the same day:

| Finding | Measured |
| --- | --- |
| Most hulls are estimated | 96 of 108, by eye from photographs. This is a larger difference from the real ones than the way they are drawn: the computed ASK 21 holds up well beside the Twin III, whose hull is a model of its own |
| Slow flight is right | Up to 110 km/h, the sink of 79 types differs from the polars that XCSoar has for them by 4%, in the middle |
| Fast flight is not | At the highest speed of those polars, 34 of the 79 are within 10%, and 13 are more than 25% off. Most sink too much. The worst are the Discus-2 (84%), the ASK 18 (61%) and the DG-400 (52%). Only the best glide, the lowest sink and the slowest speed were ever fitted. Some of those polars are wrong themselves, so a difference says what to check, not who is right. Beside measured polars, the Discus-2 is only 4% off in fast flight, but 20 of 45 types do sink more than 8% too much there. **Repaired on 2026-12-31** |
| Too much is shared | All but the Twin III have the same twist of the wing and the same lift for each angle. Until 2026-12-31, they also had its tail, its ailerons and its airbrakes, in proportion to their wing |
| How they handle is mostly unknown | Nothing was found for 71 types |

**Agreed on 2026-12-30, in this order:**

1. **Say what "as good as the real one" means.** Each type gets a sheet: its outline over a drawing or a photograph, its polar beside measured ones at all speeds, and the source of each figure. A test compares the polars, and this step sets how far they may be off. **Built on 2026-12-30** ([question 52](open-questions.md#52-when-is-a-glider-as-good-as-the-real-one)), with the limits that were decided on 2026-12-31. 41 types lie over a drawing or a photograph.
2. **Repair what all types share.** Physics: drag at high speed, tails of their real size, and ailerons, airbrakes and flaps of each type. Look: the fairings of wheels and wing roots and the smoother hull of the Twin III, made by the game for every type instead of in a model for each. **Drag was repaired on 2026-12-31:** 43 of the 48 types whose polar was found are within the stricter limits. **Tails have their real size since the same day:** 78 types were measured on drawings, 12 have that of a sister type, and 18 are still estimated ([question 52](open-questions.md#52-when-is-a-glider-as-good-as-the-real-one)). **So have ailerons, airbrakes and flaps:** 73 types were measured, 9 have those of a sister type, and 26 are estimated. How high the airbrakes rise is estimated for most. **And all have fairings and a smooth hull,** made by the game, still on the same day ([question 49](open-questions.md#49-how-do-gliders-and-cockpits-come-to-look-real)). So this step is done.
3. **Finish six types completely:** ASK 21, Ka 6, LS4, Discus, ASW 27 and Duo Discus. The project owner compares them with photographs before it goes on. **Built on 2027-01-01, and judged good enough to go on:** shape, canopy, wheels, paint, seats and boards after drawings and photographs, and speeds, balance and flaps after their manuals and type certificates (questions [49](open-questions.md#49-how-do-gliders-and-cockpits-come-to-look-real) and [52](open-questions.md#52-when-is-a-glider-as-good-as-the-real-one)).
4. **The others by family,** about ten at a time, the most flown first. **The first ten, by Schleicher, were built on 2027-01-01 and judged good enough to go on:** ASK 13, Ka 7, Ka 8, ASK 23, ASW 15, ASW 19, ASW 20, ASW 24, ASW 28 and ASG 29. Steel tubes with fabric have hulls of their own kind since then. Since the same day, 58 more have their own hull and wing from drawings, and 57 the balance and the speeds of their type certificates. The second family, 14 by Grob and Schempp-Hirth, the third, 21 by Rolladen-Schneider, DG and Glasflügel, the fourth, 7 more by Schleicher with the Pégase and the eta, the fifth, 11 from Poland, the sixth, the three Czech ones with nine of wood or of steel tubes and fabric, and the seventh, the 7 French ones with the M-200, were built on 2027-01-01, and the eighth, the 4 by Schweizer, on 2027-01-02. What is left for the others: paint, names, tips, airbrakes and boards after photographs. Next: the 12 others.
5. **Ask pilots of each type** how it looks and feels. No table can replace that.

Measured polars are published by [Idaflieg](https://idaflieg.de), for example those of [2002 and 2003](https://idaflieg.de/wp-content/uploads/2022/11/Ergebnisse-der-Flugleistungsvermessung-2002_2003.pdf) and of the [ASW 27 and the ASG 29](https://idaflieg.de/wp-content/uploads/2022/01/Vergleich-der-gemessenen-Idafliegpolaren-aus-verschiedenen-Epochen.pdf). For some rare types there will never be enough: they stay marked "estimated".

**Proposed:**

- **Photographs, in three ways:** as a reference to model from, for details such as labels, fabric, seats and worn paint, and beside the game's picture to compare. Building a model from photographs alone works badly on shiny white hulls, so drawings and measurements stay the base.
- **Our own photographs** are the safest. Clubs could take them, by following a list of views, without people or registrations. Others need a licence that allows it: those of makers usually don't.
- **Models that exist.** FlightGear has an [ASK 21](https://wiki.flightgear.org/Schleicher_ASK_21) and an [ASK 13](https://wiki.flightgear.org/ASK13) under the GPL. The licence of each file has to be checked.
- **Cockpits** with thickness, stitching, screws, reflections in the canopy, moving shadows, hands and the real layout of each type.
- **What is drawn stays what flies** (requirement F11): a test compares each new model with the wing, hull and tail of the simulation.

**Done when** a pilot of the type recognises it from the seat and from outside, without reading its name, and finds that it flies like the real one.

### Panel editor

**Asked:** players choose the instruments that they want on their panel.

**Proposed:**

- **Drag instruments** from a shelf into the panel, in holes of the two usual sizes, 57 and 80 mm. Move, swap or remove them.
- **Kept for each glider,** with ready-made panels: the usual one of the type, school, competition, vintage. A panel is one file, so it can be shared.
- **The same everywhere:** in the cockpit, in a headset, and as the row of large dials in front of a real cockpit.
- **Instruments that exist:** airspeed, two variometers, altimeter, compass, load factor, slip ball, clock, outside temperature.
- **New ones,** by usefulness: final glide and speed to fly, a second altimeter, a flight computer with a map, a radio, a traffic display, a turn indicator.

**Agreed on 2026-12-29,** with XCSoar as the flight computer: see [question 50](open-questions.md#50-how-do-players-choose-their-instruments-and-which-flight-computer-is-there). Built on the same day, and still to be judged by players. A radio and a traffic display are not made yet.

Each new instrument measures what a real one does, with its delays and errors (requirement C8).

## 6. The whole of France

**Asked:** make it available for all of France.

The simulation is ready: nothing in it is tied to one area. The size of the data was the problem: with the detail of today's flying area, metropolitan France would take 450 GB. The project owner cannot host that, and wants the game with its land to stay under 100 GB.

**Decided, 2026-12-30:** the player downloads land by region, about 100 GB for all of France, and flies offline. Finer images can come during the flight, if the player allows it. The form of the files works for the whole world, but only France is prepared for now. All of it is in [question 39](open-questions.md#39-how-does-all-of-france-get-to-the-player).

**In this order:**

1. **LFNL in the new form,** with images of 1.6 m. Done: the project owner finds it sharp enough (2026-12-30).
2. **Two squares elsewhere:** one in the Swiss Alps, with images of another country, and one in the southern hemisphere, with nothing but the free data of the whole world. Neither may need a change of the game. The Swiss one is built (2026-12-30). It did need changes: the ready-made days were told for an airfield near sea level, and clouds that touch a mountain were drawn wrongly. Two in Namibia are built too (2026-12-30). There, the ready-made days had the season and the hours of France.
3. **Choosing a region** on the map, with its size, and downloading it. Built (2026-12-30), and tried with a server on the same computer: nothing is published yet. The same map now also chooses the start, anywhere in the sky or at an airfield, as the project owner asked.
4. **Finer images during the flight,** with a limit on the disk. Built (2026-12-30) for France and Switzerland, and tried with the services of both. Off until the player turns it on.
5. **Better ground close up,** drawn by the game.
6. **France, region by region,** for example: around LFNL, the southern Alps, the Cévennes and Causses, the Pyrenees, then the plains.

**Still to do on the way:**

- **All gliding airfields** with their runways, from BD TOPO and OpenStreetMap, checked on the images.
- **Beyond the border.** The Alps, the Pyrenees, the Vosges and the Jura need the relief of the neighbours, or they end at a wall. That needs other sources.
- **Narrow valleys.** Breezes of Alpine valleys are lost in cells of 2 km. Flying there needs a finer wide simulation.

**Done when** a flight can start from any gliding airfield of France, and go 300 km without a gap.

## 7. Later

All **proposed** unless it says **asked**, the most useful first within each group.

### Installing and updating

**Asked, 2027-01-01:** an installer for Windows, and a launcher that updates the game by itself and checks the SHA-256 of what it downloads. When it comes, and how it works, is still to be agreed. Proposed:

- **An installer for Windows,** made by GitHub with each version: start menu, icon, a way to remove the game, and no administrator rights needed. Recorded flights, settings and downloaded scenery stay when it is removed, unless the player says otherwise. The folder that starts without installing anything stays too (requirement Q8).
- **A launcher,** a small program of its own, because Windows doesn't let a running game replace its own files. It starts the game at once, also without the internet, and gets the next version meanwhile. On Linux it does the same for the folder.
- **Every download is checked** before it is used. Each version already comes with `SHA256SUMS.txt`. That finds damaged files, but not a stranger who replaces both the game and the list, so the list also gets a signature, and the launcher knows the key.
- **Never a broken game:** the new version is unpacked beside the old one, started once as a test, and only then used. The old one stays until the next update, to go back to.
- **Only with the player's consent** (requirement Q6): it asks once, at the first start, before any server hears of the computer. Somebody who says no can still look for a new version by hand.
- **Scenery stays apart:** it is large, changes rarely, and has its own downloads with their own SHA-256.
- **A signed program,** so that Windows doesn't warn. Without it, the installer and the launcher look suspicious to Windows, so this comes first. It takes a certificate, which costs money or an application as an open-source project ([question 26](open-questions.md#26-how-are-versions-published)).

**Done when** somebody without technical knowledge installs the game on a new Windows computer, and has the next version some weeks later without doing anything, and when a download that was changed on purpose is refused.

### Weather

- **A day's briefing** as pilots get it: a sounding, cloud base, wind at each height, and how far one could fly.

### Flying

- **Tasks,** with turning points, start and finish lines, scores, and a race against one's own earlier flights.
- **Other gliders** that circle in the same thermals and show where the lift is, first flown by the computer.
- **Airspace** on the map, with a warning. The French data has to come from the official source, because the file that glider pilots share doesn't state a licence.
- **Flying together online,** in a group or in a race, on servers that anyone can run.
- **Self-launching gliders and engines** that can fail to start.
- **Aerobatics:** the spin that lasts is still too fast.
- **Flight computers outside the game,** such as XCSoar or a real one in a cockpit, which receive what the instruments measure.

### Teaching

- **An instructor's place:** a second screen to change the weather, break the cable, fail an instrument, or take the controls.
- **Two pilots in one two-seater,** on two computers.
- **A whole course,** from the first flight to 50 km, with progress kept on the computer only.
- **Demonstrations** flown by the simulator, which the student then tries.
- **Lessons made by clubs,** with their own airfield, circuit and rules.
- **Fields to land in,** judged afterwards: length, slope, wind, crop, cables.

### Equipment

- **Finer pictures only where the eye looks,** in a headset, which works on cards of all makers.
- **Head tracking** without a headset, and **sticks with motors** that get heavier with speed.
- **Game controllers,** and **macOS** if somebody can try it.

### Community

- **Gliders, panels, airfields and lessons as files** that can be shared and added without programming.
- **More languages,** with a web page to translate them.
- **Sounds recorded in real gliders:** wind, airbrakes, wheel, winch.

## What must not be lost on the way

- **Fluidity** (requirement G26). Each step is measured before and after, on a large screen and with a headset.
- **Honesty.** Lift is never placed by hand, and what is estimated says so.
- **Size.** What is new must not make the first download much larger.
- **Privacy** (requirement Q6). No account, no tracking.
