# RVK Nuclear: the whole game as one prompt

Build this game. This file is all the design there is.

**How to read it.** Every section has up to three parts:

- **Decided**: the author asked for this. Do it.
- **Filled in**: an AI chose this because nobody had said. It works and is known to fit together. Use it unless you have something clearly better, and if you change it, change it here too.
- **Open**: not settled, or settled badly. Ask the author, or propose something, before building it.

Where nothing is said at all, choose the simplest thing that works and write it down under *Filled in*.
Change this file first and the code second.

---

## 1. What it is

**Decided**
- A first-person 3D game in the ruins of Reykjavík after a nuclear bomb. In the vein of Fallout 3 and 4: wander, scavenge, break things down to components, craft, survive radiation, meet survivors.
- The city is the real Reykjavík, from map data. Somebody who lives there should recognise where they are.
- What happened to the city comes from a simulation of the explosion. It need not be realistic; the aim is a map that plays like Fallout's ruins.
- Somewhat futuristic, retro-futuristic: robots, mutated creatures, power armour, lasers, CRT computers, floppy disks.
- Dense with small things that show what people did in the years since. An empty or flat world is a failure.
- Deeply immersive in small ways, like Skyrim and Fallout or better: people have routines, things react, marks stay.
- What is hardest and matters most: good prose, good faces, fun, and a sense of mystery and discovery.
- All text in the game is in Icelandic: talk, menus, notes, writing on walls.

**Filled in**
- Thirty-one years since the bomb. You grew up in the shelter under Landakot with sixty others, sixty beds and four dance-lesson records. For the last seven years you were alone. Last night the air filter stopped, and you climb out.
- Someone lights a fire in Hallgrímskirkja every night. That is the first thing to walk towards.
- Tone: dry, understated, humane, a little absurd. People talk about small practical things, and the terrible shows through.

## 2. The city

**Decided**
- Every building comes from map data, with its real footprint and as near its real height and look as can be had. Compare with street photos and aerial photos, and fix what is not recognisable. Large, tricky buildings and well-known ones matter most.
- The map reaches as far as 64.105046, -21.856323 (Kringlan and Öskjuhlíð). Suburbs beyond it to the east and south can be seen.
- Esja looks big and detailed from town, with gullies and snow in them.
- Statues stand where they do in reality. So do real street crossings, and signs say what each building really is (no made-up cafés).
- The ground has the right heights. The lawn in front of the university is a known trouble spot.
- Harpa has fallen into a pile of glass.
- Trees are the kinds that would really have grown there since. Rocks look like Icelandic rocks.
- Water ends at a shore, never in mid-air.

**Filled in**
- 3.6 × 3.5 km, about 7,180 buildings. All can be entered in principle.
- Sources: OpenStreetMap (footprints, roads, lakes, trees, uses, statues, hedges, walls), ArcticDEM 2 m (ground, some heights; it is a surface model, so houses and trees are taken out), Copernicus GLO-30 (land around), Overture (suburbs), Mapillary photos to look at only. Keep the credits these require.
- Only a fifth of the buildings have a height on the map. A few large ones are measured from the elevation model; the rest copy similar neighbours.
- Some 290 buildings have colour, windows, dormers and shop fronts noted by eye from photos. Extra parts (domes, spires, glass halls) are written as a short text list per building.
- Modelled one by one: Hallgrímskirkja (hollow nave you can walk into), Sólfar, the kiosk on Lækjartorg, Harpa, the university lawn with Sæmundur on the seal, Alþingishúsið and Austurvöllur, best-known statues. Skeletons of made-up large wrecks can be seen from far off.
- Mountains far away are raised 1.6 times, because a wide view on a screen makes them look small.
- Some 40,000 trees: birch, willow, poplar, rowan, and spruce away from the bomb. Lupin on gravel.

## 3. The bomb

**Decided**
- Simulated, for ruins like those in Fallout.
- What still stands must have something holding it up, and breaks must be ragged and natural, not rectangles.
- Rubble in piles, cracks in concrete.

