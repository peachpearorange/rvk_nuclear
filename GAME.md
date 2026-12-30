# RVK Nuclear

Build this game. Whatever is not said here is yours to decide: names, people, places, numbers, story.

## The game
- First-person 3D in the ruins of Reykjavík after a nuclear bomb, in the vein of Fallout 3 and 4. Wander, scavenge, break things down into components, craft, survive radiation, meet survivors.
- Somewhat futuristic, in a retro way: robots, mutated creatures, power armour, lasers.
- What matters most, and is hardest: good prose, good faces, fun, and a sense of mystery and discovery.
- All text in the game is in Icelandic: talk, menus, notes, writing on walls.
- Invent factions, enemies, characters, locations and quests. They have to be interesting.

## The city
- The real Reykjavík from map data, simplified where needed. Someone who knows the city should recognise where they are. Compare with street and aerial photos and fix what doesn't match, above all big, unusual and well-known buildings, where a general method fails.
- It reaches to 64.105046, -21.856323, with the suburbs to the east and south visible beyond.
- Ground heights are right, also in front of the university. Statues, street crossings, rocks and other things on the ground look as they do there. Signs match what each building really is.
- Esja looks as big as it does in reality, with crevices and snow.
- Trees are the kinds that would really have grown there since the bomb.
- Water ends at a shore.

## The bomb
- Simulate the explosion. The aim is a map like Fallout's ruins, not realism.
- What still stands is held up by something. Breaks are ragged, not rectangular.
- Piles of rubble, cracks in concrete. Harpa is a pile of glass.

## What people left and built
- The world is never empty or flat. Details everywhere hint at what survivors have done since.
- Many settlements and raider bases: friendly, hostile, abandoned. They fit the ruins: a street closed at both ends with trash walls, platforms where a floor fell in, mended roofs, shacks, walkable ramps, camps in and on top of buildings. Never a ring of walls in the open.
- A trash town like Megaton.
- Houses with a basement where a hobbyist built robots, with a robot workbench.
- Workbenches are easy to come by.

## Indoors
- Homes, shops, offices, cafés, bars and hotels full of plausible things, without getting in the way of walking. Chairs partly under tables.
- Many doors, many of them locked. Few empty rooms.
- Plenty of inner walls, with thickness. Stairs don't block doors. No windows into the house next door.
- CRT computers and floppy disks tell what went on there. Disks can be taken.
- Dormant insects, spiders and people that cost nothing until the player walks in.

## Look
- Iceland's colours: bluish grey and diffuse under cloud; saturated with clear shadows in sun. Not yellow.
- Rough surfaces with small shadows, cheap ambient occlusion, dark interiors with contrast.
- Detailed from afar too.
- Varied weather that changes smoothly. Day and night.
- Faces as realistic as is feasible and fast, varied by sliders in code. Hair that sticks out. Textures sharp up close. Leaves are a texture with transparency.
- Make all models yourself, in code.

## The player
- Sprint runs on stamina and stops when it is out. Slower uphill. Head bob only up and down.
- Smooth step up onto things. Space while walking into something climbs it or goes over it, with an animation.
- Toggle to sneak. Hold R to put the weapon away. A torch that is fairly directed. A shadow.
- Moving erratically or being partly behind cover makes you harder to hit. A mark shows where an attack comes from.
- The view falls to the ground when you die.
- Things you take vanish at once.
- Sleeping in a bed or on a mattress saves the game.

## Survival
- Radiation, eating, drinking, sleeping, injuries, infection. Not too hard to deal with.
- Old food heals slowly and adds radiation. Cook meat and boil water over campfires.
- Naps add up, unlike in Fallout 4.
- T to wait, and a choice of how long to sleep, as in Skyrim: while waiting you see the clock tick, the light change and the shadows move behind a blur; sleep is black.

## Fighting
- Recoil, good muzzle flashes, some blood, bullet holes, sounds for every hit. Grenades. Guns, melee weapons, critical hits, limbs that can be crippled.
- Enemies find their way around things and move naturally.

## Items and crafting
- Junk breaks down into basic components, and the menu shows which before you do it.
- Many kinds of clothes, armour, weapons and weapon upgrades, many of them craftable. They show when worn or fitted. Rifles, grenades and better armour take a perk.
- Drugs, and making them. Shops.

## Perks
- Perks only, no skills. You can do most things at a basic level from the start; perks let you do more, and better.
- Some depend on others, some have several levels. Look to Fallout 3, New Vegas and 4 for ideas.
- Enemies show on the compass with a perk. Cannibalism: sneak, press E on a body, choose between two options.

## Robots, companions, animals
- Diverse robots, and robot building like Automatron. Companions.
- Horses to ride, and sheep: most of Iceland wasn't bombed, so they survived.

## People and quests
- People have routines, walk about, and turn to you when you talk to them, but don't eerily turn to watch you.
- Power armour belongs to a sort of post-apocalyptic mafia: raiders who got good at using the equipment that was left.
- A man is building a time machine to prevent the bomb, or at least warn people. He asks for components and suggests ruins to look in. When he has them he goes in, it does something flashy, and he is not seen again.
- A drug dealer who sells cocaine and more: delivery quests, rival dealers. You can attack him, and he fights back.

## Immersion
- Loads of small details, like Skyrim and Fallout or better: routines, physics, marks that stay. Mind the CPU: no full ragdolls.

## Screens
- The menu is a big, rugged, RTG-powered Nintendo Switch that you take out. Its sticks and buttons move as you press keys. It should be funny.
- Items in sections, the selected one shown as a green hologram. Hold W or S to scroll. Large text that uses the screen. Good map controls. A quests page.
- Looting is a live popup with the mouse wheel, as in Fallout 4. Talk is a popup too.
- Reading a computer moves the camera up to it, and the text is on its screen.
- Fullscreen from the start.

## Opening and sound
- An opening film inspired by Fallout 3's: a camera pan, and someone in power armour with a laser rifle. No weather sounds in it.
- Its music is like Inon Zur's Fallout 3 theme: orchestra, low accordion, ocarina, minor turning to major.
- All music and sound made in code. Quiet weather, gusts that don't sound repeated, nothing that sounds like a plain sine wave.

## Technology
- Rust, without Bevy or anything else built around parallelism: the game runs in a browser as WebAssembly, on one thread.
- GitHub Actions puts it on GitHub Pages. The repository is public, so no secrets in it.
- Runs well at 1440p and 120 Hz on a Radeon RX 7700 XT.
