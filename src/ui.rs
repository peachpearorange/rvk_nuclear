//! Fallout-style green terminal HUD, what the handheld shows (items, map, perks), looting, crafting and dialogue.
use crate::Game;
use crate::blast::Blast;
use crate::body;
use crate::city::*;
use crate::gfx::Pixels;
use crate::handheld::{Handheld, SCREEN};
use crate::input::{Input, Key};
use crate::items::*;
use crate::computers::{DISKS, PAGES};
use crate::notes::NOTES;
use crate::npc::{Kind, Who};
use crate::perks::{self, BRANCHES, Perk};
use crate::player::*;
use crate::prelude::*;
use crate::quest::*;
use crate::robots::SLOTS;
use crate::sound::*;
use crate::trade;
use crate::world::*;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use std::collections::{BTreeSet, HashMap};

const GREEN: [u8; 4] = [26, 255, 128, 255];
const DIM: [u8; 4] = [26, 255, 128, 64];
const RED: [u8; 4] = [255, 60, 45, 255];

// ------------------------------------------------------------------------------ drawing

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UiVert {
    pos: [f32; 2],
    uv: [f32; 2],
    col: [u8; 4],
    /// 0 plain, 1 letter, 2 map
    kind: u32,
}
/// Letters already drawn, packed in rows on one texture.
pub struct Atlas {
    font: FontRef<'static>,
    have: HashMap<(char, u32), Letter>,
    at: (u32, u32),
    row: u32,
    /// Not yet on the graphics card: x, y, width, height, coverage.
    pub fresh: Vec<(u32, u32, u32, u32, Vec<u8>)>,
}
#[derive(Clone, Copy)]
struct Letter {
    /// Offset from the pen, then place in the atlas and size.
    off: Vec2,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Atlas {
    pub const SIZE: u32 = 1024;
    pub fn new() -> Atlas {
        let font = FontRef::try_from_slice(include_bytes!("../assets/fonts/mono.ttf")).unwrap();
        Atlas { font, have: HashMap::new(), at: (1, 1), row: 0, fresh: vec![] }
    }
    fn letter(&mut self, c: char, px: u32) -> Letter {
        if let Some(l) = self.have.get(&(c, px)) {
            return *l;
        }
        let g = self.font.glyph_id(c).with_scale_and_position(PxScale::from(px as f32), ab_glyph::point(0.0, self.font.as_scaled(px as f32).ascent()));
        let mut l = Letter { off: Vec2::ZERO, x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        if let Some(o) = self.font.outline_glyph(g) {
            let b = o.px_bounds();
            let (w, h) = (b.width().ceil() as u32, b.height().ceil() as u32);
            if self.at.0 + w + 1 > Self::SIZE {
                self.at = (1, self.at.1 + self.row + 1);
                self.row = 0;
            }
            if self.at.1 + h + 1 > Self::SIZE {
                // Full, after many window sizes: start again.
                self.have.clear();
                (self.at, self.row) = ((1, 1), 0);
            }
            let mut px = vec![0u8; (w * h) as usize];
            o.draw(|x, y, c| px[(y * w + x) as usize] = (c.clamp(0.0, 1.0) * 255.0) as u8);
            l = Letter { off: Vec2::new(b.min.x, b.min.y), x: self.at.0 as f32, y: self.at.1 as f32, w: w as f32, h: h as f32 };
            self.fresh.push((self.at.0, self.at.1, w, h, px));
            self.at.0 += w + 1;
            self.row = self.row.max(h);
        }
        self.have.insert((c, px), l);
        l
    }
}

/// Collects this frame's rectangles and letters, cut off at the edges. Positions are in points; `k` pixels make one.
struct Ui<'a> {
    a: &'a mut Atlas,
    v: Vec<UiVert>,
    k: f32,
    w: f32,
    h: f32,
}
impl Ui<'_> {
    fn quad(&mut self, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], col: [u8; 4], kind: u32) {
        // Shares of the rectangle that are inside.
        let (i0, i1) = ((-x / w).max(0.0), ((self.w * self.k - x) / w).min(1.0));
        let (j0, j1) = ((-y / h).max(0.0), ((self.h * self.k - y) / h).min(1.0));
        if !(i0 < i1 && j0 < j1) {
            return;
        }
        let c = |i: f32, j: f32| UiVert { pos: [x + w * i, y + h * j], uv: [uv[0] + (uv[2] - uv[0]) * i, uv[1] + (uv[3] - uv[1]) * j], col, kind };
        self.v.extend([c(i0, j0), c(i0, j1), c(i1, j0), c(i1, j0), c(i0, j1), c(i1, j1)]);
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: [u8; 4]) {
        let k = self.k;
        self.quad((x * k).round(), (y * k).round(), (w * k).round(), (h * k).round(), [0.0; 4], col, 0);
    }
    /// Four corners in order.
    fn shape(&mut self, p: [Vec2; 4], col: [u8; 4]) {
        let c = |i: usize| UiVert { pos: (p[i] * self.k).to_array(), uv: [0.0; 2], col, kind: 0 };
        self.v.extend([c(0), c(1), c(2), c(0), c(2), c(3)]);
    }
    /// Width of one letter; the font is monospaced.
    fn cell(&self, size: f32) -> f32 {
        self.a.font.as_scaled(PxScale::from((size * self.k).round())).h_advance(self.a.font.glyph_id('0')) / self.k
    }
    /// Lines are centred on x (0.5), end there (1) or start there (0). Returns the height used.
    fn text(&mut self, x: f32, y: f32, size: f32, align: f32, s: &str) -> f32 {
        let (cell, px) = (self.cell(size), (size * self.k).round() as u32);
        let mut n = 0;
        for line in s.split('\n') {
            let mut pen = x - line.chars().count() as f32 * cell * align;
            for c in line.chars() {
                let l = self.a.letter(c, px);
                if l.w > 0.0 {
                    let s = Atlas::SIZE as f32;
                    let (gx, gy) = ((pen * self.k).round() + l.off.x, ((y + n as f32 * size * 1.2) * self.k).round() + l.off.y);
                    let uv = [l.x / s, l.y / s, (l.x + l.w) / s, (l.y + l.h) / s];
                    // A shadow, or a white sky drowns it.
                    let d = self.k.round().max(1.0);
                    self.quad(gx + d, gy + d, l.w, l.h, uv, [0, 0, 0, 200], 1);
                    self.quad(gx, gy, l.w, l.h, uv, GREEN, 1);
                }
                pen += cell;
            }
            n += 1;
        }
        n as f32 * size * 1.2
    }
}
/// Break lines at spaces to fit `n` letters.
fn wrap(s: &str, n: usize) -> String {
    let mut out = String::new();
    for (i, line) in s.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if line.chars().count() <= n {
            out += line;
            continue;
        }
        let mut len = 0;
        for w in line.split(' ') {
            let k = w.chars().count();
            if len > 0 && len + 1 + k > n {
                out.push('\n');
                len = 0;
            } else if len > 0 {
                out.push(' ');
                len += 1;
            }
            out += w;
            len += k;
        }
    }
    out
}

/// Top-down map drawn from the same data as the world.
pub fn map_image(city: &City, blast: &Blast, cover: &Cover) -> Pixels {
    let (h, all) = (1800u32, city.all());
    let w = (h as f32 * all.size().x / all.size().y) as u32;
    let mut d = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = Vec2::new((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32) * all.size() + all.lo;
            let k = if city.water(p).is_some() {
                0.02
            } else if p.distance(blast.zero) < blast.crater_r {
                0.75
            } else if let Some(b) = city.building_at(p) {
                if blast.damage[b].amount > 0.95 { 0.2 } else { 0.42 }
            } else if cover.at(p).x > 0.4 {
                0.14
            } else {
                0.08
            };
            d.extend([(25.0 * k) as u8, (255.0 * k) as u8, (128.0 * k) as u8, 255]);
        }
    }
    Pixels { w, h, rgba: d }
}

