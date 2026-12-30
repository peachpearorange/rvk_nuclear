# RVK Nuclear

A first-person scavenging game in the ruins of Reykjavík, in the spirit of Fallout 3 and 4. Rust, wgpu and winit.

One 15 kiloton bomb hit the city airport thirty-one years ago. You crawl out of a shelter under Landakot.
Someone lights a fire in Hallgrímskirkja every night. All text in the game is in Icelandic.

Play in a browser with WebGPU: https://peachpearorange.github.io/rvk_nuclear/

    cargo run --release

On Linux you need `libasound2-dev libwayland-dev libxkbcommon-dev`.

| Key | |
|---|---|
| WASD, mouse, Space, Shift | move, look, jump, sprint |
| Space while walking into something | climb it, or over it (up to about 2 m) |
| E | take, talk, get on a horse and off it, read a computer, use workbench, cook over a campfire, sleep in a bed or on a mattress (saves the game) |
| Left / right mouse, R | attack, aim, reload (hold R to put the weapon away or take it out) |
| Looking into a container or at a body | wheel to select, E to take, R to take everything |
| 1 2 3 | something to strike with, a pistol or submachine gun, a rifle or shotgun (again for the next one you have) |
| G | throw a grenade |
| C | sneak, and stand up again |
| F | light |
| T | wait, up to a day (not near enemies or in radiation) |
| Tab, M, P | items, map, perks (Q switches between them and the quests), on a console that runs on plutonium |
| In lists | W/S or wheel to select (hold to keep going), A/D for the sections of items, perks and the workbench |
| On the map | drag or WASD to move, wheel to zoom, Space to find yourself |
| Esc | close a menu, release the mouse |

A new game opens with a short film (`src/intro.rs`). Space, E, Enter or Esc skips it.

A day takes 48 minutes, as in Fallout 3. You choose how long to sleep or wait, up to 24 hours. Waiting shows an hour a second go by (`src/rest.rs`). The sun is up from six to eighteen, and nights are dark.

People live by the clock: they are about by day, sit by the fire in the evening, sleep at night and get under a roof in rain and radiation storms. Wake someone with E if you need to talk. Raiders sleep too, but always leave some on watch.

Dying takes you back to where you last slept. The game keeps one save, in `~/.rvk_nuclear.json` or the browser's storage.

Junk breaks down into components at a workbench: raider forts, dead hamlets and old workshops have them. Old food heals slowly and adds radiation. Radiation lowers your maximum health until you flush it.
A computer is read on its own screen: you lean in to it, and back out when you leave.
The clicking gets faster where it is worse: the crater, and downwind to the east.

## Weapons and clothes

Besides the crowbar, pistol and rifle there are knives, bats, machetes, axes, spears, sledgehammers, a submachine gun and a shotgun. They lie in containers and in raiders' pockets, are for sale, and most can be made at a workbench (the guns take the perk Byssusmiður).
In the last section of the workbench, BREYTINGAR, you improve what you have: a sharper edge, nails, a heavier head, a wrapped grip, a longer barrel or a silencer, a big magazine, a red dot sight. They show on the weapon and are lost if you sell or drop it.

You can wear one thing each on head, body, feet and back, and one kind of armour. E in the item list puts it on or takes it off. Clothes stop a little of each blow; a gas mask and a radiation suit keep radiation out, a backpack carries 25 kg more, sneakers are quick, tyres are slow, and fatigues are harder to see when you sneak. What they do is written in `Item::def` in `src/items.rs`, the rest is in `src/gear.rs`.

## Sneaking

You are slower, and seen at half the distance, or an eighth from behind. The first blow on someone who has not noticed does double damage. In the dark you are seen at half the distance, unless your light is on or you stand by a lamp or a fire. Those who lose sight of you go to where they last saw you and look around. The sign at the top says whether anyone has: `[Í FELUM]` hidden, `[SÉST]` seen.

## Perks

Killing things, finding named places and finishing quests give experience. Every level gives one perk to choose, on the P page. There are no skills or attributes besides.
You can do most things from the start, but making grenades, rifles and armour plates takes a perk. Perks make you better at it or let you do more: climb higher, take junk apart anywhere, switch off robots, walk past foxes.
Some have several levels and some need others first. All 46 are in one table in `src/perks.rs`, with what they do to numbers right below it.

Eating the dead is one of them: sneak up to the body of a person and press E, and you choose between searching it and eating it.

## Drugs, limbs and luck

