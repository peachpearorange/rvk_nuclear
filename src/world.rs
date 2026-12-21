//! Builds and streams the visible, solid world.
//!
//! Far away, every building is a cheap shell with painted windows, all made at startup. Within
//! NEAR metres the chunk is swapped for full ruins with interiors, collision, furniture and loot.
use crate::blast::*;
use crate::buildings::*;
use crate::city::*;
use crate::details::{self, Placed};
use crate::geo::*;
use crate::items::*;
use crate::landmarks::*;
use crate::player::Player;
use bevy::asset::RenderAssetUsages;
use bevy::image::*;
use bevy::light::*;
use bevy::pbr::*;
use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::shader::ShaderRef;
use std::collections::{HashMap, HashSet};

pub const CHUNK: f32 = 80.0;
const NEAR: f32 = 110.0;
const PROPS: f32 = 45.0;
pub const FOG: Color = Color::srgb(0.53, 0.53, 0.44);

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Ground {
    #[texture(100)]
    #[sampler(101)]
    mask: Handle<Image>,
    #[texture(102)]
    #[sampler(103)]
    rubble: Handle<Image>,
    #[uniform(107)]
    half: Vec4,
}
impl MaterialExtension for Ground {
    fn fragment_shader() -> ShaderRef {
        "shaders/ground.wgsl".into()
    }
}
type GroundMat = ExtendedMaterial<StandardMaterial, Ground>;

#[derive(Resource)]
struct Mats {
    near: Vec<Handle<StandardMaterial>>,
}
/// Tiling textures that need mipmaps built once they load.
#[derive(Resource, Default)]
struct NeedMips(HashSet<AssetId<Image>>);

enum Outdoor {
    Lamp { p: Vec2, yaw: f32, state: f32 },
    Tree { p: Vec2, size: f32 },
    Prop(Prop, Option<(Vec2, f32)>),
}
#[derive(Default)]
struct ChunkInfo {
    buildings: Vec<usize>,
    outdoor: Vec<Outdoor>,
    scenes: Vec<Placed>,
    far: Option<Entity>,
    near: Option<Vec<Entity>>,
    props: Vec<Prop>,
}
#[derive(Resource, Default)]
pub struct Chunks {
    map: HashMap<IVec2, ChunkInfo>,
    live: HashMap<u64, Entity>,
    pub taken: HashSet<u64>,
    /// True once everything near the player is built.
    pub settled: bool,
}
#[derive(Component, Clone)]
pub struct PropEnt(pub Prop);

#[derive(Component)]
struct Sky;

/// Ground-cover mask on the CPU, for keeping trees off roads.
#[derive(Resource)]
pub struct Cover {
    img: Image,
    half: Vec2,
    /// Rubble thrown around damaged buildings, on the terrain grid.
    debris: Vec<f32>,
    row: usize,
    step: f32,
}
impl Cover {
    fn load(city: &City) -> Cover {
        let mask = include_bytes!("../assets/city/ground.png");
        let img = Image::from_buffer(mask, ImageType::Extension("png"), CompressedImageFormats::NONE, false, ImageSampler::linear(), RenderAssetUsages::default()).unwrap();
        Cover { img, half: Vec2::from(city.half), debris: vec![], row: 0, step: 1.0 }
    }
    fn strew(&mut self, city: &City, blast: &Blast) {
        let (nx, nz, st, half) = (city.nx, city.nz, city.step, self.half);
        let mut debris = vec![0.0f32; nx * nz];
        for (b, d) in city.buildings.iter().zip(&blast.damage) {
            if d.amount < 0.3 {
                continue;
            }
            let r = (b.area / 3.0).sqrt() + 5.0 + d.amount * 3.0;
            let lo = ((b.centre - r + half) / st).max(Vec2::ZERO).as_uvec2();
            let hi = ((b.centre + r + half) / st).as_uvec2().min(UVec2::new(nx as u32 - 1, nz as u32 - 1));
            for j in lo.y..=hi.y {
                for i in lo.x..=hi.x {
                    let p = Vec2::new(i as f32, j as f32) * st - half;
                    let k = &mut debris[j as usize * nx + i as usize];
                    *k = k.max(d.amount.min(1.1) * (1.25 - p.distance(b.centre) / r).clamp(0.0, 1.0));
                }
            }
        }
        (self.debris, self.row, self.step) = (debris, nx, st);
    }
    /// How much of the city lies in pieces here, 0 to 1.1.
    pub fn debris(&self, p: Vec2) -> f32 {
        let q = ((p + self.half) / self.step).max(Vec2::ZERO).as_uvec2();
        self.debris.get(q.y as usize * self.row + q.x as usize).copied().unwrap_or(0.0)
    }
    /// (road, paved, green)
    pub fn at(&self, p: Vec2) -> Vec3 {
        let s = self.img.size().as_vec2();
        let q = ((p + self.half) / (2.0 * self.half) * s).clamp(Vec2::ZERO, s - 1.0);
        self.img.get_color_at(q.x as u32, q.y as u32).map_or(Vec3::ZERO, |c| c.to_srgba().to_vec3())
    }
}

