#[macro_use]
mod prelude;
mod beasts;
mod blast;
mod body;
mod buildings;
mod statues;
mod parts;
mod campus;
mod doors;
mod cellars;
mod city;
mod clothes;
mod arms;
mod garage;
mod gear;
mod computers;
mod creatures;
mod details;
mod distance;
mod effects;
mod friends;
mod geo;
mod gfx;
mod handheld;
mod heads;
mod input;
mod intro;
mod herd;
mod homeware;
mod homes;
mod items;
mod kit;
mod landmarks;
mod models;
mod music;
mod notes;
mod npc;
mod paths;
mod perks;
mod player;
mod quest;
mod ravens;
mod relief;
mod rest;
mod robots;
mod routine;
mod save;
mod sculpt;
mod settle;
mod sound;
mod stories;
mod streets;
#[cfg(not(target_arch = "wasm32"))]
mod testdrive;
mod timemachine;
mod town;
mod traces;
mod trade;
mod ui;
mod weather;
mod workware;
mod world;

use crate::gfx::{Gfx, MAX_LIGHTS, Scene};
use crate::player::{Mode, Player};
use crate::prelude::*;
use crate::ui::Atlas;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::*;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{CursorGrabMode, Window, WindowId};

/// Everything the game knows.
pub struct Game {
    pub input: input::Input,
    pub city: city::City,
    pub blast: blast::Blast,
    pub cover: world::Cover,
    pub shade: distance::Shade,
    pub church: landmarks::Church,
    pub sites: landmarks::Sites,
    pub scenes: Vec<details::Placed>,
    pub solids: geo::Solids,
    pub chunks: world::Chunks,
    pub pop: npc::Population,
    pub npcs: Vec<npc::Npc>,
    pub pl: Player,
    pub quest: quest::Quest,
    pub machine: quest::Machine,
    pub rig: timemachine::Rig,
    pub film: intro::Film,
    /// What has been searched, and what is left in it.
    pub boxes: HashMap<u64, items::Bag>,
    /// Named places the player has reached.
    pub found: BTreeSet<String>,
    pub mode: Mode,
    pub last_mode: Mode,
    /// Highlighted row in whichever list is open.
    pub cur: usize,
    /// The container or body whose contents are on show.
    pub looting: Option<u64>,
    /// The body you chose to loot rather than eat, and those you have eaten of.
    pub search: Option<u64>,
    /// A way being looked for, for one creature at a time.
    pub route: Option<paths::Search>,
    pub eaten: std::collections::HashSet<u64>,
    /// Selling, not buying.
    pub sell: bool,
    /// Section of the inventory on show.
    pub tab: usize,
    /// Section of the perks on show.
    pub branch: usize,
    /// The section of the workbench.
    pub bench: usize,
    /// How long W or S has been held in a list.
    pub hold: f32,
    pub target: player::Target,
    pub map: ui::MapView,
    pub holo: ui::Holo,
    pub pad: handheld::Handheld,
    pub desk: computers::Desk,
    pub log: player::Log,
    pub fx: effects::Effects,
    pub flock: ravens::Flock,
    pub sky: weather::Weather,
    pub rest: rest::Rest,
    /// Where dying takes you back to.
    pub save: Option<save::Save>,
    pub snd: sound::Sounds,
    /// Health last frame, and how red the screen is.
    pub hurt: (f32, f32),
    pub lamp_on: bool,
    /// The quest item has been put out.
    pub placed: bool,
    /// The starting area is built.
    pub ready: bool,
    /// The trigger is still held from a click that did something else.
    pub busy: bool,
    /// Until the next Geiger click.
    pub tick: f32,
    pub t: f32,
    pub dt: f32,
}
/// The first thing you are told.
pub fn greet(log: &mut player::Log) {
    log.say("Þrjátíu og eitt ár undir Landakoti. Lofthreinsunin er ónýt. Tími til að fara.");
    log.say("Einhver kveikir eld í Hallgrímskirkju á hverju kvöldi. Fylgdu turninum.");
}
impl Game {
    fn new() -> Game {
        let (city, blast, mut cover) = world::make();
        let church = landmarks::Church::new(&city);
        let sites = landmarks::Sites::find(&city, &blast);
        let (chunks, scenes) = world::lay_out(&city, &blast, &cover, &church, &sites);
        cover.kept = details::kept(&scenes);
        cover.lived = distance::lived_in(&scenes);
        let shade = distance::Shade::new(&city, &blast, &church, &chunks.trees(), &cover.img);
        cover.kept.push(details::Kept::stage(&church));
        cover.kept.push(details::Kept::round(sites.speaker, 3.0));
        cover.kept.push(details::Kept::round(sites.workshop.0, 7.0));
        let pl = Player::new(&city);
        let pop = npc::populate(&city, &blast, &cover, &church, &sites, &scenes, pl.pos.xz());
        let mut log = player::Log::default();
        greet(&mut log);
        let save = save::last();
        Game {
            input: default(), city, blast, cover, shade, church, sites, scenes, solids: default(), chunks, pop, npcs: vec![], pl, quest: default(), machine: default(), rig: default(), film: default(), boxes: default(), found: default(),
            mode: if save.is_some() { Mode::Start } else { Mode::Play }, save, last_mode: default(), cur: 0, looting: None, search: None, route: None, eaten: default(), sell: false, tab: 0, branch: 0, bench: 0, hold: 0.0, target: default(), map: default(), holo: default(), pad: default(), desk: default(), log, fx: effects::Effects::new(), flock: default(), sky: weather::Weather::new(), rest: default(), snd: sound::Sounds::new(), hurt: (0.0, 0.0),
            lamp_on: false, placed: false, ready: false, busy: false, tick: 0.0, t: 0.0, dt: 0.0,
        }
    }
    /// Advance by one frame.
    fn step(&mut self, gfx: &mut Gfx, dt: f32) {
        self.dt = dt.min(0.1);
        self.t += self.dt;
        world::stream(self, gfx);
        player::walk(self);
        player::radiation(self);
        player::health(self);
        doors::step(self);
        player::target(self);
        player::interact(self);
        self.pad.step(&self.input, self.mode, self.dt);
        self.desk.step(self.mode, self.dt);
        intro::step(self);
        ui::menus(self);
        ui::discover(self);
        npc::spawn(self);
        let dt = self.dt;
        if self.pl.on(items::Item::Steam) {
            self.dt *= body::SLOW;
        }
        npc::think(self);
        timemachine::step(self);
        stories::step(self);
        effects::step(self); // before new ones, so a flash is seen at its brightest
        self.dt = dt;
        player::fight(self);
        weather::change(self);
        traces::step(self);
        ravens::step(self);
        let ears = self.pl.eye();
        self.snd.hear(ears, self.pl.turn() * Vec3::X, |p| self.solids.sees(&self.city, ears, p));
        if let Some((lo, size)) = self.shade.step(weather::sun(self.sky.hour), self.mode == Mode::Rest, &mut self.cover.img) {
            gfx.patch(&self.cover.img, lo, size);
        }
    }
    fn draw(&mut self, gfx: &mut Gfx, models: &mut models::Models, atlas: &mut Atlas, bare: bool) {
        let (w, h) = gfx.size();
        let mut s = Scene { map: self.city.all(), air: self.sky.air.at(self.sky.hour), ..default() };
        let mut model = |n: &'static str, far: bool| models.get(gfx, n, far);
        if self.mode == Mode::Intro {
            intro::camera(self, &mut s, &mut model);
        } else {
            player::camera(self, &mut s, &mut model, w as f32 / h as f32, bare);
        }
        npc::show(self, &mut s, &mut model);
        ravens::show(self, &mut s, &mut model);
        timemachine::show(self, &mut s, &mut model);
        cellars::show(self, &mut s, &mut model);
        effects::show(self, &mut s, model("grenade", false));
        for p in &self.chunks.props {
            let m = model(p.model, p.pos.distance(s.eye) > 12.0);
            let lie = if models::LYING.contains(&p.model) { Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
            s.props.push((m, Mat4::from_scale_rotation_translation(Vec3::splat(p.scale), Quat::from_rotation_y(p.yaw) * lie, p.pos), Vec3::ONE));
        }
        for t in &self.chunks.things {
            // Shrinks away as it gets too far off to be made out.
            let d = t.pos.distance(s.eye);
            let k = ((t.reach - d) / (t.reach * 0.12)).min(1.0);
            if k > 0.0 {
                let m = model(t.model, d > 8.0);
                s.props.push((m, Mat4::from_scale_rotation_translation(Vec3::splat(k), t.turn, t.pos), t.tint));
            }
        }
        let mut near: Vec<_> = self.chunks.lights().filter(|l| l.at.distance(s.eye) < 80.0).copied().collect();
        near.sort_by(|a, b| a.at.distance_squared(s.eye).total_cmp(&b.at.distance_squared(s.eye)));
        s.lights.extend(near.into_iter().take(MAX_LIGHTS - s.lights.len()));
        s.blur = self.mode == Mode::Rest;
        let ui = if bare { vec![] } else { ui::draw(self, atlas, w, h, s.fov) };
        gfx.render(&mut s, &ui, atlas);
    }
}

struct App {
    game: Game,
    models: models::Models,
    atlas: Atlas,
    window: Option<Arc<Window>>,
    /// Filled in once the graphics card answers, which takes a moment in a browser.
    gfx: Rc<RefCell<Option<Gfx>>>,
    started: bool,
    /// The mouse was let go with Esc.
    free: bool,
    last: Instant,
}
impl App {
    fn frame(&mut self) {
        let mut slot = self.gfx.borrow_mut();
        let Some(gfx) = slot.as_mut() else { return };
        let (Some(window), g) = (&self.window, &mut self.game) else { return };
        let size = window.inner_size();
        if (size.width, size.height) != gfx.size() && size.width > 0 && size.height > 0 {
            gfx.resize(size.width, size.height);
        }
        if !self.started {
            self.started = true;
            world::setup(g, gfx);
            self.models.warm(gfx);
            self.last = Instant::now();
        }
        if g.input.just_pressed(input::Key::Escape) && g.mode == Mode::Play {
            self.free = true;
        }
        // Browsers release the mouse on Esc without telling us, so every click asks again.
        if g.input.click || g.input.just_pressed(input::Key::Escape) {
            self.free &= !g.input.click;
            grab(window, !self.free);
            g.snd.wake();
        }
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        g.step(gfx, dt);
        g.draw(gfx, &mut self.models, &mut self.atlas, false);
        g.input.end();
    }
}
fn grab(w: &Window, on: bool) {
    let ok = if on { w.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| w.set_cursor_grab(CursorGrabMode::Confined)) } else { w.set_cursor_grab(CursorGrabMode::None) };
    w.set_cursor_visible(!on || ok.is_err());
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attr = Window::default_attributes().with_title("Reykjavík Nuclear");
        #[cfg(not(target_arch = "wasm32"))]
        let attr = attr.with_inner_size(winit::dpi::LogicalSize::new(1280, 720)).with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
        #[cfg(target_arch = "wasm32")]
        let attr = winit::platform::web::WindowAttributesExtWebSys::with_append(attr, true);
        let w = Arc::new(el.create_window(attr).expect("window"));
        self.window = Some(w.clone());
        let (slot, size) = (self.gfx.clone(), w.inner_size());
        let g = &self.game;
        let map = ui::map_image(&g.city, &g.blast, &g.cover);
        let mask = gfx::Pixels { w: g.cover.img.w, h: g.cover.img.h, rgba: g.cover.img.rgba.clone() };
        let start = async move {
            let g = Gfx::new(Some(w.into()), size.width, size.height, &mask, &map).await;
            *slot.borrow_mut() = Some(g);
        };
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(start);
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(start);
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let i = &mut self.game.input;
        match e {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => {
                self.frame();
                self.window.as_ref().unwrap().request_redraw();
            }
            WindowEvent::KeyboardInput { event: KeyEvent { physical_key: PhysicalKey::Code(k), state, .. }, .. } => i.set(k, state.is_pressed()),
            WindowEvent::MouseInput { state, button, .. } => {
                let b = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    _ => return,
                };
                i.button[b] = state.is_pressed();
                i.click |= b == 0 && state.is_pressed();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                i.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                }
            }
            WindowEvent::Focused(false) => i.release_all(),
            _ => {}
        }
    }
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, e: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = e
            && !self.free
        {
            self.game.input.mouse += Vec2::new(delta.0 as f32, delta.1 as f32);
        }
    }
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if !self.started && let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