Morphine, berserk, steroids, steam and iodine tablets work for a while: less pain, more damage, more health and strength, everyone else slowed down, half the radiation. All but the iodine can hook you, and then you are worse off whenever you go without. Cocaine makes you a fifth faster and gives your breath back twice as fast for a minute, hooks you more easily than the others, and can't be made. Bjarki in Hallgrímskirkja gets you off them. Iodine can be made at any workbench, the rest takes the perk Lyfjagerð.

One hit in twenty does double damage. Head, arms and legs can be crippled, theirs and yours. A crippled leg slows you down and stops you running, an arm spoils your aim and weakens your blows, and with a crippled head you have no compass. The compass shows enemies only with the perk Á verði. Enemies walk slower, hit less and see less. A med kit, enough sleep in a real bed, Bjarki or Dísa puts you right. A med kit gives its health back over ten seconds or so, not at once.

## Food, drink, sleep and wounds

None of these kills you, and the bottom left corner says when something is wrong. A day is 24 hours, or 48 minutes.

| | Comes after | What it does | What helps |
|---|---|---|---|
| Hunger | 36 hours | a quarter less health at most | any food |
| Thirst | 24 hours | breath comes back half as fast | water: from a bottle, or a lake (E, with some radiation); not the sea |
| Tiredness | 30 hours | shots stray twice as far | sleep |
| Infection | a wound left open for 12 hours | 30 % less health at most | antibiotics, Bjarki or Dísa |

About one blow in seven leaves an open wound. A bandage or a med kit closes it. Bandages and antibiotics can be made at any workbench. Time asleep counts too.

RadFlush takes away radiation and makes you thirsty. Water leaves an empty bottle, and E at a lake fills every empty one you carry. That water is radioactive too, until you boil it over a campfire, or filter it through cloth at a workbench.

Foxes, sheep and horses carry meat. Raw it is worth little and radioactive, a fox most of all, so cook it over any campfire (E).

Herds of horses and sheep graze on the lawns. They run from people, gunfire and foxes, and foxes eat the sheep. Sneak (C) up to a horse and press E: from then on it is yours. It goes where you look, at a tölt, or at a gallop with Shift, and does not mind how much you carry. Half of the blows meant for you hit the horse, and then it bolts. It grazes where you leave it, marked H on the compass, and can die.

A full night is 8 hours in a bed, or 12 on a mattress. Naps add up. Both save the game, but only a bed mends limbs, once you have slept enough.

The numbers are at the top of `src/body.rs`.

## Shops

Ragna and Dísa in Skrot, Stella on Grandi, Bjarki, Lúlli on Laugavegur and Þórdís at Verkstæðið buy and sell for krónur, which lie in containers and in raiders' pockets. They have new stock after you have slept.

## Companions and robots

Hekla, who used to be a Tollman, stands outside the gate of Skrot and comes along if you ask. So does a robot you build. One person and one robot can follow you at a time. They fight what is after you, and wait or go home when told. They can't be killed, but stay down until you help them up with E. Go more than 50 metres away and they get up by themselves and go home.

Three houses have a cellar where someone once built robots: Hreinn's in the centre, Addý's in Vesturbær and Sturla's in Hlíðar. A dead robot stands in front of each. On the robot workbench inside you choose undercarriage, body, head and arms, each of three kinds, made from the same components as everything else. The better parts take the perk Vélmennasmíð. You have one robot, and can change its parts at any of the benches.

The robots that roam the city are put together from the same parts: guards, road robots with ploughs, hovering mail robots and the filleting robots on Grandi.

## Who is out there

- **Tollmen**: hold the squares and charge for passing. Red paint. They shoot.
- **Hill people**: Hallgrímskirkja and the gardens around it. White paint. Friendly.
- **Shore people**: fish, boats, Grandi. Blue paint. Friendly.
- **Ember**: moved to the crater on purpose. Green paint. Those who stay longest grow into something else.

- **Skrot**: a town of scrap metal in the park at Klambratún, round a bomb that never went off. Friendly.

- **Ísleifur**: is building a time machine on Arnarhóll, and is a few parts short.

- **Marteinn**: has a loudspeaker by the ruins of Hljómskálinn and nothing to play on it.

- **Verkstæðið**: mends anything, at the door of the old engineers' school by Háteigsvegur, and trades. The ones in power armour there are working off what they owe.

- **Lúlli**: sells drugs under the sign of an old pharmacy on Laugavegur, and needs three packages delivered. He counts. Unlike everyone else friendly he can be hurt and killed: he shoots back, forgets if you stay away for a while, and has his stock on him.

- **Settlers**: small groups with no colours, on rooftops, in broken houses, in shacks and walled streets. Friendly. Raiders live the same way, and shoot.