**Filled in**
- One 15 kt surface burst at the north end of the airport runway.
- Overpressure by the Kinney-Graham curve (×1.8 for the ground), up to 22 % less behind other buildings, ×0.78 behind a hill.
- A building fails at 5.6 psi (timber and corrugated iron), 9.0 (glass) or 10.5 (concrete), each × 0.7 to 1.4. Damage = pressure ÷ strength + fire (0.3 timber, 0.12 others) + decay (0.05 to 0.3). At 1 it has collapsed.
- Heat lights timber houses close in. Fire then spreads house to house for five rounds, further downwind (towards ENE).
- A crater about 47 m in radius, and a fallout plume downwind to the east.
- Then a support check, storey by storey: slabs without a wall in reach, roofs without both walls, and unbraced walls come down and become rubble.

## 4. What people built since

**Decided**
- Settlements, camps and raider bases everywhere, and many of them. Some friendly, some hostile, some dead and abandoned.
- They fit their surroundings: a street shut at both ends with trash walls between houses that still stand, platforms where a floor fell in, patched roofs, shacks, ramps you can walk up, camps on and in buildings. Never a ring of walls in an open field.
- One proper trash town like Megaton.
- Workbenches are not rare.
- Houses with a basement where a hobbyist built robots, with a robot workbench and signs of who they were.

**Filled in**
- About 16,000 small scenes: barricades, camps, graves, gardens, shrines, cairns with orange rags on safe paths, fish racks, wrecks, last stands, playgrounds, laundry.
- Skrot, in the park at Klambratún: a scrap-metal town in a bowl 60 m across, round a bomb marked NR 2 that never went off.
- Three robot cellars: Hreinn's in the centre, Addý's in Vesturbær, Sturla's in Hlíðar (his guard is still on). They were a Thursday club.

## 5. Indoors

**Decided**
- Rooms are full of plausible things. Homes first, then shops, offices, cafés, bars and hotels, each matching what the building was. Chairs partly under tables.
- Doors exist, and many are locked. Fewer rooms open, fewer empty ones.
- Inner walls have thickness and are numerous. Stairs never block a door. No window looks straight into the house next door.
- CRT computers and floppy disks tell what went on there before. Disks can be taken.
- Dormant creatures in some buildings (insects, spiders, people) that cost nothing until you walk in.

**Filled in**
- A room gets its use from size, doors and storey, then furniture along the walls and in the middle, then things on shelves and tops, then a mess that grows with the damage. Nothing may cut a room in two.
- Undamaged houses with no purpose are locked, with boards over the ground-floor windows.
- Sleepers do not exist until you are within 30 m.

## 6. Look

**Decided**
- Colour as in Iceland: under cloud a bluish grey, soft light and weak shadows; in direct sun saturated colour and strong shadows. Not yellow.
- Rough surfaces, small shadows in them, cheap ambient occlusion. Dark, contrasty interiors.
- The city looks detailed from afar too: cars, trees, far houses.
- Weather is varied: it changes gradually, and clouds never jump.
- Day and night.
- Faces realistic as far as is feasible and fast, and all different, made by sliders in code. Hair stands out as strands. Textures sharp up close. Bark and leaves look right (leaves are cut-outs from a texture, not triangles).
- All models are made for this game, in code. No downloaded models.
- The player casts a shadow.

**Filled in**
- Six skies: overcast, clear, fog, rain, snow and radiation storm (green, loud, 1.6 rads a second).
- A day is 48 minutes, sun from six to eighteen, night at 5 % of daylight. The game starts at 14:39.
- Three shadow maps (2048 px, to 14, 45 and 130 m), at most 16 lamps, one vertex format, half-resolution crevice shading. Textures are Poly Haven CC0.
- Bodies are melted clay blobs, meshed, with two-bone limbs moved by code. A head is one mesh with loops round eyes, nose and lips and some twenty sliders. People blink and move their mouths when they talk.

## 7. The player

**Decided**
- WASD and mouse. Sprint runs on stamina and stops when it is out. Slower uphill. Head bob only up and down, when running and jumping.
- Stepping up is smooth. Walking into something and pressing Space climbs it or goes over it, with an animation.
- Sneak is a toggle.
- Hold R to put the weapon away.
- The torch is fairly narrow and points forward.
- Moving about and low cover make you harder to hit. An on-screen mark shows where a blow came from.
- Dying: the view falls to the ground. Sleeping: the screen goes black like a blink.
- Taking something makes it vanish at once.
- Sleeping in a bed or on a mattress saves the game.
- Enemies show on the compass only with a perk.