/// The part of the map on screen, and the pointer over it.
#[derive(Default, Clone, Copy)]
pub struct MapView {
    /// Place in the middle.
    at: Vec2,
    /// 1 shows the whole height of the city.
    zoom: f32,
    /// From the middle of the screen, in screen heights.
    pointer: Vec2,
}
impl MapView {
    /// Metres to one screen height.
    fn span(&self, all: Area) -> f32 {
        all.size().y / self.zoom
    }
    fn steer(&mut self, keys: &Input, dt: f32, all: Area, me: Vec2) {
        let key = |a: Key, b: Key| (keys.pressed(a) || keys.pressed(b)) as i32 as f32;
        let go = Vec2::new(key(Key::KeyD, Key::ArrowRight) - key(Key::KeyA, Key::ArrowLeft), key(Key::KeyS, Key::ArrowDown) - key(Key::KeyW, Key::ArrowUp));
        self.at += go * self.span(all) * 0.7 * dt;
        let moved = keys.mouse / 800.0;
        if keys.button[0] {
            self.at -= moved * self.span(all);
        }
        self.pointer = (self.pointer + moved).clamp(Vec2::new(-0.9, -0.5), Vec2::new(0.9, 0.5));
        if keys.wheel != 0.0 {
            // What is under the pointer stays there.
            let old = self.span(all);
            self.zoom = (self.zoom * 1.25f32.powf(keys.wheel.clamp(-3.0, 3.0))).clamp(1.0, 14.0);
            self.at += self.pointer * (old - self.span(all));
        }
        if keys.just_pressed(Key::Space) {
            (self.at, self.zoom, self.pointer) = (me, self.zoom.max(5.0), Vec2::ZERO);
        }
        // No further than a little past the edge.
        let (mid, far) = ((all.lo + all.hi) / 2.0, (all.size() / 2.0 - 0.4 * self.span(all)).max(Vec2::ZERO));
        self.at = self.at.clamp(mid - far, mid + far);
    }
}

/// Notice named places, and put the quest item out once someone has asked for it.
pub fn discover(g: &mut Game) {
    if g.mode == Mode::Intro {
        return;
    }
    for (n, p) in &g.city.places {
        let near = if n == crate::stories::THIRD { 7.0 } else { 55.0 };
        if v(p).distance(g.pl.pos.xz()) < near && !g.found.contains(n) {
            g.found.insert(n.clone());
            if n == crate::stories::THIRD {
                g.pl.marks.insert(Mark::Beside);
            }
            g.log.say(format!("FUNDIÐ: {}. +{} reynsla", n.to_uppercase(), g.pl.worth(perks::PLACE)));
            g.pl.learn(perks::PLACE, &mut g.log);
        }
    }
    if g.quest == Quest::GetController && !g.placed {
        g.placed = true;
        g.chunks.add_quest_item(&g.city);
    }
}

/// The section of the inventory after those for items.
const DISKS_TAB: usize = SECTIONS.len() - 1;
/// The section of the workbench where weapons are improved.
const MODS_TAB: usize = BENCH.len() - 1;
fn count(i: &Item, n: &u32) -> String {
    if *n > 1 { format!("{} ({n})", i.def().name) } else { i.def().name.to_string() }
}
static NOTHING: Bag = Bag(std::collections::BTreeMap::new());
/// What the one you trade with has.
fn counter(mode: Mode, boxes: &HashMap<u64, Bag>) -> &Bag {
    if let Mode::Trade(w) = mode { boxes.get(&trade::till(w)).unwrap_or(&NOTHING) } else { &NOTHING }
}
/// Rows of the open list.
fn rows(mode: Mode, tab: usize, pl: &Player, talk: (Quest, Machine), shop: &Bag) -> Vec<String> {
    match mode {
        Mode::Items if tab == DISKS_TAB => pl.disks.iter().map(|d| DISKS[*d].title.to_string()).collect(),
        Mode::Items => pl
            .bag
            .0
            .iter()
            .filter(|(i, _)| i.section() == tab)
            .map(|(i, n)| {
                let d = i.def();
                let (h, r) = pl.dose(*i);
                let info = match d.usage {
                    Use::Weapon(_) => format!("SKAÐI {:.0}{}{}", pl.damage(&pl.arm(*i)), if pl.weapon == *i { "  [Í HENDI]" } else { "" }, pl.mods.iter().filter(|f| f.0 == *i).map(|f| format!("  +{}", f.1.name())).collect::<String>()),
                    Use::Wear(w) => w.text() + if pl.wears(*i) { "  [Á ÞÉR]" } else { "" },
                    Use::Aid(..) if r < 0.0 => format!("{r:.0} RAD{}  VELDUR ÞORSTA", if h > 0.0 { format!("  +{h:.0} LÍF") } else { String::new() }),
                    Use::Aid(..) => format!("+{h:.0} LÍF  LOKAR SÁRI{}", if r > 0.0 { format!("  +{r:.0} RAD") } else { String::new() }),
                    Use::Food(..) => format!("+{h:.0} LÍF HÆGT  +{r:.0} RAD"),
                    Use::Drink(r) => format!("SLEKKUR ÞORSTA{}", if r > 0.0 { format!("  +{r:.0} RAD") } else { String::new() }),
                    Use::Bottle => "FYLLIST Í TJÖRN".into(),
                    Use::Bandage => "LOKAR SÁRI".into(),
                    Use::Antibiotic => "EYÐIR SÝKINGU".into(),
                    Use::Drug(..) => body::effect(*i).to_string() + &pl.drugs.get(i).map_or(String::new(), |t| format!("  [{:.0} s]", t.ceil())),
                    Use::Thrown(_) => format!("SKAÐI {:.0}  [G] KASTA", pl.blast().0),
                    _ if *i == Item::ArmourPlate => format!("VÖRN {:.0}%{}", pl.plate() * 100.0 * (*n).min(3) as f32, if pl.worn { "  [Á ÞÉR]" } else { "" }),
                    _ => String::new(),
                };
                format!("{:<28}{:>5}  {info}", count(i, n), format!("{:.1}", pl.heft(*i) * *n as f32).replace('.', ","))
            })
            .collect(),
        Mode::Craft if tab == MODS_TAB => pl
            .fittings()
            .into_iter()
            .map(|(i, m)| {
                let what = format!("{:<17}{:<17}", i.def().name, m.name());
                if pl.has(i, m) {
                    return format!("* {what}{}", m.text(&i.weapon().unwrap()));
                }
                let ok = m.needs().iter().all(|(i, n)| pl.bag.count(*i) >= *n);
                format!("{} {what}{:<25}{}", if ok { "+" } else { "-" }, m.text(&i.weapon().unwrap()), m.needs().iter().map(|(i, n)| format!("{} {}/{n}", i.def().name, pl.bag.count(*i))).collect::<Vec<_>>().join("  "))
            })
            .collect(),
        Mode::Craft | Mode::Cook => (tab == 0)
            .then(|| "TAKA ALLT DRASL Í SUNDUR".to_string())
            .into_iter()
            .chain(recipes(tab).map(|r| {
                let what = count(&r.makes.0, &pl.makes(r.makes));
                if let Some(p) = r.perk.filter(|p| pl.perk(*p) == 0) {
                    return format!("- {what:<30}KREFST: {} I", perks::def(p).name);
                }
                let ok = r.needs.iter().all(|(i, n)| pl.bag.count(*i) >= *n);
                format!("{} {what:<30}{}", if ok { "+" } else { "-" }, r.needs.iter().map(|(i, n)| format!("{} {}/{n}", i.def().name, pl.bag.count(*i))).collect::<Vec<_>>().join("  "))
            }))
            .collect(),
        Mode::Robots => {
            let parts = pl.plan.parts();
            let mut all: Vec<String> = (0..4)
                .map(|s| {
                    let (p, own) = (parts[s], pl.bot().is_some_and(|b| b.0.0[s] == pl.plan.0[s]));
                    let info = if own {
                        "[Á VÉLMENNINU]".into()
                    } else if p.rank > pl.perk(perks::Perk::Builder) {
                        format!("KREFST: {} {}", perks::def(perks::Perk::Builder).name, perks::roman(p.rank as usize))
                    } else {
                        p.needs.iter().map(|(i, n)| format!("{n} {}", i.def().name)).collect::<Vec<_>>().join("  ")
                    };
                    format!("{:<10}< {:<11}>  {info}", SLOTS[s].0, p.name)
                })
                .collect();
            let need = crate::robots::cost(pl.plan, pl.bot().map(|b| b.0));
            let ok = need.iter().all(|(i, n)| pl.bag.count(*i) >= *n);
            all.push(match pl.stops() {
                Some(s) => format!("- {s}"),
                None => format!("{} {}   {}", if ok { "+" } else { "-" }, if pl.bot().is_some() { "BREYTA" } else { "SMÍÐA" }, need.iter().map(|(i, n)| format!("{} {}/{n}", i.def().name, pl.bag.count(*i))).collect::<Vec<_>>().join("  ")),
            });
            all
        }
        Mode::Perks => BRANCHES[tab]
            .1
            .iter()
            .map(|d| {
                let (have, all) = (pl.perk(d.perk) as usize, d.levels.len());
                let mark = if have == all { "*" } else if pl.open(d) { "+" } else { "-" };
                format!("{mark} {:<16}{have}/{all}", d.name)
            })
            .collect(),
        // The tab says which side of the counter.
        Mode::Trade(_) => pl
            .wares(shop, tab == 1)
            .iter()
            .map(|(i, n)| {
                let (buy, get) = pl.price(*i);
                format!("{:<28}{:>5}{:>8} kr.", count(i, n), format!("{:.1}", pl.heft(*i)).replace('.', ","), if tab == 1 { get } else { buy })
            })
            .collect(),
        Mode::Corpse(_) => CORPSE.map(String::from).into(),
        Mode::Start => vec!["HALDA ÁFRAM".into(), "NÝR LEIKUR".into()],
        Mode::Talk(w, n) => line(w, n, talk.0, talk.1, &pl.marks, &pl.bag).1.iter().map(|x| x.0.to_string()).collect(),
        _ => vec![],
    }
}