Raiders, robots, foxes and the things from the crater fight each other when they meet, whether you are there or not. Bodies lie where they fell, and ravens come to them.

Also draugar, foxes and robots. In some houses draugar, mutated spiders or mutated beetles lie dormant until you walk in on them. They do not exist until you are within 30 m, and then cost one distance check a frame. Cairns with orange rags mark safe paths.

Some things are not in any list of quests: Harpa's robots leave guests with a ticket and empty hands alone, somebody owns the bed in Bjarnaborg,
and the map is wrong near Tjörnin.

## How the city is made

1. `tools/fetch_osm.py` and `tools/bake_city.py` turn OpenStreetMap footprints, roads, lakes and trees plus the
   ArcticDEM 2 m elevation model into `assets/city/` (3.6 × 3.5 km, 7,180 buildings: from Grandi and the airport to Kringlan and Öskjuhlíð). About a fifth of the buildings have a
   tagged height. The map was first 2.6 × 2.8 km. The strips east and south of that come after it in every list, and
   everything left to chance is decided for the old part first (`Phase` in `src/city.rs`), so old saved games still fit. In order:
   `fetch_osm.py A`, `fetch_osm.py B beyond`, `bake_city.py A fetch`, `looks.py`, `bake_city.py AB fetch beyond` (AB has the
   files of both), `looks.py beyond`, `signs.py AB`. A few large ones are measured from the elevation model. The rest copy similar buildings nearby.
2. `src/blast.rs` runs when the game starts: overpressure from a surface burst, reduced where hills or buildings are in the way,
   compared with the strength of each building's material; then fires that spread downwind, a crater and a fallout plume.
3. `src/buildings.rs` turns each building and its damage into walls, floors, stairs, rubble, furniture and loot. Every
   building can be entered. What the blast left is then checked for support, storey by storey: slabs with no wall in reach, roofs
   without both their walls and walls with nothing to brace them come down too, and add to the rubble. Far ones are drawn simplified, and detail streams in around you.
   Some 290 of them have colours, windows, dormers and shop fronts noted by eye from Street View (`tools/looks.txt`, put into
   the city by `tools/looks.py`); the rest get likely ones. Shop signs say what OpenStreetMap has in each building (`tools/signs.py`).
   Statues, busts, memorial stones, benches, hedges, garden walls, fences and flagpoles stand where OpenStreetMap has them (`src/statues.rs`). The best known
   are modelled one by one; the others get a stand-in of the right sort. What a building has besides
   walls and a roof, like the round hall of Alþingishúsið or the spire of Fríkirkjan, is written down in `assets/city/parts.txt`,
   after photos from the same spot that `tools/photos.py` finds on Mapillary.

4. `src/details.rs` decides who has lived where since, and leaves about 16,000 small scenes behind: camps, toll barricades,
   gardens, graves, shrines, wrecks, settlements, raider forts. Some settlements and all forts are streets
   shut at both ends with trash walls between houses that still stand, and barricades reach from house to house.
   `src/settle.rs` builds the settlements in, on and against houses: ramps up to a flat roof or a broken floor, patched floors
   and roofs, shacks, trash walls where the house is open, planks to the next roof, and two-storey rows of shacks. `src/town.rs` builds Skrot, `src/cellars.rs` the robot makers' cellars, `src/timemachine.rs` the time machine, `src/garage.rs` Verkstæðið, `src/stories.rs` the smaller stories tied to one place, `src/streets.rs` the signs, crossings, wires, billboards and shop fronts. `src/kit.rs` builds the pieces and `src/notes.rs` holds the notes you can read, `src/computers.rs` what is on the computers and floppy disks.

`src/robots.rs` has the robot parts and what they do, `src/friends.rs` how companions follow and fight, `src/paths.rs` how creatures find a way round things,
`src/doors.rs` which doors there are and which are locked.

`src/homes.rs` furnishes the homes, shops, offices, cafés, bars and hotels that can be got into; `src/homes/work.rs` has all of that but the homes, and makes each shop or place to eat or drink what its sign says it was. Each room is given a use from its size, its doors and its storey (kitchen, bedroom,
bathroom and so on), then furniture along its walls and in the middle, things on the walls, shelves and tops, and a mess on the floor that grows with the damage.
Nothing goes where it would cut a room in two. Only what can be searched or slept in is a `Prop`; the rest is only looked at. Small things are drawn
only on the storey you are on, or where a window or doorway shows them, and shrink away at a distance that goes with their size.

## How it is drawn

