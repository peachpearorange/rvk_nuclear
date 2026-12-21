//! Fallout-style green terminal HUD, handheld menu (items, map), looting, crafting and dialogue.
use crate::Game;
use crate::blast::Blast;
use crate::city::*;
use crate::gfx::Pixels;
use crate::input::Key;
use crate::items::*;
use crate::notes::NOTES;
use crate::player::*;
use crate::prelude::*;
use crate::quest::*;
use crate::sound::*;
use crate::world::*;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use std::collections::{BTreeSet, HashMap};

const GREEN: [u8; 4] = [26, 255, 128, 255];
const DIM: [u8; 4] = [26, 255, 128, 64];
const MAP_H: f32 = 560.0;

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

/// Collects this frame's rectangles and letters. Positions are in points; `k` pixels make one.
struct Ui<'a> {
    a: &'a mut Atlas,
    v: Vec<UiVert>,
    k: f32,
    w: f32,
    h: f32,
}
impl Ui<'_> {
    fn quad(&mut self, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], col: [u8; 4], kind: u32) {
        let c = |i: f32, j: f32| UiVert { pos: [x + w * i, y + h * j], uv: [uv[0] + (uv[2] - uv[0]) * i, uv[1] + (uv[3] - uv[1]) * j], col, kind };
        self.v.extend([c(0.0, 0.0), c(0.0, 1.0), c(1.0, 0.0), c(1.0, 0.0), c(0.0, 1.0), c(1.0, 1.0)]);
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: [u8; 4]) {
        let k = self.k;
        self.quad((x * k).round(), (y * k).round(), (w * k).round(), (h * k).round(), [0.0; 4], col, 0);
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
                    self.quad(gx, gy, l.w, l.h, [l.x / s, l.y / s, (l.x + l.w) / s, (l.y + l.h) / s], GREEN, 1);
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
    let (h, half) = (900u32, Vec2::from(city.half));
    let w = (h as f32 * half.x / half.y) as u32;
    let mut d = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = Vec2::new((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32) * 2.0 * half - half;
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

/// Notice named places, and put the quest item out once someone has asked for it.
pub fn discover(g: &mut Game) {
    for (n, p) in &g.city.places {
        if v(p).distance(g.pl.pos.xz()) < 55.0 && !g.found.contains(n) {
            g.found.insert(n.clone());
            g.log.say(format!("DISCOVERED: {}", n.to_uppercase()));
        }
    }
    if g.quest == Quest::GetController && !g.placed {
        g.placed = true;
        g.chunks.add_quest_item(&g.city);
    }
}

/// Rows of the open list.
fn rows(mode: Mode, pl: &Player, boxes: &HashMap<u64, Bag>, quest: Quest) -> Vec<String> {
    let count = |i: &Item, n: &u32| if *n > 1 { format!("{} ({n})", i.def().name) } else { i.def().name.to_string() };
    match mode {
        Mode::Items => pl
            .bag
            .0
            .iter()
            .map(|(i, n)| {
                let d = i.def();
                let info = match d.usage {
                    Use::Weapon(w) => format!("DMG {:.0}{}", w.damage, if pl.weapon == *i { "  [EQUIPPED]" } else { "" }),
                    Use::Aid(h, r) if r < 0.0 => format!("{r:.0} RADS{}", if h > 0.0 { format!("  +{h:.0} HP") } else { String::new() }),
                    Use::Aid(h, r) => format!("+{h:.0} HP{}", if r > 0.0 { format!("  +{r:.0} RADS") } else { String::new() }),
                    Use::Junk(p) => p.iter().map(|(i, n)| format!("{} {n}", i.def().name)).collect::<Vec<_>>().join(", "),
                    _ if *i == Item::ArmourPlate => "-12% damage taken (up to 3)".into(),
                    _ => String::new(),
                };
                format!("{:<30}{:>6.1}  {info}", count(i, n), d.weight * *n as f32)
            })
            .collect(),
        Mode::Loot(id) => boxes.get(&id).map(|b| b.0.iter().map(|(i, n)| count(i, n)).collect()).unwrap_or_default(),
        Mode::Craft => std::iter::once("BREAK DOWN ALL JUNK".to_string())
            .chain(RECIPES.iter().map(|r| {
                let ok = r.needs.iter().all(|(i, n)| pl.bag.count(*i) >= *n);
                format!("{} {:<30}{}", if ok { "+" } else { "-" }, count(&r.makes.0, &r.makes.1), r.needs.iter().map(|(i, n)| format!("{} {}/{n}", i.def().name, pl.bag.count(*i))).collect::<Vec<_>>().join("  "))
            }))
            .collect(),
        Mode::Talk(w, n) => line(w, n, quest, &pl.bag).1.iter().map(|x| x.0.to_string()).collect(),
        _ => vec![],
    }
}

/// Keys and clicks for whichever menu is open.
pub fn menus(g: &mut Game) {
    let Game { input: keys, mode, cur, pl, boxes, quest, log, snd, last_mode: last, .. } = g;
    if keys.just_pressed(Key::Tab) || keys.just_pressed(Key::Escape) && *mode != Mode::Play {
        *mode = if *mode == Mode::Play && pl.dead == 0.0 { Mode::Items } else { Mode::Play };
        *cur = 0;
        *last = *mode;
        return;
    }
    if keys.just_pressed(Key::KeyM) && matches!(*mode, Mode::Play | Mode::Items | Mode::Map) {
        *mode = if *mode == Mode::Map { Mode::Play } else { Mode::Map };
    }
    if matches!(*mode, Mode::Items | Mode::Map) && (keys.just_pressed(Key::KeyA) || keys.just_pressed(Key::KeyD)) {
        *mode = if *mode == Mode::Items { Mode::Map } else { Mode::Items };
    }
    // A menu opened this frame must not also react to the key that opened it.
    if *last != *mode {
        *last = *mode;
        *cur = 0;
        return;
    }
    if *mode == Mode::Play {
        return;
    }
    let n = rows(*mode, pl, boxes, *quest).len();
    let up = keys.just_pressed(Key::ArrowUp) || keys.just_pressed(Key::KeyW) || keys.wheel > 0.0;
    let down = keys.just_pressed(Key::ArrowDown) || keys.just_pressed(Key::KeyS) || keys.wheel < 0.0;
    if up {
        *cur = cur.saturating_sub(1);
    }
    if down {
        *cur += 1;
    }
    *cur = (*cur).min(n.saturating_sub(1));
    let ok = keys.just_pressed(Key::KeyE) || keys.just_pressed(Key::Enter);
    match *mode {
        Mode::Items => {
            let Some(i) = pl.bag.0.keys().nth(*cur).copied() else { return };
            if keys.just_pressed(Key::KeyX) && !matches!(i.def().usage, Use::Quest) {
                let n = pl.bag.count(i);
                let lone = pl.weapon == i;
                if !lone {
                    pl.bag.take(i, n);
                    log.say(format!("{} discarded.", i.def().name));
                }
            }
            if ok {
                match i.def().usage {
                    Use::Weapon(_) => {
                        pl.weapon = i;
                        pl.reload = 0.0;
                    }
                    Use::Aid(h, r) => {
                        pl.bag.take(i, 1);
                        pl.rads = (pl.rads + r).clamp(0.0, 1000.0);
                        pl.hp = (pl.hp + h).min(pl.max_hp());
                        snd.play(Sound::Pick, 0.4);
                    }
                    _ => {}
                }
            }
        }
        Mode::Note(_) if ok => {
            *mode = Mode::Play;
            *last = Mode::Play;
        }
        Mode::Loot(id) => {
            let Some(b) = boxes.get_mut(&id) else { return };
            let take: Vec<(Item, u32)> = if keys.just_pressed(Key::KeyR) {
                b.0.iter().map(|(i, n)| (*i, *n)).collect()
            } else if ok {
                b.0.iter().nth(*cur).map(|(i, n)| (*i, *n)).into_iter().collect()
            } else {
                return;
            };
            for (i, n) in &take {
                b.take(*i, *n);
                pl.bag.add(*i, *n);
            }
            if !take.is_empty() {
                snd.play(Sound::Pick, 0.4);
            }
            if b.0.is_empty() {
                *mode = Mode::Play;
                *last = Mode::Play;
            }
        }
        Mode::Craft if ok && *cur == 0 => {
            let got = pl.bag.scrap();
            for (i, n) in &got.0 {
                log.say(format!("+{n} {}", i.def().name));
            }
            snd.play(Sound::Reload, 0.5);
        }
        Mode::Craft if ok => {
            let r = &RECIPES[*cur - 1];
            if r.needs.iter().all(|(i, n)| pl.bag.count(*i) >= *n) {
                for (i, n) in r.needs {
                    pl.bag.take(*i, *n);
                }
                pl.bag.add(r.makes.0, r.makes.1);
                log.say(format!("Made {}.", r.makes.0.def().name));
                snd.play(Sound::Reload, 0.5);
            }
        }
        Mode::Talk(w, node) if ok => {
            let act = line(w, node, *quest, &pl.bag).1[*cur].1;
            *mode = choose(act, w, quest, pl, log);
            *last = *mode;
            *cur = 0;
        }
        _ => {}
    }
}

/// One line of compass: heading letters, plus a marker for the quest and found places.
fn compass(pl: &Player, city: &City, found: &BTreeSet<String>, quest: Option<&str>) -> String {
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
    for (k, c) in ['N', 'E', 'S', 'W'].into_iter().enumerate() {
        put(k as f32 * q, c);
    }
    if let Some(n) = quest {
        put(bearing(city.place(n)), 'V');
    }
    format!("[{}]", s.into_iter().collect::<String>())
}

/// Everything on the glass. Returns triangles for the renderer.
pub fn draw(g: &mut Game, atlas: &mut Atlas, w: u32, h: u32, scale: f32) -> Vec<UiVert> {
    // Shrink on small windows, so the menus always fit.
    let k = scale * (h as f32 / scale / 710.0).min(w as f32 / scale / 960.0).min(1.0);
    let mut u = Ui { a: atlas, v: vec![], k, w: w as f32 / k, h: h as f32 / k };
    if g.mode == Mode::Play { hud(g, &mut u) } else { panel(g, &mut u) }
    u.v
}

fn hud(g: &Game, u: &mut Ui) {
    let pl = &g.pl;
    let (w, h) = (u.w, u.h);
    if g.hurt.1 > 0.0 {
        u.rect(0.0, 0.0, w, h, [150, 0, 0, (g.hurt.1 * 255.0) as u8]);
    }
    for (x, v) in [(40.0, pl.hp), (w - 270.0, pl.ap)] {
        u.rect(x, h - 48.0, 230.0, 12.0, DIM);
        u.rect(x + 2.0, h - 46.0, 226.0 * v.clamp(0.0, 100.0) / 100.0, 8.0, GREEN);
    }
    let rate = if pl.rad_rate > 0.05 { format!("  +{:.1}/s", pl.rad_rate) } else { String::new() };
    u.text(40.0, h - 72.0, 17.0, 0.0, &format!("HP {:.0}/{:.0}   RADS {:.0}{rate}", pl.hp.max(0.0), pl.max_hp(), pl.rads));
    u.text(40.0, h - 94.0, 17.0, 0.0, &compass(pl, &g.city, &g.found, g.quest.marker(&pl.bag)));
    let ammo = match pl.weapon.weapon().and_then(|w| w.ammo) {
        Some(_) if pl.reload > 0.0 => "RELOADING".into(),
        Some(a) => format!("{} / {}", pl.clip.get(&pl.weapon).copied().unwrap_or(0), pl.bag.count(a)),
        None => String::new(),
    };
    u.text(w - 40.0, h - 80.0, 22.0, 1.0, &ammo);
    let n = (460.0 / u.cell(17.0)) as usize;
    let log = g.log.0.iter().map(|l| wrap(&l.0, n)).collect::<Vec<_>>().join("\n");
    u.text(40.0, 32.0, 17.0, 0.0, &log);
    u.text(w - 40.0, 32.0, 16.0, 1.0, g.quest.objective(&pl.bag));
    u.text(w / 2.0, h * 0.58, 20.0, 0.5, &g.target.prompt);
    if pl.dead > 0.0 {
        u.text(w / 2.0, h * 0.42, 34.0, 0.5, "YOU ARE DEAD");
    } else {
        u.rect(w / 2.0 - 2.5, h / 2.0 - 2.5, 5.0, 5.0, GREEN);
    }
}

fn panel(g: &Game, u: &mut Ui) {
    let (pl, mode, quest) = (&g.pl, g.mode, g.quest);
    let (sw, sh) = (u.w, u.h);
    u.rect(0.0, 0.0, sw, sh, [0, 8, 4, 255]);
    let (w, h) = (940.0, 690.0);
    let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
    for (a, b, c, d) in [(x, y, w, 2.0), (x, y + h - 2.0, w, 2.0), (x, y, 2.0, h), (x + w - 2.0, y, 2.0, h)] {
        u.rect(a, b, c, d, GREEN);
    }
    let (x, w) = (x + 26.0, w - 52.0);
    let title = match mode {
        Mode::Items => format!("[ITEMS]  MAP      WEIGHT {:.0}/80   HP {:.0}/{:.0}   RADS {:.0}", pl.bag.weight(), pl.hp, pl.max_hp(), pl.rads),
        Mode::Map => " ITEMS  [MAP]     YELLOW: you   RED: objective".into(),
        Mode::Craft => "WORKBENCH".into(),
        Mode::Loot(_) => "CONTENTS".into(),
        Mode::Talk(w, _) => w.name().to_uppercase(),
        Mode::Note(n) => NOTES[n].title.into(),
        Mode::Play => String::new(),
    };
    u.text(x, y + 26.0, 24.0, 0.0, &title);
    let help = match mode {
        Mode::Items => "W/S or wheel: select   E: use/equip   X: discard   A/D: page   TAB: close",
        Mode::Map => "A/D: page   TAB: close",
        Mode::Craft => "W/S or wheel: select   E: make   TAB: close",
        Mode::Loot(_) => "W/S or wheel: select   E: take   R: take all   TAB: close",
        Mode::Note(_) => "E: put it back",
        Mode::Talk(..) => "W/S or wheel: select   E: say   TAB: leave",
        Mode::Play => "",
    };
    u.text(x, y + h - 45.0, 16.0, 0.0, help);
    let top = y + 66.0;
    if mode == Mode::Map {
        let half = Vec2::from(g.city.half);
        let mw = MAP_H * half.x / half.y;
        let mx = (sw - mw) / 2.0;
        let k = u.k;
        u.quad(mx * k, top * k, mw * k, MAP_H * k, [0.0, 0.0, 1.0, 1.0], GREEN, 2);
        let at = |p: Vec2| Vec2::new(mx, top) + (p + half) / (2.0 * half) * Vec2::new(mw, MAP_H);
        for n in &g.found {
            let p = at(g.city.place(n));
            u.text(p.x - 4.0, p.y - 8.0, 13.0, 0.0, &format!("+ {n}"));
        }
        if let Some(n) = quest.marker(&pl.bag) {
            let p = at(g.city.place(n));
            u.rect(p.x - 4.5, p.y - 4.5, 9.0, 9.0, [255, 77, 51, 255]);
        }
        let p = at(pl.pos.xz());
        u.rect(p.x - 5.0, p.y - 5.0, 10.0, 10.0, [255, 204, 51, 255]);
        return;
    }
    let list = rows(mode, pl, &g.boxes, quest);
    const SHOW: usize = 24;
    let from = g.cur.saturating_sub(SHOW - 4).min(list.len().saturating_sub(SHOW));
    let list = list.iter().enumerate().skip(from).take(SHOW).map(|(i, r)| format!("{} {r}", if i == g.cur { ">" } else { " " })).collect::<Vec<_>>().join("\n");
    let body = match mode {
        Mode::Talk(w, n) => format!("{}\n\n{list}", line(w, n, quest, &pl.bag).0),
        Mode::Note(n) => NOTES[n].body.into(),
        Mode::Loot(_) if list.is_empty() => "Empty.".into(),
        _ => list,
    };
    let n = (w / u.cell(18.0)) as usize;
    u.text(x, top, 18.0, 0.0, &wrap(&body, n));
}