**Filled in**
- 1.75 m tall, 0.3 m in radius. Walk 4.2, run 6.8, sneak 2.1 m/s. Stamina 100: −11 a second running, +14 resting. Jump 4.8 m/s, gravity 14. Climb up to 2.1 m. Falls faster than 11 m/s hurt.
- 100 health, 80 kg to carry; ×0.45 speed above that. Water halves speed.
- Seen at half the distance when sneaking, an eighth from behind, half in the dark without a light. `[Í FELUM]` or `[SÉST]` at the top says which. A first blow unseen does double damage.
- There is no other way to save, and one save. Death takes you back to where you last slept.

| Key | |
|---|---|
| E | take, talk, use, mount, read, sleep |
| Left, right mouse, R | attack, aim, reload |
| 1 2 3 | melee, small gun, long gun (again for the next one) |
| G, C, F, T | grenade, sneak, torch, wait |
| Tab, M, P, Q | items, map, perks, quests |

## 8. Survival

**Decided**
- Radiation, eating, drinking, sleeping, injuries and infection. Present, but not hard to deal with.
- Old food heals slowly and adds radiation. Med kits work gradually.
- Naps add up. (Fallout 4, where one-hour naps leave you exhausted, is wrong.)
- T opens a wait menu, a bed asks how long. As in Skyrim: waiting shows the clock tick, light change and shadows move behind a blur; sleeping is black.
- Raw meat can be cooked and water boiled at any campfire.
- No adrenaline system. It was built and cut.

**Filled in**

| | Comes after | Effect | Cure |
|---|---|---|---|
| Hunger | 36 h | max health ×0.75 | any food |
| Thirst | 24 h | stamina returns half as fast | water |
| Tiredness | 30 h | shots stray twice as far | sleep |
| Infection | open wound for 12 h | max health ×0.7 | antibiotics, a doctor |

- None of these kills. 15 % of blows leave an open wound; a bandage or med kit closes it.
- Radiation lowers maximum health until flushed. It is worst in the crater and downwind; indoors it is ×0.4.
- A full night is 8 h in a bed or 12 h on a mattress. Only a bed mends limbs. Wait or sleep up to 24 h, an hour a second, not with enemies within 50 m or in radiation.
- A lake gives water with 25 rads. Bottles can be filled; boil it, or filter it through cloth.
- Food heals 1 a second, med kits 6 a second (60 in all).

## 9. Fighting

**Decided**
- Recoil, a good muzzle flash, some blood, holes where bullets hit, sounds for every blow. Grenades.
- Critical hits. Limbs that can be crippled, yours and theirs.
- Melee weapons of many kinds.
- Creatures find their way round things and do not get stuck. Arms do not swing in a silly way.

**Filled in**
- 5 % of hits do double damage. Head shots do double. A limb is lame at 40 damage: leg slows, arm spoils aim, head takes away the compass.
- Grenade: 150 damage, 7.5 m.

| Weapon | Damage | Seconds between | |
|---|---|---|---|
| Knife / crowbar / bat | 15 / 22 / 24 | 0.32 / 0.55 / 0.58 | |
| Machete / spear / axe / sledge | 28 / 27 / 38 / 62 | 0.5 / 0.7 / 0.8 / 1.25 | spear reaches 3.4 m |
| Pistol | 24 | 0.24 | 12 shots, 9 mm |
| Submachine gun | 15 | 0.09 | 30, automatic |
| Rifle | 75 | 1.3 | 5, scope |
| Shotgun | 88 over 8 pellets | 0.9 | 5 |

| Enemy | Health | Damage | Speed | Notes |
|---|---|---|---|---|
| Draugur | 60 | 11 | 4.6 | the irradiated dead; lie still for years |
| Raider, Tollman | 75 | 7 | 3.6 | shoots to 22 m |
| Ember cultist | 65 | 9 | 4.3 | |
| Haugbúi | 320 | 26 | 3.5 | 2.9 m tall; what Ember people become |
| Fox | 36 | 8 | 6.4 | |
| Spider / beetle | 45 / 55 | 10 / 9 | 5.2 / 3.8 | mutated, indoors |
| Robot | by its parts | | | |

- Sides fight each other with or without you: raiders; draugar with haugbúar and Ember; robots; foxes; insects. Bodies stay, and ravens come.

