# RVK Nuclear

A first-person scavenging game in the ruins of Reykjavík, in the spirit of Fallout 3 and 4. Rust and Bevy.

One 15 kiloton bomb hit the city airport thirty-one years ago. You crawl out of a shelter under Landakot.
Someone lights a fire in Hallgrímskirkja every night.

Play in a browser with WebGPU: https://peachpearorange.github.io/rvk_nuclear/

    cargo run --release

On Linux you need the usual Bevy packages (`libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`).

| Key | |
|---|---|
| WASD, mouse, Space, Shift | move, look, jump, sprint |
| E | search, take, talk, use workbench |
| Left / right mouse, R | attack, aim, reload |
| 1 2 3 | crowbar, pistol, rifle |
| F | light |
| Tab, M | items, map |
| Esc | close a menu, release the mouse |

Junk breaks down into components at a workbench. Radiation lowers your maximum health until you flush it.
The clicking gets faster where it is worse: the crater, and downwind to the east.

## Who is out there

- **Tollmen**: hold the squares and charge for passing. Red paint. They shoot.
- **Hill people**: Hallgrímskirkja and the gardens around it. White paint. Friendly.
- **Shore people**: fish, boats, Grandi. Blue paint. Friendly.
- **Ember**: moved to the crater on purpose. Green paint. Those who stay longest grow into something else.

Also draugar, foxes and sentry robots. Cairns with orange rags mark safe paths.

## How the city is made

1. `tools/fetch_osm.py` and `tools/bake_city.py` turn OpenStreetMap footprints, roads, lakes and trees plus the
   ArcticDEM 2 m elevation model into `assets/city/` (2.6 × 2.8 km, 5270 buildings). About a fifth of the buildings have a
   tagged height. A few large ones are measured from the elevation model. The rest copy similar buildings nearby.
2. `src/blast.rs` runs when the game starts: overpressure from a surface burst, reduced where hills or buildings are in the way,
   compared with the strength of each building's material; then fires that spread downwind, a crater and a fallout plume.
3. `src/buildings.rs` turns each building and its damage into walls, floors, stairs, rubble, furniture and loot. Every
   building can be entered. Far ones are drawn simplified, and detail streams in around you.

4. `src/details.rs` decides who has lived where since, and leaves about 8,900 small scenes behind: camps, toll barricades,
   gardens, graves, shrines, wrecks. `src/kit.rs` builds the pieces and `src/notes.rs` holds the notes you can read.

`tools/fetch_assets.py` and `tools/pack_characters.py` rebuild the models and textures. None of the tools are needed to play.

`cargo test` checks the blast curve, that doors and stairs are walkable, that no hill comes up
through a floor, that scenes are dense, clear of walls and cheap enough to draw, and crafting. `src/testdrive.rs` plays the game
from a script in `RVK_TEST`.

Every push builds the web version and puts it on GitHub Pages (`.github/workflows/pages.yml`). To try it locally: `trunk serve --release`.

## Credits

- Map data © OpenStreetMap contributors, [ODbL](https://www.openstreetmap.org/copyright). `assets/city/` is derived from it and stays under ODbL.
- Elevation: ArcticDEM v4.1, Polar Geospatial Center, CC BY 4.0.
- Models and textures: [Poly Haven](https://polyhaven.com), CC0.
- People: Kenney, "Animated Characters Protagonists", CC0. Repainted.
- Fox: mesh by PixelMannen, CC0; rig and animation by tomkranis, CC BY 4.0; glTF conversion by @AsoboStudio and @scurest, CC BY 4.0. Repainted.
- Robot: Tomás Laulhé (Quaternius), CC0, modified by Don McCurdy. Repainted.
- Font: Share Tech Mono, SIL Open Font License.
