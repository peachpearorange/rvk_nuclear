//! Letting hours go by: waiting with T, where you see them pass, and sleeping in a bed, where you don't.
use crate::Game;
use crate::body::MATTRESS;
use crate::buildings::Prop;
use crate::input::Key;
use crate::perks::Perk;
use crate::player::{BLINK, Mode};
use crate::weather::HOUR;

#[derive(Default)]
pub struct Rest {
    /// How many you have chosen.
    pub hours: u32,
    /// What is left of them once you have begun to wait.
    pub left: f32,
    /// Where you are about to sleep; none when you wait.
    pub bed: Option<Prop>,
    /// How long A or D has been held.
    hold: f32,
}
impl Rest {
    /// On a mattress, not in a bed.
    pub fn rough(&self) -> bool {
        self.bed.as_ref().is_some_and(|b| b.model != "bed")
    }
}
/// The most at a time.
pub const MOST: u32 = 24;
/// Hours a second while you wait.
const PACE: f32 = 1.0;

pub fn sleep(g: &mut Game, bed: Prop) {
    g.rest = Rest { hours: 8, bed: Some(bed), ..Default::default() };
    if g.rest.rough() {
        g.rest.hours = MATTRESS as u32;
    }
    g.mode = Mode::Rest;
}
pub fn wait(g: &mut Game) {
    let pl = &g.pl;
    if pl.dead > 0.0 || !pl.grounded || pl.climb.is_some() || !g.ready {
        return;
    }
    // Those the compass can show.
    if g.npcs.iter().any(|n| n.hp > 0.0 && n.act != crate::npc::Act::Sleep && n.foe() && !pl.friends(n.kind) && n.pos.distance(pl.pos) < 50.0) {
        return g.log.say("Þú getur ekki beðið með óvini nálægt.");
    }
    if pl.rad_rate > 0.05 {
        return g.log.say("Þú getur ekki beðið í geislun.");
    }
    g.rest = Rest { hours: 1, ..Default::default() };
    g.mode = Mode::Rest;
}

/// Everything that hours do.
fn pass(g: &mut Game, h: f32) {
    g.sky.hour = (g.sky.hour + h) % 24.0;
    g.sky.left -= h * HOUR;
    g.pl.live(h * HOUR, &mut g.log);
}

/// Where everyone is after hours have gone by. No one lies knocked out that long.
fn settle(g: &mut Game) {
    for n in &mut g.npcs {
        n.fresh = true;
        if n.down {
            n.rise();
        }
    }
}

pub fn step(g: &mut Game) {
    // The key that opened the menu must not also begin.
    if g.last_mode != Mode::Rest {
        g.last_mode = Mode::Rest;
        return;
    }
    let keys = &g.input;
    let stop = keys.just_pressed(Key::Tab) || keys.just_pressed(Key::Escape) || keys.just_pressed(Key::KeyT);
    if g.rest.left > 0.0 {
        let h = (g.dt * PACE).min(g.rest.left);
        g.rest.left -= h;
        pass(g, h);
        if stop || g.rest.left <= 0.0 {
            settle(g);
            g.mode = Mode::Play;
        }
        return;
    }
    if stop {
        g.mode = Mode::Play;
        return;
    }
    let r = &mut g.rest;
    let (more, less) = ([Key::KeyD, Key::ArrowRight], [Key::KeyA, Key::ArrowLeft]);
    let held = more.iter().chain(&less).any(|k| keys.pressed(*k));
    r.hold = if held { r.hold + g.dt } else { -0.35 };
    let again = r.hold > 0.0;
    if again {
        r.hold -= 0.07;
    }
    let go = |k: &[Key]| k.iter().any(|k| keys.just_pressed(*k) || again && keys.pressed(*k));
    if go(&more) || keys.wheel > 0.0 {
        r.hours = (r.hours + 1).min(MOST);
    }
    if go(&less) || keys.wheel < 0.0 {
        r.hours = (r.hours - 1).max(1);
    }
    if keys.just_pressed(Key::KeyE) || keys.just_pressed(Key::Enter) {
        match r.bed.take() {
            Some(bed) => wake(g, bed),
            None => r.left = r.hours as f32,
        }
    }
}

/// Sleep, and what a night in a bed puts right.
fn wake(g: &mut Game, bed: Prop) {
    let h = g.rest.hours as f32;
    let soft = bed.model == "bed";
    let rested = g.pl.needs.rest(h, soft);
    g.pl.calm(g.rest.hours);
    pass(g, h);
    if g.pl.perk(Perk::Beauty) > 0 {
        g.pl.rads = 0.0;
    }
    if soft && rested {
        g.pl.limbs = [0.0; 3];
    }
    crate::trade::SHOPS.iter().for_each(|s| _ = g.boxes.remove(&crate::trade::till(s.0)));
    settle(g);
    g.mode = Mode::Play;
    let ok = crate::save::save(g);
    g.pl.blink = BLINK;
    g.log.say(if ok { "Þú sefur. Leikurinn er vistaður." } else { "Þú sefur, en ekki tókst að vista leikinn." });
    crate::stories::wake(&mut g.pop, &mut g.npcs, &bed, g.pl.pos, bed.pos.y);
}