pub struct WorldPlugin;
impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        let (city, blast, cover) = make();
        app.add_plugins(MaterialPlugin::<GroundMat>::default())
            .insert_resource(ClearColor(FOG))
            .insert_resource(GlobalAmbientLight { color: Color::srgb(0.75, 0.8, 0.8), brightness: 650.0, ..default() })
            .insert_resource(DirectionalLightShadowMap { size: 2048 })
            .insert_resource(blast)
            .insert_resource(city)
            .insert_resource(cover)
            .init_resource::<Solids>()
            .init_resource::<Chunks>()
            .init_resource::<NeedMips>()
            .add_systems(Startup, setup)
            .add_systems(Update, (stream, props, build_mips, sky_follows));
    }
}

/// The whole city, bombed.
pub fn make() -> (City, Blast, Cover) {
    let mut city = City::load();
    let mut cover = Cover::load(&city);
    city.roughen(|p| {
        let m = cover.at(p);
        1.0 - 0.88 * m.x - 0.7 * m.y * (1.0 - m.x)
    });
    let blast = simulate(&mut city);
    cover.strew(&city, &blast);
    city.index_buildings();
    (city, blast, cover)
}
/// Every scene, for the creatures that live in them.
#[derive(Resource)]
pub struct Scenes(pub Vec<Placed>);

pub fn chunk_of(p: Vec2) -> IVec2 {
    (p / CHUNK).floor().as_ivec2()
}
pub fn chunk_id(c: IVec2) -> u32 {
    ((c.x + 512) as u32) << 16 | (c.y + 512) as u32
}