## 10. Things and making things

**Decided**
- Junk breaks down into basic components. Before you do it, the menu says what you would get; that also shows on things you loot.
- Weapons, armour, clothes, ammunition, grenades, drugs and weapon upgrades can mostly be crafted. Rifles, grenades and good armour take a perk.
- Worn armour and clothes show.
- Drugs, with drug crafting.
- Shops.

**Filled in**
- Eleven components: steel, wood, plastic, glass, copper, circuitry, adhesive, cloth, oil, screws, chemicals.
- Junk (yield): tin can 2 steel; alarm clock copper, glass, screw; boombox 3 plastic, circuit, 2 copper; jug 2 plastic; army circuit board 3 circuits, 2 copper; wrench 3 steel, screw; laptop 2 circuits, 2 plastic, glass, 2 screws; camera 2 glass, circuit, screw; bulb glass, copper; cassette player plastic, copper, screw; tape 2 adhesive, cloth; drill 2 steel, 2 screws, copper; jerrycan 3 steel, 3 oil; lubricant 2 oil, steel; brass pot 3 copper; gamepad 2 plastic, circuit; mended thermos steel, 2 adhesive, glass; microwave 4 steel, circuit, glass, copper; gas bottle 4 steel, oil; rubber duck plastic, cloth; bleach 3 chemicals, plastic. Wood lies about.
- What a container holds follows from what the building was.
- Recipes:

| Makes | From | Perk |
|---|---|---|
| Med kit; bandage | cloth, adhesive, plastic; 1 cloth | |
| Antibiotics; iodine | 2 chemicals, glass; 2 chemicals, plastic | |
| RadFlush (−300 rads, makes thirsty) | 2 plastic, 2 glass, oil | |
| Morphine; berserk; steroids; steam | 2–3 chemicals and one or two of glass, oil, plastic, copper | Lyfjagerð |
| 12 pistol rounds; 5 rifle; 6 shells | 2 copper 2 steel; 2 copper 3 steel; copper 2 steel 2 plastic | |
| Pistol | 10 steel, 6 screws, 2 oil | |
| Rifle; SMG; shotgun | 14–16 steel, 6–8 screws, 2–3 oil, wood or plastic, glass for the rifle | Byssusmiður |
| Grenade | 3 steel, 2 oil, circuit, screw | Sprengjur |
| Melee | 2 to 14 steel, wood | |
| Clothes, backpack, gas mask, rad suit, sign and tyre armour | cloth, plastic, steel, adhesive, screws | |
| Armour plate (12 % each, up to 3); vest | 8 steel, 2 cloth, 3 screws, adhesive; 8 steel, 8 cloth, 3 adhesive | Brynjusmiður |

- Five places to wear things: head, body, armour, feet, back. Protection adds up to 75 % at most. Lopapeysa 3 %, leather jacket 8 %, helmet 8 %, sign armour 10 %, tyre armour 16 % (slow), vest 22 %. Rad suit stops half of all radiation, gas mask a fifth. Backpack +25 kg. Fatigues hide you, sneakers are quick.
- Upgrades that show on the weapon: sharp edge ×1.25, nails in a bat ×1.4, heavier head ×1.25, wrapped grip 20 % faster, big magazine ×1.5, red dot halves the spread, long barrel ×1.2 or a silencer.
- Drugs, for one or two minutes: morphine −25 % harm, berserk +25 % damage, steroids +50 health +25 kg, iodine half radiation (4 min), cocaine +20 % speed and fast stamina (cannot be made), steam slows everyone else for 10 s. All but iodine can hook you; without it you are worse than before. A doctor gets you off.
- Money is krónur. Shops sell at 1.5 × value and buy at 0.5 ×. New stock after you sleep.

## 11. Perks

**Decided**
- Perks only. No skills, no attributes. From the start you can do most things at a basic level; perks let you do more and better.
- They depend on one another, and many have levels (Explosives I, II).
- Ideas from Fallout 3, New Vegas and 4, but not bound by them.
- Cannibalism: sneak, press E on a body, choose between two options.