/// Take one kind of junk apart, or all of it.
fn scrap(pl: &mut Player, only: Option<Item>, log: &mut Log, snd: &mut Sounds) {
    for (i, n) in &pl.bag.scrap(only, pl.thrift()).0 {
        log.say(format!("+{n} {}", i.def().name));
    }
    snd.play(Sound::Reload, 0.5);
}

/// Keys and clicks for whichever menu is open.
pub fn menus(g: &mut Game) {
    if g.mode == Mode::Intro {
        return;
    }
    if g.mode == Mode::Start && (g.input.just_pressed(Key::KeyE) || g.input.just_pressed(Key::Enter)) {
        match g.save.take() {
            Some(s) if g.cur == 0 => {
                g.save = Some(s.clone());
                crate::save::load(g, s);
            }
            _ => crate::intro::begin(g),
        }
        return;
    }
    if g.mode == Mode::Rest {
        return crate::rest::step(g);
    }
    if g.mode == Mode::Play && g.input.just_pressed(Key::KeyT) {
        return crate::rest::wait(g);
    }
    let me = g.pl.pos.xz() + crate::stories::drift(g);
    let Game { input: keys, mode, cur, tab, branch, bench, hold, pl, quest, machine, rig, log, snd, chunks, last_mode: last, map, city, dt, boxes, sell, t, npcs, .. } = g;
    if *mode != Mode::Start && keys.just_pressed(Key::Tab) || keys.just_pressed(Key::Escape) && !matches!(*mode, Mode::Play | Mode::Start) {
        *mode = if *mode == Mode::Play && pl.dead == 0.0 { Mode::Items } else { Mode::Play };
        *cur = 0;
        *last = *mode;
        return;
    }
    if keys.just_pressed(Key::KeyM) && matches!(*mode, Mode::Play | Mode::Items | Mode::Map | Mode::Perks | Mode::Quests) {
        *mode = if *mode == Mode::Map { Mode::Play } else { Mode::Map };
    }
    if keys.just_pressed(Key::KeyP) && matches!(*mode, Mode::Play | Mode::Items | Mode::Map | Mode::Perks | Mode::Quests) {
        *mode = if *mode == Mode::Perks { Mode::Play } else { Mode::Perks };
    }
    if keys.just_pressed(Key::KeyQ) {
        *mode = match *mode {
            Mode::Items => Mode::Map,
            Mode::Map => Mode::Perks,
            Mode::Perks => Mode::Quests,
            Mode::Quests => Mode::Items,
            m => m,
        };
    }
    // A menu opened this frame must not also react to the key that opened it.
    if *last != *mode {
        *last = *mode;
        *cur = 0;
        *map = MapView { at: me, zoom: map.zoom.max(1.0), ..*map };
        map.steer(keys, 0.0, city.all(), me);
        return;
    }
    if *mode == Mode::Map {
        map.steer(keys, *dt, city.all(), me);
        return;
    }
    if *mode == Mode::Play {
        return;
    }
    let tab = match *mode {
        Mode::Perks => branch,
        Mode::Craft => bench,
        Mode::Cook => &mut { FIRE },
        _ => tab,
    };
    let mut side = *sell as usize;
    let tab = if let Mode::Trade(_) = *mode { &mut side } else { tab };
    if matches!(*mode, Mode::Items | Mode::Perks | Mode::Craft | Mode::Trade(_)) {
        let all = match *mode {
            Mode::Perks => BRANCHES.len(),
            Mode::Craft => BENCH.len(),
            Mode::Trade(_) => 2,
            _ => SECTIONS.len(),
        };
        let step = [(Key::KeyD, 1), (Key::ArrowRight, 1), (Key::KeyA, all - 1), (Key::ArrowLeft, all - 1)].iter().filter(|(k, _)| keys.just_pressed(*k)).map(|k| k.1).sum::<usize>();
        if step > 0 {
            *tab = (*tab + step) % all;
            *cur = 0;
        }
    }
    if let Mode::Trade(_) = *mode {
        *sell = *tab == 1;
    }
    if *mode == Mode::Robots && *cur < 4 {
        let step = [(Key::KeyD, 1), (Key::ArrowRight, 1), (Key::KeyE, 1), (Key::KeyA, 2), (Key::ArrowLeft, 2)].iter().filter(|(k, _)| keys.just_pressed(*k)).map(|k| k.1).sum::<u8>();
        pl.plan.0[*cur] = (pl.plan.0[*cur] + step) % 3;
    }
    let n = rows(*mode, *tab, pl, (*quest, *machine), counter(*mode, boxes)).len();
    // Holding the key keeps the list moving.
    let mut go = |a: Key, b: Key| {
        if keys.just_pressed(a) || keys.just_pressed(b) {
            *hold = -0.35;
            return true;
        }
        if keys.pressed(a) || keys.pressed(b) {
            *hold += *dt;
        }
        let again = (keys.pressed(a) || keys.pressed(b)) && *hold > 0.0;
        *hold -= if again { 0.07 } else { 0.0 };
        again
    };
    let up = go(Key::ArrowUp, Key::KeyW) || keys.wheel > 0.0;
    let down = go(Key::ArrowDown, Key::KeyS) || keys.wheel < 0.0;
    if up {
        *cur = cur.saturating_sub(1);
    }
    if down {
        *cur += 1;
    }
    *cur = (*cur).min(n.saturating_sub(1));
    let ok = keys.just_pressed(Key::KeyE) || keys.just_pressed(Key::Enter);
    match *mode {
        Mode::Items if *tab == DISKS_TAB => {
            if ok && let Some(d) = pl.disks.iter().nth(*cur) {
                *mode = Mode::Disk(*d);
                *last = *mode;
                snd.play(Sound::Beep, 0.3);
            }
        }
        Mode::Items => {
            let Some(i) = pl.bag.0.keys().filter(|i| i.section() == *tab).nth(*cur).copied() else { return };
            if keys.just_pressed(Key::KeyX) && !matches!(i.def().usage, Use::Quest) {
                let n = pl.bag.count(i);
                let lone = pl.weapon == i;
                if !lone {
                    pl.bag.take(i, n);
                    pl.tidy();
                    log.say(format!("Hent: {}", i.def().name));
                }
            }
            if ok {
                match i.def().usage {
                    Use::Weapon(_) => {
                        pl.weapon = i;
                        pl.reload = 0.0;
                        pl.away = false;
                    }
                    Use::Aid(..) => {
                        let (h, r) = pl.dose(i);
                        pl.bag.take(i, 1);
                        pl.rads = (pl.rads + r).clamp(0.0, 1000.0);
                        pl.mend += h;
                        if r < 0.0 {
                            pl.needs.dry(log);
                        }
                        if h > 0.0 {
                            pl.limbs = [0.0; 3];
                            pl.needs.bind();
                        }
                        snd.play(Sound::Pick, 0.4);
                    }
                    Use::Food(..) => {
                        let (h, r) = pl.dose(i);
                        pl.bag.take(i, 1);
                        pl.meal = (pl.meal.0 + h, pl.meal.1 + r);
                        pl.needs.food = 0.0;
                        snd.play(Sound::Pick, 0.4);
                    }
                    Use::Drink(r) => {
                        pl.bag.take(i, 1);
                        pl.bag.add(Item::EmptyBottle, 1);
                        pl.drink(r);
                        snd.play(Sound::Pick, 0.4);
                    }
                    Use::Bandage if pl.needs.bind() => {
                        pl.bag.take(i, 1);
                        snd.play(Sound::Pick, 0.4);
                    }
                    Use::Antibiotic if pl.needs.infected => {
                        pl.bag.take(i, 1);
                        pl.needs.infected = false;
                        snd.play(Sound::Pick, 0.4);
                    }
                    Use::Drug(..) => {
                        pl.bag.take(i, 1);
                        pl.swallow(i, fastrand(*t), log);
                        snd.play(Sound::Pick, 0.4);
                    }
                    Use::Junk(_) if pl.perk(Perk::Scrapper) > 0 => scrap(pl, Some(i), log, snd),
                    _ if i == Item::ArmourPlate || i.wear().is_some() => {
                        pl.dress(i);
                        snd.play(Sound::Reload, 0.5);
                    }
                    _ => {}
                }
            }
        }
        Mode::Computer(n, Some((d, id))) if ok => {
            pl.disks.insert(d);
            chunks.taken.insert(id);
            log.say(format!("Disklingur: {}", DISKS[d].title));
            snd.play(Sound::Pick, 0.4);
            *mode = Mode::Computer(n, None);
            *last = *mode;
        }
        Mode::Disk(_) if ok => {
            *mode = Mode::Items;
            *last = Mode::Items;
        }
        Mode::Note(_) | Mode::Computer(..) if ok => {
            *mode = Mode::Play;
            *last = Mode::Play;
        }
        Mode::Craft if ok && *tab == MODS_TAB => {
            if let Some((i, m)) = pl.fittings().get(*cur).copied() && pl.fit(i, m) {
                log.say(format!("{}: {}", i.def().name, m.name()));
                snd.play(Sound::Reload, 0.5);
            }
        }
        Mode::Craft if ok && *tab == 0 && *cur == 0 => {
            scrap(pl, None, log, snd);
        }
        Mode::Perks if ok => {
            if pl.choose(&BRANCHES[*tab].1[*cur]) {
                snd.play(Sound::Beep, 0.3);
            }
        }
        Mode::Craft | Mode::Cook if ok => {
            let Some(r) = recipes(*tab).nth(*cur - (*tab == 0) as usize) else { return };
            if r.perk.is_none_or(|p| pl.perk(p) > 0) && r.needs.iter().all(|(i, n)| pl.bag.count(*i) >= *n) {
                for (i, n) in r.needs {
                    pl.bag.take(*i, *n);
                }
                pl.bag.add(r.makes.0, pl.makes(r.makes));
                log.say(format!("Búið til: {}", r.makes.0.def().name));
                snd.play(if *mode == Mode::Cook { Sound::Hiss } else { Sound::Reload }, 0.5);
            }
        }
        Mode::Robots if ok && *cur == 4 => {
            if pl.assemble() {
                // Built, or taken apart and put together again: either way it starts out whole.
                npcs.retain(|n| n.kind.bot().is_none() || matches!(n.kind, Kind::Robot(_)));
                log.say(format!("Tilbúið: {}", Who::Bot(pl.plan).name()));
                snd.play(Sound::Reload, 0.5);
            }
        }
        Mode::Trade(w) if ok || keys.just_pressed(Key::KeyR) => {
            let shop = boxes.entry(trade::till(w)).or_default();
            if let Some((i, n)) = pl.wares(shop, *sell).get(*cur).copied() {
                if pl.deal(shop, i, if ok { 1 } else { n }, *sell) > 0 {
                    snd.play(Sound::Pick, 0.4);
                }
            }
        }
        Mode::Corpse(id) if ok => feast(g, id),
        Mode::Talk(w, node) if ok => {
            let act = line(w, node, *quest, *machine, &pl.marks, &pl.bag).1[*cur].1;
            *mode = choose(act, w, quest, machine, rig, pl, log);
            *last = *mode;
            *cur = 0;
            if let Mode::Trade(w) = *mode {
                boxes.entry(trade::till(w)).or_insert_with(|| trade::stock(w));
                *sell = false;
            }
        }
        _ => {}
    }
}