fn setup(
    mut cmd: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut grounds: ResMut<Assets<GroundMat>>,
    mut need: ResMut<NeedMips>,
    mut chunks: ResMut<Chunks>,
    city: Res<City>,
    blast: Res<Blast>,
    cover: Res<Cover>,
) {
    let mut tex = |name: &str, srgb: bool| -> Handle<Image> {
        let h = assets.load_with_settings(format!("textures/{name}.jpg"), move |s: &mut ImageLoaderSettings| {
            s.is_srgb = srgb;
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                anisotropy_clamp: 8,
                ..ImageSamplerDescriptor::linear()
            });
        });
        need.0.insert(h.id());
        h
    };
    // (texture, roughness, metal). Textures are packed at a fixed brightness, so one gain suits all.
    let mut near = [("plaster", 0.95, 0.0), ("iron", 0.7, 0.0), ("concrete", 0.95, 0.0), ("planks", 0.95, 0.0), ("floor", 0.95, 0.0), ("rust", 0.6, 0.3), ("rubble", 1.0, 0.0)]
        .map(|(t, rough, metal)| {
            mats.add(StandardMaterial {
                base_color: Color::linear_rgb(1.5, 1.5, 1.5),
                base_color_texture: Some(tex(&format!("{t}_col"), true)),
                normal_map_texture: Some(tex(&format!("{t}_nor"), false)),
                perceptual_roughness: rough,
                metallic: metal,
                reflectance: 0.25,
                ..default()
            })
        })
        .to_vec();
    // Paint and Glow
    near.push(mats.add(StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.1, cull_mode: None, ..default() }));
    near.push(mats.add(StandardMaterial { unlit: true, cull_mode: None, ..default() }));
    cmd.insert_resource(Mats { near: near.clone() });

    // ---- terrain
    let half = Vec2::from(city.half);
    let ground = grounds.add(GroundMat {
        // Browsers allow 16 textures and Bevy uses 13, so the shader reads road, paving and soil from slots the ground
        // has no other use for. Emissive and metallic are zero, and the shader sets colour and roughness itself.
        base: StandardMaterial {
            perceptual_roughness: 0.95,
            reflectance: 0.2,
            base_color_texture: Some(tex("road_col", true)),
            emissive_texture: Some(tex("asphalt_col", true)),
            metallic_roughness_texture: Some(tex("ground_col", true)),
            ..default()
        },
        extension: Ground {
            mask: images.add(cover.img.clone()),
            rubble: tex("rubble_col", true),
            half: half.extend(0.0).extend(0.0),
        },
    });
    let (nx, nz, st) = (city.nx, city.nz, city.step);
    let h = |i: i32, j: i32| city.height[j.clamp(0, nz as i32 - 1) as usize * nx + i.clamp(0, nx as i32 - 1) as usize];
    const T: usize = 80;
    for cz in 0..nz.div_ceil(T) {
        for cx in 0..nx.div_ceil(T) {
            let (x0, z0) = (cx * T, cz * T);
            let (x1, z1) = ((x0 + T).min(nx - 1), (z0 + T).min(nz - 1));
            if x1 <= x0 || z1 <= z0 {
                continue;
            }
            let (mut pos, mut nor, mut col, mut uv, mut idx) = (vec![], vec![], vec![], vec![], vec![]);
            for j in z0..=z1 {
                for i in x0..=x1 {
                    let p = Vec2::new(i as f32, j as f32) * st - half;
                    let (a, b) = (i as i32, j as i32);
                    pos.push([p.x, h(a, b), p.y]);
                    nor.push(Vec3::new(h(a - 1, b) - h(a + 1, b), 2.0 * st, h(a, b - 1) - h(a, b + 1)).normalize().to_array());
                    uv.push([p.x / 4.0, p.y / 4.0]);
                    let q = p.distance(blast.zero) / blast.crater_r;
                    let scorch = (1.0 - (q - 0.9) / 3.5).clamp(0.0, 0.92);
                    col.push([scorch, cover.debris[j * nx + i].max((1.4 - q * 0.45).clamp(0.0, 0.8)), 0.0, 1.0]);
                }
            }
            let w = (x1 - x0 + 1) as u32;
            for j in 0..(z1 - z0) as u32 {
                for i in 0..(x1 - x0) as u32 {
                    let k = j * w + i;
                    idx.extend([k, k + w, k + 1, k + 1, k + w, k + w + 1]);
                }
            }
            let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
                .with_inserted_indices(bevy::mesh::Indices::U32(idx));
            cmd.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(ground.clone())));
        }
    }

    // ---- water: the sea, and Tjörnin and friends
    let water = mats.add(StandardMaterial { base_color: Color::srgb(0.13, 0.16, 0.13), perceptual_roughness: 0.12, reflectance: 0.4, ..default() });
    cmd.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(9000.0, 9000.0))), MeshMaterial3d(water.clone())));
    for l in &city.lakes {
        let mut g = Geo::default();
        g.poly(&l.ring.iter().map(v).collect::<Vec<_>>(), |_| l.level, true, Vec3::ONE);
        cmd.spawn((Mesh3d(meshes.add(g.mesh())), MeshMaterial3d(water.clone())));
    }

    // ---- light and sky
    cmd.spawn((
        DirectionalLight { illuminance: 6500.0, color: Color::srgb(1.0, 0.9, 0.72), shadows_enabled: true, ..default() },
        Transform::from_xyz(-0.62, 0.55, 0.5).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { num_cascades: 3, first_cascade_far_bound: 14.0, maximum_distance: 130.0, ..default() }.build(),
    ));
    cmd.spawn((
        Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(48, 24))),
        MeshMaterial3d(mats.add(StandardMaterial { base_color_texture: Some(images.add(sky_image())), unlit: true, fog_enabled: false, cull_mode: None, ..default() })),
        Transform::from_scale(Vec3::splat(1900.0)).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)), // sphere poles are on z
        NotShadowCaster,
        Sky,
    ));

    // ---- what goes where
    let church = Church::new(&city);
    for (i, b) in city.buildings.iter().enumerate() {
        if b.name.as_deref() != Some("Hallgrímskirkja") {
            chunks.map.entry(chunk_of(b.centre)).or_default().buildings.push(i);
        }
    }
    scatter(&city, &blast, &cover, &church, &mut chunks);
    let sites = Sites::find(&city, &blast);
    let keep_off = |p: Vec2| p.distance(church.at(0.0, 30.0)) < 44.0 || p.distance(blast.zero) < blast.crater_r * 1.3 || p.distance(city.place("Sólfar")) < 11.0 || sites.taken(p);
    let scenes = details::plan(&city, &blast, &cover, &keep_off);
    info!("{} scenes", scenes.len());
    let (lo, hi) = (chunk_of(-half), chunk_of(half));
    for x in lo.x..=hi.x {
        for y in lo.y..=hi.y {
            chunks.map.entry(IVec2::new(x, y)).or_default(); // clutter goes everywhere
        }
    }
    for s in &scenes {
        chunks.map.entry(chunk_of(s.p)).or_default().scenes.push(s.clone());
    }
    cmd.insert_resource(Scenes(scenes));

    // Landmarks are few and must show on the skyline, so they are always at full detail.
    let mut solids = Solids::default();
    for build in [&(|b: &mut Built| church.build(&city, b)) as &dyn Fn(&mut Built), &|b: &mut Built| sun_voyager(&city, b), &|b: &mut Built| sites.build(&city, b)] {
        let mut b = Built::default();
        build(&mut b);
        for (m, g) in b.geo.into_iter().enumerate().filter(|(_, g)| !g.is_empty()) {
            cmd.spawn((Mesh3d(meshes.add(g.mesh())), MeshMaterial3d(near[m].clone())));
        }
        b.shapes.into_iter().for_each(|s| solids.add(0, s));
        for (p, color, intensity) in b.lights {
            cmd.spawn(lamp(p, color, intensity));
        }
        for p in b.props {
            chunks.map.entry(chunk_of(p.pos.xz())).or_default().props.push(p);
        }
    }
    cmd.insert_resource(solids);
    cmd.insert_resource(church);
    cmd.insert_resource(sites);

    // ---- distant city
    let far = mats.add(StandardMaterial { base_color_texture: Some(images.add(facade_image())), perceptual_roughness: 0.95, reflectance: 0.2, cull_mode: None, double_sided: true, ..default() });
    for c in chunks.map.values_mut() {
        let mut g = Geo::default();
        c.buildings.iter().for_each(|&i| Plan::new(&city, &blast, i).far(&mut g));
        if !g.is_empty() {
            c.far = Some(cmd.spawn((Mesh3d(meshes.add(g.mesh())), MeshMaterial3d(far.clone()))).id());
        }
    }
}