**Filled in**
- Experience: 15 insect or fox, 20 draugur, 25 person, 50 robot, 100 haugbúi, 40 a new place, 200 a quest. The first level takes 100, each after it 25 more. One perk a level.
- 46 perks. (n) is the number of levels, → what comes first.
  - **Bardagi:** Skotfimi (3) +20 % gun damage each. Snögg handtök (2) →Skotfimi: faster reload. Dauðafæri →Skotfimi 2: head shots ×3. Heppnishögg (2): crits 10, 15 %. Banahögg →Heppnishögg: crits ×3. Beinbrjótur: double limb damage. Barsmíð (3): +25 % melee each. Berserksgangur →Barsmíð 2, Harka: under a third of health, hit twice as hard and take half. Vígamóður →Barsmíð 2: 30 % faster melee. Veiðimennska: +50 % on beasts. Sprengjur (3): make grenades +40 %; +40 % reach; your own don't hurt you. Kastarmur →Sprengjur: throw further. Keðjuverkun →Sprengjur 3, Glóð í æðum: at 20 health a nuclear blast goes off in you. Launvíg (3) →Létt skref: sneak attacks ×2.5, 3, 3.5 by gun and ×4, 5, 10 by hand.
  - **Líkami:** Harka (3): −10 % harm each. Lífseigja (2): +20 health each. Stálbein →Harka: limbs last twice as long. Úthald (2): longer sprint. Dauðasprettur →Úthald: a kill refills stamina. Léttfeti →Úthald: 10 % faster unarmoured. Burðarjálkur (2): +25 kg each. Nurlari →Burðarjálkur: light things weigh half. Klifur (2): climb 2.7, 3.3 m. Kattarfætur →Klifur: no fall damage.
  - **Lífsbjörg:** Geislaþol (2): −25, −50 % radiation. Selshamur →Geislaþol: water neither irradiates nor slows. Glóð í æðum →Geislaþol 2: radiation heals. Fegurðarblundur →Geislaþol: sleep clears radiation. Stálmagi (2): half, no radiation from food. Mannát →Stálmagi: eat the dead, 25 health. Skyndihjálp (2): med kits +50, +100 %. Líffærafræði →Skyndihjálp: see enemies' health. Lyfjagerð (2) →Skyndihjálp: make drugs; they last twice as long. Dýravinur (2) →Létt skref: foxes, then insects, leave you alone.
  - **Kænska:** Skrotari (2): scrap anywhere; one more of each. Skotfæragerð →Skrotari: twice the rounds. Byssusmiður →Skrotari. Brynjusmiður (2) →Skrotari, Harka: make plates; plates stop 16 %. Vélamál →Skrotari: switch robots off up close, +25 % harm to them. Vélmennasmíð (2) →Vélamál: better robot parts. Fundvísi (2): one, two more things per container. Landkönnuður →Fundvísi: map shows unfound places. Prútt (2): prices. Námfýsi (3): +10 % experience each. Á verði: enemies on the compass. Létt skref (3): sneaking hides you more; sleepers don't wake; sneak at walking speed.

## 12. Robots, companions, animals

**Decided**
- Robots of many kinds, and robot building like Fallout 4's Automatron.
- Companions.
- Horses and sheep: most of Iceland was not bombed, so they lived. People would ride horses. Fox meat can be cooked.

**Filled in**
- A robot is four parts with three choices each. Undercarriage: feet, tracks, hover. Body: frame, boiler, armour. Head: dome, lens (sees furthest), lamp. Arms: laser (11 damage, slow, 26 m), nail gun (6, fast, 20 m), saws (15, close). Health is undercarriage 60/100/60 + body 20/110/200. Enemy robots use the same parts: guards, road robots, hovering mail robots, fish-filleting robots.
- One person and one robot at a time. They cannot die, but lie down until helped up.
- Horse: sneak up and press E, then it is yours. Tölt 5.2 m/s, gallop 10.5. Takes half the blows meant for you, bolts when hit, can die. No carry limit when riding.
- Sheep and horses can be eaten too. Herds flee from people, shots and foxes.

## 13. Who lives here

**Decided**
- Invented factions and enemies are welcome.
- Power armour needs a reason. The reason: a sort of mafia or cartel, raiders who got good at using the machines that were left behind.
- A man builds a time machine to go back and prevent the bomb, or at least warn people. He asks you for parts and says which ruins to look in. When he has them he goes in, it does something spectacular, and he is never seen again.
- A drug dealer who supplies cocaine and more, with delivery quests. You can attack him, and he fights back.
- People keep hours, walk about, and turn to you only when you talk. They do not stare or swivel after you.