/// Play a script without a window, at a fixed twenty frames a second.
#[cfg(not(target_arch = "wasm32"))]
fn scripted(mut g: Game, script: &str) {
    let map = ui::map_image(&g.city, &g.blast, &g.cover);
    let mut gfx = pollster::block_on(Gfx::new(None, 1280, 720, &g.cover.img, &map));
    let (mut models, mut atlas, mut script) = (models::Models::default(), Atlas::new(), testdrive::Script::new(script));
    world::setup(&mut g, &mut gfx);
    let (mut worst, mut frames, start) = (0.0f32, 0, Instant::now());
    loop {
        let todo = testdrive::run(&mut script, &mut g);
        let t = Instant::now();
        if !matches!(todo, testdrive::Do::Shot(_) | testdrive::Do::Still | testdrive::Do::Time(_)) {
            g.step(&mut gfx, 0.05);
        }
        worst = worst.max(t.elapsed().as_secs_f32());
        frames += 1;
        match todo {
            testdrive::Do::Exit => break,
            testdrive::Do::Shot(path) => {
                g.draw(&mut gfx, &mut models, &mut atlas, script.bare);
                let p = gfx.read();
                let mut e = png::Encoder::new(std::fs::File::create(&path).expect("screenshot"), p.w, p.h);
                e.set_color(png::ColorType::Rgba);
                e.write_header().unwrap().write_image_data(&p.rgba).unwrap();
            }
            testdrive::Do::Time(n) => {
                // The first few fetch models.
                (0..3).for_each(|_| g.draw(&mut gfx, &mut models, &mut atlas, true));
                gfx.wait();
                let (t, mut cpu) = (Instant::now(), 0.0);
                for _ in 0..n {
                    let t = Instant::now();
                    g.draw(&mut gfx, &mut models, &mut atlas, true);
                    cpu += t.elapsed().as_secs_f32();
                    gfx.wait();
                }
                info!("TEST time: {:.1} ms a frame, of which {:.2} ms to plan it. {} models with {} triangles in view, {} triangles of models in shadow maps", t.elapsed().as_secs_f32() * 1000.0 / n as f32, cpu * 1000.0 / n as f32, gfx.drawn[0], gfx.drawn[1], gfx.drawn[2]);
            }
            // Only screenshots need drawing.
            testdrive::Do::Nothing | testdrive::Do::Still => {}
        }
        g.input.end();
    }
    info!("{frames} frames in {:.1} s, slowest step {:.0} ms", start.elapsed().as_secs_f32(), worst * 1000.0);
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();
    let mut game = Game::new();
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(s) = std::env::var("RVK_TEST") {
        return scripted(game, &s);
    }
    if game.save.is_none() {
        intro::begin(&mut game);
    }
    let app = App { game, models: default(), atlas: Atlas::new(), window: None, gfx: default(), started: false, free: false, last: Instant::now() };
    let el = EventLoop::new().unwrap();
    #[cfg(target_arch = "wasm32")]
    winit::platform::web::EventLoopExtWebSys::spawn_app(el, app);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut app = app;
        el.run_app(&mut app).unwrap();
    }
}