/// Street furniture, wrecks, trees and roadside junk.
fn scatter(city: &City, blast: &Blast, cover: &Cover, church: &Church, chunks: &mut Chunks) {
    let mut r = Rng::new(4242);
    let mut n = 1u64 << 41;
    let put = |chunks: &mut Chunks, p: Vec2, o: Outdoor| chunks.map.entry(chunk_of(p)).or_default().outdoor.push(o);
    let free = |p: Vec2| city.building_at(p).is_none() && city.water(p).is_none() && p.distance(blast.zero) > blast.crater_r * 1.5 && p.distance(church.at(0.0, 30.0)) > 42.0;
    let psi = |p: Vec2| overpressure(p.distance(blast.zero));
    for road in &city.roads {
        let pts: Vec<Vec2> = road.pts.iter().map(v).collect();
        let (mut lamp, mut car) = (r.range(5.0, 25.0), r.range(5.0, 40.0));
        for s in pts.windows(2) {
            let len = s[0].distance(s[1]);
            let dir = (s[1] - s[0]) / len.max(0.01);
            let mut t = 0.0;
            while t < len {
                let m = s[0] + dir * t;
                let yaw = dir.x.atan2(dir.y);
                lamp -= 2.0;
                car -= 2.0;
                if lamp < 0.0 {
                    lamp = 32.0;
                    let p = m + dir.perp() * (road.w / 2.0 + 0.8);
                    if free(p) {
                        put(chunks, p, Outdoor::Lamp { p, yaw: yaw + 1.57, state: psi(p) * r.range(0.5, 1.5) });
                    }
                }
                if car < 0.0 {
                    car = r.range(12.0, 90.0);
                    let p = m + dir.perp() * (road.w / 2.0 - 1.2) * if r.chance(0.5) { 1.0 } else { -1.0 };
                    if free(p) && road.w > 5.0 {
                        n += 1;
                        let (model, half, h) = if r.chance(0.4) { ("covered_car", Vec2::new(0.9, 2.2), 1.4) } else { *r.pick(&[("barrel_03", Vec2::splat(0.32), 0.93), ("trashbag", Vec2::splat(0.25), 0.3), ("old_tyre", Vec2::splat(0.3), 0.3), ("wooden_crate_01", Vec2::new(0.41, 0.21), 0.34)]) };
                        let kind = match model {
                            "barrel_03" => PropKind::RadBarrel,
                            "wooden_crate_01" => PropKind::Container,
                            _ => PropKind::Scenery,
                        };
                        let lift = if model == "covered_car" { 0.0 } else if model == "old_tyre" { 0.3 } else { 0.0 };
                        let prop = Prop { id: n, model, scale: 1.0, pos: up(p, city.ground(p) + lift), yaw: yaw + r.range(-0.25, 0.25), kind, usage: "workshop".into() };
                        put(chunks, p, Outdoor::Prop(prop, Some((half, h))));
                    }
                }
                t += 2.0;
            }
        }
    }
    // Mapped street trees, plus garden and park trees (common all over the old town).
    let mut trees: Vec<Vec2> = city.trees.iter().map(v).collect();
    for b in &city.buildings {
        if r.chance(0.3) {
            trees.push(b.centre + Vec2::from_angle(r.range(0.0, 6.28)) * (b.area.sqrt() * 0.7 + r.range(2.0, 6.0)));
        }
    }
    for park in &city.parks {
        let q: Vec<Vec2> = park.iter().map(v).collect();
        for _ in 0..(area(&q) / 420.0) as usize {
            trees.push(*r.pick(&q) * 0.5 + *r.pick(&q) * 0.5 + Vec2::new(r.range(-15.0, 15.0), r.range(-15.0, 15.0)));
        }
    }
    for p in trees {
        if free(p) && cover.at(p).x < 0.3 && cover.at(p).y < 0.5 {
            put(chunks, p, Outdoor::Tree { p, size: r.range(0.7, 1.3) });
        }
    }
}