/// How far to the right of straight ahead something is, radians.
fn off(pl: &Player, p: Vec2) -> f32 {
    let d = p - pl.pos.xz();
    (d.x.atan2(-d.y) + pl.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
/// One line of compass: heading letters, plus a marker for the quest and found places.
fn compass(pl: &Player, city: &City, found: &BTreeSet<String>, quests: &[(String, &str)]) -> String {
    const N: i32 = 33;
    let mut s = vec!['-'; N as usize];
    let mut put = |ang: f32, c: char| {
        // ang: clockwise from north. yaw is counter-clockwise from north.
        let d = (ang + pl.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let k = (d / 1.7 * N as f32 / 2.0).round() as i32 + N / 2;
        if (0..N).contains(&k) {
            s[k as usize] = c;
        }
    };
    let q = std::f32::consts::FRAC_PI_2;
    for k in 0..8 {
        put(k as f32 * q / 2.0, '|');
    }
    let bearing = |p: Vec2| {
        let d = p - pl.pos.xz();
        d.x.atan2(-d.y)
    };
    for n in found {
        if v(&city.places[n]).distance(pl.pos.xz()) < 350.0 {
            put(bearing(city.place(n)), 'o');
        }
    }
    for (k, c) in ['N', 'A', 'S', 'V'].into_iter().enumerate() {
        put(k as f32 * q, c);
    }
    if let Some(h) = pl.horse.filter(|_| !pl.riding) {
        put(bearing(h.pos.xz()), 'H');
    }
    for (_, n) in quests {
        put(bearing(city.place(n)), '!');
    }
    format!("[{}]", s.into_iter().collect::<String>())
}

/// Everything on the glass. Returns triangles for the renderer.
pub fn draw(g: &mut Game, atlas: &mut Atlas, w: u32, h: u32, fov: f32) -> Vec<UiVert> {
    // Everything grows and shrinks with the window.
    let k = (h as f32 / 760.0).min(w as f32 / 1060.0);
    let mut u = Ui { a: atlas, v: vec![], k, w: w as f32 / k, h: h as f32 / k };
    match g.mode {
        Mode::Play => hud(g, &mut u),
        Mode::Talk(w, n) => {
            hud(g, &mut u);
            talk(g, &mut u, w, n);
        }
        Mode::Corpse(id) => {
            hud(g, &mut u);
            choice(g, &mut u, id);
        }
        Mode::Items | Mode::Map | Mode::Perks | Mode::Quests | Mode::Computer(..) => {}
        Mode::Intro => {
            let (dark, words) = crate::intro::curtain(g.film.t);
            let (w, h) = (u.w, u.h);
            u.rect(0.0, 0.0, w, h, [0, 0, 0, (dark * 255.0) as u8]);
            u.text(w / 2.0, h * 0.44, 24.0, 0.5, words);
            if g.film.t < 6.0 {
                u.text(w - 40.0, h - 50.0, 18.0, 1.0, "BIL: sleppa");
            }
        }
        Mode::Rest => rest(g, &mut u),
        m => panel(g, &mut u, m),
    }
    let mut all = u.v;
    if g.desk.up > 0.0 {
        all.extend(on_computer(g, atlas, Vec2::new(w as f32, h as f32), fov));
    }
    if g.pad.up > 0.0 {
        all.extend(on_handheld(g, atlas, Vec2::new(w as f32, h as f32), fov));
    }
    all
}
/// The open page, laid on the screen of the thing in your hands.
fn on_handheld(g: &mut Game, atlas: &mut Atlas, win: Vec2, fov: f32) -> Vec<UiVert> {
    let aspect = win.x / win.y;
    let w = 1080.0;
    let mut u = Ui { a: atlas, v: vec![], k: Handheld::width(fov, aspect) * win.y / w, w, h: w * SCREEN.y / SCREEN.x };
    if g.mode != Mode::Play {
        g.holo.show(chosen(g).map(|i| i.def().model));
    }
    panel(g, &mut u, g.pad.page);
    onto(u, g.pad.place(fov, aspect), SCREEN, win, fov, g.pad.up == 1.0)
}
/// A page on the screen of the computer you sit at.
fn on_computer(g: &Game, atlas: &mut Atlas, win: Vec2, fov: f32) -> Vec<UiVert> {
    let (mid, half) = crate::computers::SCREEN;
    let (eye, turn) = g.desk.view(g.pl.eye(), g.pl.turn(), fov, win.x / win.y);
    let m = Mat4::from_rotation_translation(turn, eye).inverse() * g.desk.place() * Mat4::from_translation(mid);
    // At first it may still be beside or behind you.
    if m.transform_point3(Vec3::ZERO).z > -half.x - 0.05 {
        return vec![];
    }
    let w = 900.0;
    let k = half.x / ((fov / 2.0).tan() * crate::computers::Desk::reach(fov, win.x / win.y)) * win.y / w;
    let mut u = Ui { a: atlas, v: vec![], k, w, h: w * half.y / half.x };
    panel(g, &mut u, g.desk.page);
    onto(u, m, half, win, fov, g.desk.up == 1.0)
}
/// Lay what is drawn on a screen of this half-size, given where it is from the eye.
fn onto(mut u: Ui, place: Mat4, half: Vec2, win: Vec2, fov: f32, still: bool) -> Vec<UiVert> {
    let size = Vec2::new(u.w, u.h) * u.k;
    let m = Mat4::perspective_infinite_reverse_rh(fov, win.x / win.y, 0.05) * place;
    let at = |p: Vec2| (m.project_point3(((p / size * 2.0 - 1.0) * Vec2::new(half.x, -half.y)).extend(0.0)).xy() * Vec2::new(0.5, -0.5) + 0.5) * win;
    // Held still, letters fall on whole pixels.
    let nudge = if still { at(Vec2::ZERO).round() - at(Vec2::ZERO) } else { Vec2::ZERO };
    u.v.iter_mut().for_each(|v| v.pos = (at(v.pos.into()) + nudge).to_array());
    u.v
}

/// The item the open list points at.
fn chosen(g: &Game) -> Option<Item> {
    match g.pad.page {
        Mode::Items => g.pl.bag.0.keys().filter(|i| i.section() == g.tab).nth(g.cur).copied(),
        _ => None,
    }
}
/// An item turning in green light.
#[derive(Default)]
pub struct Holo {
    name: &'static str,
    /// Corners of triangles: place, from the middle and at most 1 away, and the way it faces.
    /// First those with one side, then from `open` on those with two.
    mesh: Vec<(Vec3, Vec3)>,
    open: usize,
}
impl Holo {
    fn show(&mut self, name: Option<&'static str>) {
        let name = name.unwrap_or("");
        if name == self.name {
            return;
        }
        *self = Holo { name, ..default() };
        if name.is_empty() {
            return;
        }
        for m in crate::models::build(name, 2.2) {
            self.open = self.mesh.len();
            self.mesh.extend(m.geo.idx.iter().map(|i| m.geo.v[*i as usize]).map(|v| (Vec3::from(v.pos), Vec3::new(v.nor[0] as f32, v.nor[1] as f32, v.nor[2] as f32) / 127.0)));
        }
        let (lo, hi) = self.mesh.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), v| (l.min(v.0), h.max(v.0)));
        let far = self.mesh.iter().map(|v| v.0.distance((lo + hi) / 2.0)).fold(1e-6, f32::max);
        self.mesh.iter_mut().for_each(|v| v.0 = (v.0 - (lo + hi) / 2.0) / far);
    }
    fn draw(&self, u: &mut Ui, mid: Vec2, r: f32, t: f32) {
        let q = Quat::from_rotation_x(0.4) * Quat::from_rotation_y(t * 0.8);
        let light = Vec3::new(-0.4, 0.7, 0.6).normalize();
        for (i, t) in self.mesh.chunks_exact(3).enumerate() {
            let p = [0, 1, 2].map(|k| q * t[k].0);
            if i * 3 < self.open && (p[1] - p[0]).cross(p[2] - p[0]).z < 0.0 {
                continue;
            }
            for k in 0..3 {
                let n = q * t[k].1;
                // Clear where it faces you, bright at the rims.
                let a = 0.1 + 0.35 * n.dot(light).max(0.0) + 0.5 * (1.0 - n.z.abs()).powi(2);
                let at = mid + Vec2::new(p[k].x, -p[k].y) * r / (1.0 - 0.15 * p[k].z);
                u.v.push(UiVert { pos: (at * u.k).to_array(), uv: [0.0; 2], col: [GREEN[0], GREEN[1], GREEN[2], (a * 255.0) as u8], kind: 0 });
            }
        }
        // The gaps between the lines it is drawn with.
        for i in 0..(r * 2.4 / 4.0) as i32 {
            u.rect(mid.x - r * 1.2, mid.y - r * 1.2 + i as f32 * 4.0, r * 2.4, 1.5, [0, 8, 4, 150]);
        }
    }
}

fn hud(g: &Game, u: &mut Ui) {
    let pl = &g.pl;
    let (w, h) = (u.w, u.h);
    if g.hurt.1 > 0.0 {
        u.rect(0.0, 0.0, w, h, [150, 0, 0, (g.hurt.1 * 255.0) as u8]);
    }
    for (x, v) in [(40.0, pl.hp / pl.whole() * 100.0), (w - 290.0, pl.ap)] {
        u.rect(x, h - 50.0, 250.0, 13.0, DIM);
        u.rect(x + 2.0, h - 48.0, 246.0 * v.clamp(0.0, 100.0) / 100.0, 9.0, GREEN);
    }
    let goals = goals(g.quest, g.machine, &pl.marks, &pl.bag);
    let gain = if pl.meal.0 > 0.0 { DIGEST } else { 0.0 } + if pl.mend > 0.0 { MEND } else { 0.0 };
    let fed = if gain > 0.0 { format!(" +{gain:.0}/s") } else { String::new() };
    let rate = if pl.rad_rate > 0.05 { format!("  +{:.1}/s", pl.rad_rate).replace('.', ",") } else { String::new() };
    u.text(40.0, h - 78.0, 20.0, 0.0, &format!("LÍF {:.0}/{:.0}{fed}   RAD {:.0}{rate}", pl.hp.max(0.0), pl.max_hp(), pl.rads));
    // No compass with a cracked head.
    let clear = !pl.lame(body::Limb::Head);
    if clear {
        u.text(40.0, h - 104.0, 20.0, 0.0, &compass(pl, &g.city, &g.found, &goals));
    }
    u.text(40.0, h - 130.0, 20.0, 0.0, &pl.state());
    // Enemies nearby, in red along the compass, for those who have learnt to look.
    let cell = u.cell(20.0);
    for n in g.npcs.iter().filter(|n| clear && pl.perk(Perk::Watch) > 0 && n.hp > 0.0 && n.act != crate::npc::Act::Sleep && n.foe() && n.pos.distance(pl.pos) < 50.0) {
        let d = off(pl, n.pos.xz()) / 1.7;
        if d.abs() < 1.0 {
            u.rect(40.0 + cell * (17.5 + d * 16.5) - 3.5, h - 97.0, 7.0, 7.0, RED);
        }
    }
    // Where the last blows came from, on a ring round the crosshair.
    for (p, left) in &pl.hits {
        let a = off(pl, *p);
        for i in -4..4 {
            let at = |i: i32, r: f32| Vec2::new(w, h) / 2.0 + Vec2::new((a + i as f32 * 0.07).sin(), -(a + i as f32 * 0.07).cos()) * r;
            let thick = |i: i32| 18.0 - 3.5 * i.abs() as f32;
            u.shape([at(i, 150.0), at(i + 1, 150.0), at(i + 1, 150.0 + thick(i + 1)), at(i, 150.0 + thick(i))], [255, 40, 30, (left.min(1.0) * 220.0) as u8]);
        }
    }
    let ammo = match pl.weapon.weapon().filter(|_| !pl.away).and_then(|w| w.ammo) {
        Some(_) if pl.reload > 0.0 => "HLEÐ BYSSU".into(),
        Some(a) => format!("{} / {}", pl.clip.get(&pl.weapon).copied().unwrap_or(0), pl.bag.count(a)),
        None => String::new(),
    };
    u.text(w - 40.0, h - 84.0, 26.0, 1.0, &ammo);
    if pl.bag.count(Item::Grenade) > 0 {
        u.text(w - 40.0, h - 110.0, 20.0, 1.0, &format!("HANDSPRENGJUR {}", pl.bag.count(Item::Grenade)));
    }
    let n = (520.0 / u.cell(20.0)) as usize;
    let log = g.log.0.iter().map(|l| wrap(&l.0, n)).collect::<Vec<_>>().join("\n");
    u.text(40.0, 32.0, 20.0, 0.0, &log);
    u.text(w - 40.0, 32.0, 19.0, 1.0, &goals.iter().map(|g| &*g.0).collect::<Vec<_>>().join("\n"));
    let free = g.mode == Mode::Play;
    match g.target.loot.and_then(|id| g.boxes.get(&id)) {
        Some(b) => loot(g, u, b),
        None if !free => {}
        None => _ = u.text(w / 2.0, h * 0.58, 23.0, 0.5, &g.target.prompt),
    }
    if pl.dead > 0.0 {
        u.text(w / 2.0, h * 0.42, 40.0, 0.5, "DAUÐINN SÓTTI ÞIG");
    } else if free {
        u.rect(w / 2.0 - 2.5, h / 2.0 - 2.5, 5.0, 5.0, GREEN);
        if let Some((hp, all)) = g.target.health {
            u.text(w / 2.0, 60.0, 23.0, 0.5, &format!("LÍF {:.0}/{all:.0}", hp.ceil()));
        }
        if pl.sneak {
            let seen = g.npcs.iter().any(|n| n.hp > 0.0 && n.alert > 0.0 && n.foe() && !pl.friends(n.kind));
            u.text(w / 2.0, 32.0, 23.0, 0.5, if seen { "[SÉST]" } else { "[Í FELUM]" });
        }
    }
    let glare = g.rig.glare() * (1.0 - pl.pos.xz().distance(g.sites.machine) / 120.0).max(0.0);
    u.rect(0.0, 0.0, w, h, [235, 245, 255, (glare * 255.0) as u8]);
    // Eyelids.
    let shut = pl.shut();
    if shut > 0.0 {
        u.rect(0.0, 0.0, w, h / 2.0 * shut + 1.0, [0, 0, 0, 255]);
        u.rect(0.0, h - h / 2.0 * shut - 1.0, w, h / 2.0 * shut + 2.0, [0, 0, 0, 255]);
    }
}

/// What someone says and what you can answer, under what you see of them. The game goes on meanwhile.
fn talk(g: &Game, u: &mut Ui, who: Who, node: u32) {
    let (w, size) = (780.0, 21.0);
    let line_h = size * 1.2;
    let n = ((w - 36.0) / u.cell(size)) as usize;
    let (says, _) = line(who, node, g.quest, g.machine, &g.pl.marks, &g.pl.bag);
    let says = wrap(says, n);
    let answers = rows(g.mode, 0, &g.pl, (g.quest, g.machine), &NOTHING);
    let h = 74.0 + (says.lines().count() + answers.len()) as f32 * line_h;
    let (x, y) = ((u.w - w) / 2.0, u.h - 122.0 - h);
    u.rect(x, y, w, h, [0, 8, 4, 205]);
    u.text(x + 18.0, y + 9.0, size, 0.0, &who.name().to_uppercase());
    u.rect(x, y + 40.0, w, 2.0, GREEN);
    let mut y = y + 50.0;
    y += u.text(x + 18.0, y, size, 0.0, &says) + 10.0;
    for (i, a) in answers.iter().enumerate() {
        if i == g.cur {
            u.rect(x, y - 1.0, w, line_h, DIM);
        }
        y += u.text(x + 18.0, y, size, 0.0, a);
    }
}

/// The time, and how many hours to let go by or how many are left.
fn rest(g: &Game, u: &mut Ui) {
    let (r, w, h) = (&g.rest, 480.0, 178.0);
    let (x, y) = ((u.w - w) / 2.0, (u.h - h) / 2.0);
    let mid = u.w / 2.0;
    u.rect(x, y, w, h, [0, 8, 4, 205]);
    let m = (g.sky.hour * 60.0) as u32;
    u.text(mid, y + 12.0, 26.0, 0.5, &format!("KL. {:02}:{:02}", m / 60, m % 60));
    let run = r.left > 0.0;
    let n = if run { r.left.ceil() as u32 } else { r.hours };
    u.text(mid, y + 58.0, 23.0, 0.5, &format!("{} {n} KLST.{}", if run { "EFTIR:" } else if r.bed.is_some() { "SOFA Í" } else { "BÍÐA Í" }, if r.rough() { format!("  (FULLUR SVEFN {:.0})", body::MATTRESS) } else { String::new() }));
    let share = if run { r.left } else { r.hours as f32 } / crate::rest::MOST as f32;
    u.rect(x + 30.0, y + 98.0, w - 60.0, 13.0, DIM);
    u.rect(x + 32.0, y + 100.0, (w - 64.0) * share, 9.0, GREEN);
    let help = if run { "TAB: hætta" } else if r.bed.is_some() { "A/D eða hjól: velja   E: sofa   TAB: hætta við" } else { "A/D eða hjól: velja   E: bíða   TAB: hætta við" };
    u.text(mid, y + 138.0, 18.0, 0.5, help);
}

/// The little menu over a body.
fn choice(g: &Game, u: &mut Ui, id: u64) {
    let (w, size) = (330.0, 21.0);
    let line = size * 1.2;
    let (x, y) = ((u.w - w) / 2.0, u.h / 2.0 + 20.0);
    u.rect(x, y, w, 56.0 + 2.0 * line, [0, 8, 4, 205]);
    let name = g.npcs.iter().find(|n| n.id == id).map_or("", |n| n.kind.name());
    u.text(x + 14.0, y + 8.0, size, 0.0, &name.to_uppercase());
    u.rect(x, y + 38.0, w, 2.0, GREEN);
    for (i, s) in CORPSE.iter().enumerate() {
        let y = y + 46.0 + i as f32 * line;
        if i == g.cur {
            u.rect(x, y - 1.0, w, line, DIM);
        }
        u.text(x + 14.0, y, size, 0.0, s);
    }
}

/// What is in the container or body you look at, beside the crosshair. The game goes on meanwhile.
fn loot(g: &Game, u: &mut Ui, b: &Bag) {
    const SHOW: usize = 6;
    let (x, y, w, size) = (u.w / 2.0 + 70.0, u.h / 2.0 + 20.0, 330.0, 20.0);
    let line = size * 1.2;
    let n = ((w - 28.0) / u.cell(size)) as usize;
    let parts = match b.0.keys().nth(g.cur).map(|i| i.def().usage) {
        Some(Use::Junk(p)) => wrap(&format!("VERÐUR AÐ {}", p.iter().map(|(i, n)| format!("{} {}", n + g.pl.thrift(), i.def().name)).collect::<Vec<_>>().join(", ")), n),
        _ => String::new(),
    };
    let rows = b.0.len().clamp(1, SHOW) as f32;
    let foot = if b.0.is_empty() { 0.0 } else { 1.0 + if parts.is_empty() { 0 } else { parts.lines().count() } as f32 };
    u.rect(x, y, w, 58.0 + (rows + foot) * line, [0, 8, 4, 190]);
    u.text(x + 14.0, y + 8.0, size, 0.0, &g.target.prompt.to_uppercase());
    u.rect(x, y + 38.0, w, 2.0, GREEN);
    let y = y + 46.0;
    if b.0.is_empty() {
        u.text(x + 14.0, y, size, 0.0, "Tómt.");
        return;
    }
    let from = g.cur.saturating_sub(SHOW - 1);
    for (k, (i, n)) in b.0.iter().skip(from).take(SHOW).enumerate() {
        if from + k == g.cur {
            u.rect(x, y + k as f32 * line - 1.0, w, line, DIM);
        }
        u.text(x + 14.0, y + k as f32 * line, size, 0.0, &count(i, n));
    }
    let y = y + rows * line + 4.0;
    let used = if parts.is_empty() { 0.0 } else { u.text(x + 14.0, y, size, 0.0, &parts) };
    u.text(x + 14.0, y + used, size, 0.0, "E: taka   R: taka allt");
}

fn panel(g: &Game, u: &mut Ui, mode: Mode) {
    let pl = &g.pl;
    let (sw, sh) = (u.w, u.h);
    u.rect(0.0, 0.0, sw, sh, [0, 8, 4, 255]);
    if mode == Mode::Map {
        map_page(g, u);
    }
    // A frame round nearly the whole screen, with a bar above and below.
    let (x, y, w, h) = (14.0, 14.0, sw - 28.0, sh - 28.0);
    let (head, foot) = (54.0, 44.0);
    if mode == Mode::Map {
        // Hide the map outside it.
        u.rect(0.0, 0.0, sw, y + head, [0, 8, 4, 255]);
        u.rect(0.0, y + h - foot, sw, foot + y, [0, 8, 4, 255]);
        u.rect(0.0, 0.0, x, sh, [0, 8, 4, 255]);
        u.rect(x + w, 0.0, x, sh, [0, 8, 4, 255]);
    }
    for (a, b, c, d) in [(x, y, w, 2.0), (x, y + h - 2.0, w, 2.0), (x, y, 2.0, h), (x + w - 2.0, y, 2.0, h), (x, y + head, w, 2.0), (x, y + h - foot, w, 2.0)] {
        u.rect(a, b, c, d, GREEN);
    }
    let (x, w) = (x + 26.0, w - 52.0);
    let title = match mode {
        Mode::Items => "[HLUTIR]  KORT   HÆFILEIKAR   VERKEFNI".into(),
        Mode::Map if crate::stories::drift(g).length() > 5.0 => " HLUTIR  [KORT]  HÆFILEIKAR  VERKEFNI   GULT: þú   SEGULTRUFLUN".into(),
        Mode::Map => " HLUTIR  [KORT]  HÆFILEIKAR  VERKEFNI   GULT: þú   RAUTT: markmið".into(),
        Mode::Perks => " HLUTIR   KORT  [HÆFILEIKAR]  VERKEFNI".into(),
        Mode::Quests => " HLUTIR   KORT   HÆFILEIKAR  [VERKEFNI]".into(),
        Mode::Craft => format!("VINNUBEKKUR   {}", tabs(&BENCH, g.bench)),
        Mode::Cook => "VARÐELDUR".into(),
        Mode::Robots => "VÉLMENNABEKKUR".into(),
        Mode::Trade(w) => format!("{}   ÞÚ: {} kr.   {}: {} kr.   ÞYNGD {:.0}/{:.0}", tabs(&["KAUPA", "SELJA"], g.sell as usize), pl.bag.count(Item::Krona), w.name().split([' ', ',']).next().unwrap().to_uppercase(), counter(mode, &g.boxes).count(Item::Krona), pl.load(), pl.carry()),
        Mode::Note(n) => NOTES[n].title.into(),
        Mode::Computer(n, _) => format!("TÖLVA: {}", PAGES[n].title),
        Mode::Disk(n) => format!("DISKLINGUR: {}", DISKS[n].title),
        Mode::Start => "REYKJAVÍK NUCLEAR".into(),
        Mode::Play | Mode::Talk(..) | Mode::Corpse(_) | Mode::Intro | Mode::Rest => String::new(),
    };
    u.text(x, y + 14.0, 26.0, 0.0, &title);
    let help = match mode {
        Mode::Items => "W/S eða hjól: velja   A/D: flokkur   E: nota   X: henda   Q: kort   TAB: loka",
        Mode::Perks => "W/S eða hjól: velja   A/D: flokkur   E: læra   Q: verkefni   TAB: loka",
        Mode::Quests => "Q: hlutir   TAB: loka",
        Mode::Map => "Draga eða WASD: færa   Hjól: stækka   BIL: finna mig   Q: hæfileikar   TAB: loka",
        Mode::Craft => "W/S eða hjól: velja   A/D: flokkur   E: búa til   TAB: loka",
        Mode::Cook => "W/S eða hjól: velja   E: elda   TAB: loka",
        Mode::Robots => "W/S eða hjól: velja   A/D: skipta um hlut   E: smíða   TAB: loka",
        Mode::Trade(_) => "W/S eða hjól: velja   A/D: kaupa eða selja   E: eitt   R: allt   TAB: loka",
        Mode::Note(_) => "E: leggja frá sér",
        Mode::Computer(_, Some(_)) => "E: taka disklinginn   TAB: loka",
        Mode::Computer(..) => "E: loka",
        Mode::Disk(_) => "E: til baka   TAB: loka",
        Mode::Start => "W/S eða hjól: velja   E: byrja",
        Mode::Play | Mode::Talk(..) | Mode::Intro => "",
        Mode::Corpse(_) | Mode::Rest => "",
    };
    u.text(x, y + h - 32.0, 18.0, 0.0, help);
    if mode == Mode::Map {
        return;
    }
    let top = y + head + 20.0;
    let size = 24.0;
    // The chosen item, and what it breaks down into, in a column of its own.
    let side = match mode {
        Mode::Items => 300.0,
        Mode::Perks => 540.0,
        _ => 0.0,
    };
    if mode == Mode::Items && let Some(i) = chosen(g) {
        let sx = x + w - side + 14.0;
        u.rect(sx - 20.0, y + head, 2.0, h - head - foot, DIM);
        g.holo.draw(u, Vec2::new(sx + side / 2.0 - 10.0, top + 140.0), 125.0, g.t);
        if let Use::Junk(parts) = i.def().usage {
            let t = format!("VERÐUR AÐ\n{}", parts.iter().map(|(i, n)| format!("  {} {}", n + pl.thrift(), i.def().name)).collect::<Vec<_>>().join("\n"));
            u.text(sx, top + 300.0, size, 0.0, &t);
        }
    }
    if mode == Mode::Perks {
        let d = &BRANCHES[g.branch].1[g.cur.min(BRANCHES[g.branch].1.len() - 1)];
        let sx = x + w - side + 14.0;
        u.rect(sx - 20.0, top + 50.0, 2.0, y + h - foot - top - 50.0, DIM);
        let mut t = d.name.to_uppercase() + "\n";
        for (i, s) in d.levels.iter().enumerate() {
            t += &format!("\n{}{}\n{s}\n", perks::roman(i + 1), if i < pl.perk(d.perk) as usize { "  [LÆRT]" } else { "" });
        }
        if !d.needs.is_empty() {
            t += "\nKREFST";
            for (p, n) in d.needs {
                t += &format!("\n{} {} {}", if pl.perk(*p) >= *n { "+" } else { "-" }, perks::def(*p).name, perks::roman(*n as usize));
            }
        }
        let n = ((side - 14.0) / u.cell(size)) as usize;
        u.text(sx, top + 58.0, size, 0.0, &wrap(&t, n));
    }
    let show = ((h - head - foot - 30.0) / (size * 1.2)) as usize - if matches!(mode, Mode::Items | Mode::Perks) { 3 } else { 0 };
    let n = ((w - if mode == Mode::Items { side } else { 0.0 }) / u.cell(size)) as usize;
    let tab = match mode {
        Mode::Perks => g.branch,
        Mode::Craft => g.bench,
        Mode::Cook => FIRE,
        Mode::Trade(_) => g.sell as usize,
        _ => g.tab,
    };
    let list = rows(mode, tab, pl, (g.quest, g.machine), counter(mode, &g.boxes));
    let from = g.cur.saturating_sub(show - 4).min(list.len().saturating_sub(show));
    let list = list.iter().enumerate().skip(from).take(show).map(|(i, r)| format!("{} {r}", if i == g.cur { ">" } else { " " })).collect::<Vec<_>>().join("\n");
    let body = match mode {
        Mode::Items => {
            let mut stats = format!("ÞYNGD {:.0}/{:.0}  LÍF {:.0}/{:.0}  RAD {:.0}", pl.load(), pl.carry(), pl.hp, pl.max_hp(), pl.rads);
            if pl.armour() > 0.0 {
                stats += &format!("  VÖRN {:.0} %", pl.armour() * 100.0);
            }
            format!("{}\n {stats}\n\n{}", tabs(&SECTIONS, g.tab), if list.is_empty() { "  Ekkert." } else { &list })
        }
        Mode::Perks => {
            let (n, into, long) = perks::level(pl.xp);
            format!("{}\n STIG {n}  REYNSLA {into}/{long}  ÓNOTAÐ {}\n\n{list}", tabs(&BRANCHES.map(|b| b.0), g.branch), pl.points())
        }
        Mode::Robots => {
            let s = pl.plan.stats();
            let info = if g.cur < 4 { pl.plan.parts()[g.cur].info } else { "" };
            format!("{list}\n\n  LÍF {:.0}   SKAÐI {:.0}   HRAÐI {} m/s   SJÓN {:.0} m\n\n  {info}", s.hp, s.damage * crate::friends::FORCE, format!("{:.1}", s.speed).replace('.', ","), s.sight)
        }
        Mode::Quests => crate::quest::journal(g.quest, g.machine, &pl.marks, &pl.bag),
        Mode::Note(n) => NOTES[n].body.into(),
        Mode::Computer(n, d) => PAGES[n].body.to_string() + &d.map_or(String::new(), |d| format!("\n\n> DISKLINGUR Í DRIFINU: {}", DISKS[d.0].title)),
        Mode::Disk(n) => DISKS[n].body.into(),
        _ => list,
    };
    u.text(x, top, size, 0.0, &wrap(&body, n));
}

/// Names of sections in a row, the open one in brackets.
fn tabs(all: &[&str], open: usize) -> String {
    all.iter().enumerate().map(|(i, s)| if i == open { format!("[{s}]") } else { format!(" {s} ") }).collect::<Vec<_>>().join("  ")
}

fn map_page(g: &Game, u: &mut Ui) {
    let (m, all) = (g.map, g.city.all());
    let mid = Vec2::new(u.w, u.h) / 2.0;
    let k = u.h / m.span(all);
    let at = |p: Vec2| mid + (p - m.at) * k;
    let (a, b) = (at(all.lo) * u.k, at(all.hi) * u.k);
    u.quad(a.x, a.y, b.x - a.x, b.y - a.y, [0.0, 0.0, 1.0, 1.0], GREEN, 2);
    for n in &g.found {
        let p = at(g.city.place(n));
        u.rect(p.x - 4.0, p.y - 4.0, 8.0, 8.0, GREEN);
        u.text(p.x + 9.0, p.y - 10.0, 18.0, 0.0, n);
    }
    if g.pl.perk(Perk::Explorer) > 0 {
        // Dim and nameless until you have been there. The third stays a secret.
        for (_, q) in g.city.places.iter().filter(|(n, _)| !g.found.contains(*n) && *n != crate::stories::THIRD) {
            let p = at(v(q));
            u.rect(p.x - 4.0, p.y - 4.0, 8.0, 8.0, [26, 255, 128, 130]);
        }
    }
    for (_, n) in goals(g.quest, g.machine, &g.pl.marks, &g.pl.bag) {
        let p = at(g.city.place(n));
        u.rect(p.x - 6.0, p.y - 6.0, 12.0, 12.0, [255, 77, 51, 255]);
    }
    // You, and a few dots the way you face.
    let p = at(g.pl.pos.xz() + crate::stories::drift(g));
    u.rect(p.x - 6.0, p.y - 6.0, 12.0, 12.0, [255, 204, 51, 255]);
    for i in 1..4 {
        let q = p - Vec2::new(g.pl.yaw.sin(), g.pl.yaw.cos()) * (6.0 + 6.0 * i as f32);
        u.rect(q.x - 2.0, q.y - 2.0, 4.0, 4.0, [255, 204, 51, 255]);
    }
    let p = mid + m.pointer * u.h;
    u.rect(p.x - 9.0, p.y - 1.0, 18.0, 2.0, GREEN);
    u.rect(p.x - 1.0, p.y - 9.0, 2.0, 18.0, GREEN);
}