**Open**
- **The author finds the characters and places below uninteresting**, and new ones that lean on them uninteresting too. Treat them as placeholders. Better people, places, factions and quests are the most wanted thing in this file.
- The script will grow a great deal, once there is a good process for writing it. LLM prose gains little from high reasoning effort. Whoever writes should write whole things afresh, not make small tweaks.
- Suggested but never built: rival drug dealers.

**Filled in** (placeholders)
- *Tollmen* (red): hold Austurvöllur and Hlemmur. Used to take a toll, now just shoot. *Hill people* (white): Hallgrímskirkja and its gardens. *Shore people* (blue): Grandi, fish. *Ember* (green): moved to the crater on purpose, and change. *Skrot*: the scrap town. *Verkstæðið*: menders by the old engineers' school; those in power armour are working off a debt that never shrinks. *Settlers*: small groups with no colour.

| Who | Where | What |
|---|---|---|
| Sigrún | Hallgrímskirkja | was a schoolteacher; lights the fire; stays awake for others |
| Bjarki | same | was a dentist, now the doctor; plays the organ with one hand |
| Gunnar | its garden | grows turnips, wants flowers |
| Ragna, Dísa, Kári, Ottó | Skrot | mayor nobody will replace; café without coffee; gate guard; electrician who listens to the bomb |
| Hekla | outside Skrot | left the Tollmen; companion |
| Stella | trawler on Grandi | captain; keeps a light on for the lights in the sea |
| Una | Sólfar | sees those lights too |
| Marteinn | by Tjörnin | the voice on your dance records |
| Ísleifur | Arnarhóll | the time machine |
| Lúlli | old pharmacy, Laugavegur | the dealer; polite, tired, counts his steps |
| Geiri, Helgi | near Hlemmur; a roof | a Tollman who wants out; a watchman who can't come down |
| Þórdís | Verkstæðið | writes the bills |
| Halldór | Bjarnaborg | a draugur who can only walk while someone sleeps in his bed |

## 14. Quests

**Decided**
- A quests page in the menu. The time machine and the drug deliveries (section 13).

**Filled in** (placeholders)
1. **Ljósið á hæðinni.** Find who lights the fire.
2. **Heitt vatn.** The church sits on hot water but the pump controller burnt out. Another is in Harpa, guarded by robots. Then choose who gets the first water: a warm floor to sleep on, or the doctor's laundry. Reward: a rifle.
3. **Morguninn áður.** Ísleifur needs an atomic clock (Raunvísindastofnun), a transmitter valve (Loftskeytastöðin) and a magnet coil (Barnaspítali Hringsins). He can leave you a message under the kitchen table in your shelter. Then he is gone.
4. **Fimmta platan.** Your shelter only ever had four of five records. The fifth, in Safnahúsið, was recorded over: the control tower's last words to Flight 14. Play it over the pond, or put it away and play the dance tune.
5. **Heimsending.** Three packages of cocaine for Lúlli: Sigrún, Helgi, Geiri. Hand over or refuse each; 50 krónur apiece. If Lúlli dies, somebody has to tell the customers.

Not on any list, for the player to stumble on: a theatre ticket and empty hands get you past Harpa's robots, who think you are a guest. The map puts you in the wrong place near Tjörnin until you find the bomb marked NR 3 in it. Halldór's other body is in cell 4 of Hegningarhúsið. Geiri asks whether his old teacher would have him back.

Around 30 notes, 40 computer pages and 20 disks, by place and by faction. Each is under 16 short lines, with one small human detail and no exposition.

## 15. Small things that make it real

**Decided**
- Lots of them, in the spirit of section 1. But the browser has little CPU to spare: full ragdolls are not worth it.

**Filled in**
- By day people are about, in the evening at a fire, at night asleep, in rain under a roof. Raiders too, but some stay on watch.
- Remarks as you pass. Footsteps by what is underfoot, footprints in snow, breath in the cold, sound from its place and dull through walls.
- The newest 500 bullet holes, scorch marks and blood stains stay, and are saved. Small things get knocked about. Fire burns a while after a blast.

## 16. Screens