fn outdoor(o: &Outdoor, city: &City, blast: &Blast, out: &mut Built) {
    match o {
        Outdoor::Lamp { p, yaw, state } => {
            let y = city.ground(*p);
            let c = Vec3::splat(0.5);
            let away = (*p - blast.zero).normalize();
            let side = Vec2::new(yaw.sin(), yaw.cos());
            if *state > 6.0 {
                // flattened, pointing away from the blast
                out.g(Mat::Rust).bar(up(*p, y + 0.1), up(*p + away * 6.5, city.ground(*p + away * 6.5) + 0.15), 0.07, c);
                return;
            }
            let lean = away * (state / 6.0).powi(2) * 2.5;
            let top = up(*p + lean, y + 6.5);
            out.g(Mat::Rust).bar(up(*p, y - 0.3), top, 0.07, c);
            out.g(Mat::Rust).bar(top, top + up(side * 1.4, 0.15), 0.04, c);
            out.g(Mat::Rust).block(top + up(side * 1.5, 0.1), Vec3::new(0.12, 0.06, 0.3), Quat::from_rotation_y(*yaw), c);
            out.shapes.push(Shape::Box { at: *p, half: Vec2::splat(0.08), rot: Vec2::X, y0: y - 0.3, y1: y + 5.0 });
        }
        Outdoor::Tree { p, size } => {
            let y = city.ground(*p) - 0.2;
            let psi = overpressure(p.distance(blast.zero));
            let away = (*p - blast.zero).normalize();
            let mut r = Rng::new(p.x.to_bits() as u64 ^ (p.y.to_bits() as u64) << 20);
            // Trees blow over at roughly 5 psi; below that they lean.
            let dir = if psi * r.range(0.7, 1.3) > 6.0 { up(away, 0.06) } else { up(away * psi * 0.05, 1.0) }.normalize();
            let c = Vec3::new(0.2, 0.17, 0.14) * if psi > 4.0 { 0.45 } else { 1.0 };
            branch(out.g(Mat::Planks), &mut r, up(*p, y), dir, 2.4 * size, 0.1 * size, 3, c);
            if dir.y > 0.5 {
                out.shapes.push(Shape::Box { at: *p, half: Vec2::splat(0.12), rot: Vec2::X, y0: y, y1: y + 4.0 });
            }
        }
        Outdoor::Prop(p, solid) => {
            if let Some((half, h)) = solid {
                out.shapes.push(Shape::Box { at: p.pos.xz(), half: *half, rot: yaw_rot(p.yaw), y0: p.pos.y - 0.3, y1: p.pos.y + h });
            }
            out.props.push(p.clone());
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn branch(g: &mut Geo, r: &mut Rng, a: Vec3, dir: Vec3, len: f32, w: f32, depth: u32, c: Vec3) {
    let b = a + dir * len;
    g.bar(a, b, w, c);
    if depth == 0 {
        return;
    }
    for _ in 0..3 {
        let d = (dir + Vec3::new(r.range(-0.9, 0.9), r.range(-0.2, 0.6), r.range(-0.9, 0.9))).normalize();
        let (from, l) = (a.lerp(b, r.range(0.6, 1.0)), len * r.range(0.5, 0.75));
        branch(g, r, from, d, l, w * 0.5, depth - 1, c);
    }
}

fn lamp(p: Vec3, color: Color, intensity: f32) -> impl Bundle {
    (PointLight { color, intensity, range: 14.0, ..default() }, Transform::from_translation(p))
}

fn dist_to_chunk(p: Vec2, c: IVec2) -> f32 {
    let lo = c.as_vec2() * CHUNK;
    p.distance(p.clamp(lo, lo + CHUNK))
}

fn stream(
    mut cmd: Commands,
    mut chunks: ResMut<Chunks>,
    mut solids: ResMut<Solids>,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Res<Mats>,
    city: Res<City>,
    (blast, cover): (Res<Blast>, Res<Cover>),
    player: Res<Player>,
) {
    let p = player.pos.xz();
    let chunks = &mut *chunks;
    let mut next: Option<(f32, IVec2)> = None;
    for (&c, info) in chunks.map.iter_mut() {
        let d = dist_to_chunk(p, c);
        if d > NEAR + 25.0 {
            if let Some(es) = info.near.take() {
                es.into_iter().for_each(|e| cmd.entity(e).despawn());
                solids.remove_chunk(chunk_id(c));
                info.props.retain(|p| p.id >> 40 == 1); // landmark props are permanent
                if let Some(f) = info.far {
                    cmd.entity(f).insert(Visibility::Inherited);
                }
            }
        } else if d < NEAR && info.near.is_none() && next.is_none_or(|n| d < n.0) {
            next = Some((d, c));
        }
    }
    chunks.settled = next.is_none();
    // One chunk per frame keeps the hitch small.
    let Some((_, c)) = next else { return };
    let info = chunks.map.get_mut(&c).unwrap();
    let mut b = Built::default();
    for &i in &info.buildings {
        Plan::new(&city, &blast, i).near(&city, &blast, &cover, &mut b);
    }
    for o in &info.outdoor {
        outdoor(o, &city, &blast, &mut b);
    }
    for s in &info.scenes {
        details::build(s, &city, &blast, &mut b);
    }
    details::clutter(c, &city, &blast, &cover, &mut b);
    b.shapes.into_iter().for_each(|s| solids.add(chunk_id(c), s));
    let mut ents: Vec<Entity> = b.geo.into_iter().enumerate().filter(|(_, g)| !g.is_empty()).map(|(m, g)| cmd.spawn((Mesh3d(meshes.add(g.mesh())), MeshMaterial3d(mats.near[m].clone()))).id()).collect();
    ents.extend(b.small.into_iter().enumerate().filter(|(_, g)| !g.is_empty()).map(|(m, g)| cmd.spawn((Mesh3d(meshes.add(g.mesh())), MeshMaterial3d(mats.near[m].clone()), NotShadowCaster)).id()));
    ents.extend(b.lights.into_iter().map(|(p, color, intensity)| cmd.spawn(lamp(p, color, intensity)).id()));
    info.near = Some(ents);
    info.props.extend(b.props);
    if let Some(f) = info.far {
        cmd.entity(f).insert(Visibility::Hidden);
    }
}

/// Furniture and loot models exist only close to the player.
fn props(mut cmd: Commands, mut chunks: ResMut<Chunks>, assets: Res<AssetServer>, player: Res<Player>, time: Res<Time>, mut wait: Local<f32>, q: Query<(Entity, &PropEnt)>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.2;
    let chunks = &mut *chunks;
    for (e, p) in &q {
        if p.0.pos.distance(player.pos) > PROPS + 8.0 || chunks.taken.contains(&p.0.id) {
            cmd.entity(e).despawn();
            chunks.live.remove(&p.0.id);
        }
    }
    for (c, info) in &chunks.map {
        if dist_to_chunk(player.pos.xz(), *c) > PROPS {
            continue;
        }
        for p in &info.props {
            if p.pos.distance(player.pos) < PROPS && !chunks.taken.contains(&p.id) && !chunks.live.contains_key(&p.id) {
                let e = cmd
                    .spawn((
                        SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{}.glb", p.model)))),
                        Transform::from_translation(p.pos).with_rotation(Quat::from_rotation_y(p.yaw)).with_scale(Vec3::splat(p.scale)),
                        PropEnt(p.clone()),
                    ))
                    .id();
                chunks.live.insert(p.id, e);
            }
        }
    }
}

fn sky_follows(player: Res<Player>, mut q: Query<&mut Transform, With<Sky>>) {
    for mut t in &mut q {
        t.translation = player.pos.with_y(0.0);
    }
}

/// The JPEG loader makes no mipmaps, and tiling ground textures shimmer badly without them.
fn build_mips(mut ev: MessageReader<AssetEvent<Image>>, mut need: ResMut<NeedMips>, mut images: ResMut<Assets<Image>>) {
    for e in ev.read() {
        let AssetEvent::Added { id } = e else { continue };
        if !need.0.remove(id) {
            continue;
        }
        let Some(img) = images.get_mut(*id) else { continue };
        let (mut w, mut h) = (img.width() as usize, img.height() as usize);
        let Some(data) = img.data.as_mut() else { continue };
        if data.len() != w * h * 4 {
            continue;
        }
        let (mut prev, mut levels) = (data.clone(), 1);
        while w > 1 && h > 1 {
            let (nw, nh) = (w / 2, h / 2);
            let mut next = Vec::with_capacity(nw * nh * 4);
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let at = |dx: usize, dy: usize| prev[((y * 2 + dy) * w + x * 2 + dx) * 4 + c] as u32;
                        next.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                    }
                }
            }
            data.extend_from_slice(&next);
            (prev, w, h) = (next, nw, nh);
            levels += 1;
        }
        img.texture_descriptor.mip_level_count = levels;
    }
}