- `src/distance.rs`: what makes the city look full from afar. The mountains and islands around it (`tools/bake_land.py` turns
  a public elevation model into `assets/city/land.bin`, with finer points on the slopes of Esja and far mountains raised 1.6 times, since a wide view on a screen makes them look small), the real houses of the suburbs east and south of the map
  (`tools/bake_suburbs.py`, `suburbs.bin`; only a backdrop), some 40,000 trees that have grown since (birch, willow, poplar, rowan, and spruce away from the bomb) and lupin on the gravel, parked cars, and shadows
  beyond the shadow maps. Past 450 m cars and trees are only a few triangles each. The shadows follow the sun, some lines of the map every frame.
- `src/gfx.rs` and `src/shaders/`: the renderer. Three shadow maps, fog, a few point lights, one vertex format. `src/relief.rs` works out from each texture where its hollows are, for small shadows in the surface; `crevice.wgsl` darkens corners and creases at half resolution.
- `src/creatures.rs`: people and creatures. Bodies are blobs of clay melted together and meshed (`src/sculpt.rs`), then moved by
  two-bone limbs and stepping cycles written in code.
- `src/heads.rs`: a head is one mesh with its own loops of points round eyes, nose and lips, shaped by some twenty sliders (jaw, brow, nose, lips, age and so on). Those with names have theirs written down; settlers are dealt theirs from their number. Hair, brows and beards are strips of strands that the shader cuts out, grown from the scalp and combed. People blink, and their mouths move while they talk.
- `src/clothes.rs`: what people wear, and the same pieces as things to find.
- `src/weather.rs`: overcast, clear, fog, rain, snow and radiation storms, one drifting into the next, and the time of day.
- `src/effects.rs`: muzzle flashes, sparks and grenades, the marks that stay (bullet holes, soot, blood, footprints in snow; the newest 500 are saved with the game, all but the footprints), small fires, and small things knocked about.
- `src/traces.rs`: footsteps by what is underfoot, breath in the cold, and how well you are lit. `src/routine.rs`: what people do at each time of day, and what they say as you walk by. `src/ravens.rs`: ravens.
- `src/music.rs`, `src/sound.rs`: every sound and the music are computed when the game starts. What has a place is heard from there, and dull through walls.
- `src/arms.rs`: the newer weapons and what is fitted to them.
- `src/models.rs`: older weapons, furniture and junk, from boxes, lathed shapes, pipes and clay. `src/homeware.rs` has what stands about in homes, `src/workware.rs` what stands in shops, offices, cafés, bars and hotels.

`tools/fetch_assets.py` rebuilds the textures, except the leaves, which `tools/leaves.py` draws. None of the tools are needed to play.

`cargo test` checks the blast curve, that doors and stairs are walkable, that stairs keep clear of doors, that locks keep you out of locked houses and from nothing else, that no window looks into the house next door, that homes, shops, offices, cafés, bars and hotels are furnished and their rooms can still be walked into, that every piece of slab in a ruin has a wall under it, that no hill comes up
through a floor, that scenes are dense, clear of walls and cheap enough to draw, that nearly everyone in the settlements can be reached on foot, that computers and sleepers are where they should be, that the robot cellars can be walked down into, that companions keep up indoors, that the bus in the opening can be walked through, that what the smaller stories need can be walked to, and crafting, and that every model can be built. `src/testdrive.rs` plays the game
from a script in `RVK_TEST`; its `home`, `shop`, `office`, `food`, `bar`, `hotel`, `thing` and `time` steps go into a building, up to a piece of furniture, and measure what a frame takes.

Every push builds the web version and puts it on GitHub Pages (`.github/workflows/pages.yml`). To try it locally: `trunk serve --release`.

## Credits

- Map data © OpenStreetMap contributors, [ODbL](https://www.openstreetmap.org/copyright). `assets/city/` is derived from it and stays under ODbL. The suburbs come from it by way of [Overture Maps](https://overturemaps.org), with some footprints from Microsoft's ML Buildings (ODbL).
- Buildings and statues were modelled by looking at street photos on Mapillary (CC BY-SA 4.0). No photos are in the game.
- Elevation: ArcticDEM v4.1, Polar Geospatial Center, CC BY 4.0. It is a surface model: `bake_city.py` takes out houses and trees to get the ground. The lawn, wall and paths by the university (`src/campus.rs`) follow OpenStreetMap.
- Land around the city: [Copernicus DEM GLO-30](https://registry.opendata.aws/copernicus-dem/). Produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018, provided under COPERNICUS by the European Union and ESA; all rights reserved.
- Textures: [Poly Haven](https://polyhaven.com), CC0.
- Font: Share Tech Mono, SIL Open Font License.