**Decided**
- The menu is a big rugged handheld console in the manner of a Nintendo Switch, running on a radioactive generator, that you take out and hold. Its sticks and buttons move as you press keys. It should be funny. It is sharp to read.
- Items in sections; the selected one shown as a green hologram. Holding W or S keeps scrolling. Large text, much of the screen used, good map controls.
- Looting is a live popup as in Fallout 4, with the wheel, and time goes on.
- Talk is in a popup, not full screen.
- To read a computer the camera leans in, and the text is on its own screen in the world.
- Fullscreen from the start.

**Filled in**
- Pages: items (weapons, consumables, gear, misc., disks), map, perks, quests. Workbench: things, weapons, clothes, upgrades. Font: Share Tech Mono.

## 17. Opening film

**Decided**
- Inspired by Fallout 3's: a camera move that shows someone in power armour with a laser rifle. Theme music in the manner of Inon Zur's Fallout 3 theme: orchestra, low accordion, ocarina, minor turning to major. No weather sounds.

**Filled in**
- A radio glows and plays a song in the dark. The camera draws back down the aisle of a wrecked yellow bus, out of its open end, into a ruined street that leads up to Hallgrímskirkja, past the figure in armour. Black. Four lines, five seconds each, on the flash, the wind and the silence; those who shut the doors behind them; thirty-one years with the same four records; tonight the air filter stopped.
- C minor to E♭ major, a tune of its own. Any of four keys skips it. 64 seconds.

## 18. Sound

**Decided**
- All music and sound made in code. Fitting music. Quiet weather. Rad-storm gusts that do not repeat noticeably. Guns, blows and draugar must not sound like sine waves. The radio song has to be a real song, not metal banging.

**Filled in**
- In play: two voices a fifth apart in the manner of tvísöngur, bowed drone, plucked strings, D Lydian. On the radio: a slow 1940s-style clarinet tune through a small dusty speaker. A Geiger counter clicks with the dose.

## 19. How to build it

**Decided**
- Rust, compiled to WebAssembly, played in a browser from GitHub Pages, built by GitHub Actions on push. Also runs as a desktop program.
- No Bevy and no other engine: in the browser there is one thread, and a plain setup is less verbose.
- Runs well at 1440p and 120 Hz on a Radeon RX 7700 XT.
- The repository is public. No keys or tokens in it, ever.

**Filled in**
- wgpu 27 (WebGPU in the browser) and winit. Browsers allow 16 textures to a shader.
- Everything streams round the player in 80 m squares: near detail to 110 m, loose things to 45 m, simpler shells beyond. Cull in 20 m squares. At most 80 bodies.
- The city is baked offline by Python scripts into about 4 MB; textures add 3. The blast and everything after it is worked out when the game starts, from fixed seeds, so the world is always the same and saves can refer to it.

**Build in this order,** and look at screenshots at every step, next to photos of the same place:
1. Bake the map. Walk in the untouched city.
2. The blast, the ruins, the support check.
3. Player, looting, one weapon, one enemy, radiation, saving. Put it on the web now, not later.
4. Scenes, settlements, factions.
5. Interiors.
6. Look: light, weather, distance, faces.
7. Crafting, perks, survival, shops, robots.
8. People and quests, last and most carefully.

**Tests that have paid off:** every door and staircase can be walked; every slab has a wall under it; no hill comes through a floor; no window faces another house; no room is cut in two; everyone in a settlement and everything a quest needs can be reached on foot; every recipe can be made from things that exist; every scene is cheap enough to draw; a script plays the game and measures frame time.

## 20. Tried and dropped

Do not do these again: Bevy. Downloaded models. Trash walls in a circle in the open. Harpa still standing. Yellow light. Head bob to the sides. People who swivel to face you. Full-screen talk and loot menus. Leaves as triangles. Tiny quests spun out of existing characters. Adrenaline. Enemies on the compass from the start.

## 21. What this file cannot carry

Without these a rebuild gives the same design, not the same game:
- `assets/city/` and `tools/`: the baked map, the photo notes on 290 buildings (`tools/looks.txt`) and the building parts (`parts.txt`).
- The Icelandic script: `src/quest.rs`, `src/notes.rs`, `src/computers.rs`.
- Named faces: `src/heads.rs`. Music: `src/music.rs`.
- Small numbers: `src/items.rs`, `src/gear.rs`, `src/npc.rs`, `src/body.rs`, `src/perks.rs`.