fn image(w: u32, h: u32, repeat: bool, f: impl Fn(f32, f32) -> Vec3) -> Image {
    let mut d = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let c = f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
            d.extend([c.x as u8, c.y as u8, c.z as u8, 255]);
        }
    }
    let mut i = Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, d, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    if repeat {
        i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
    }
    i
}
/// One wall panel with a dark window, for distant buildings. The margin is plain wall.
fn facade_image() -> Image {
    image(64, 64, true, |u, v| if (0.26..0.74).contains(&u) && (0.23..0.68).contains(&v) { Vec3::splat(0.1) } else { Vec3::splat(0.95) })
}
/// Heavy, sickly overcast that fades into the fog colour at the horizon.
fn sky_image() -> Image {
    let fog = FOG.to_srgba().to_vec3();
    image(1024, 512, false, |u, v| {
        let (a, e) = (u * std::f32::consts::TAU, (0.5 - v) * std::f32::consts::PI);
        let d = Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos());
        let q = d.xz() / (d.y.max(0.0) + 0.12);
        let n: f32 = (0..5).map(|o| noise(q * 0.9 * 2f32.powi(o) + o as f32 * 17.0, 50 + o as u64) * 0.5f32.powi(o + 1)).sum();
        let cloud = Vec3::new(0.36, 0.37, 0.33).lerp(Vec3::new(0.72, 0.7, 0.58), ((n - 0.32) * 2.6).clamp(0.0, 1.0));
        fog.lerp(cloud, (d.y * 4.5 - 0.1).clamp(0.0, 1.0))
    })
}

impl Chunks {
    /// Put the pump controller on the floor of Harpa.
    pub fn add_quest_item(&mut self, city: &City) {
        let b = city.buildings.iter().find(|b| b.name.as_deref() == Some("Harpa")).expect("Harpa");
        let p = up(b.centre, b.base + 0.14);
        self.map.entry(chunk_of(b.centre)).or_default().props.push(item_prop((1 << 40) + 99, Item::PumpController, p, 0.4));
    }
}
