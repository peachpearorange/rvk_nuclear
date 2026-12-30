//! The renderer: sun shadows, one lit pass, sky and UI. Knows nothing about the game.
use crate::geo::*;
use crate::prelude::*;
use crate::ui::{Atlas, UiVert};
use crate::weather::Air;
use wgpu::util::DeviceExt;
use wgpu::*;

const SHADOW: u32 = 2048;
const SPLITS: [f32; 3] = [14.0, 45.0, 130.0];
pub const MAX_LIGHTS: usize = 16;
/// Half the width of the map of roofs, metres.
const ROOF: f32 = 64.0;
/// Raindrops and snowflakes around the camera, at the most.
const FALL: f32 = 7000.0;
/// World geometry is drawn or skipped in squares this wide, metres.
const CELL: f32 = 20.0;
/// Beyond this the ground is drawn coarsely.
const FINE: f32 = 150.0;
/// And how far the cars and trees of distant streets have more than a few triangles.
const SMALL: f32 = 450.0;
/// The nearest shadows are drawn anew every frame, the others at least once in so many.
const KEEP: [u32; 3] = [1, 3, 8];
const DEPTH: TextureFormat = TextureFormat::Depth32Float;

/// Index ranges end at: closed, two-sided, then the same again for things too small to cast shadows.
struct Buffers {
    v: Buffer,
    i: Buffer,
    ends: [u32; 4],
    centre: Vec3,
    radius: f32,
}
/// Triangles of one square: which indices, and the box around them.
struct Cell {
    part: usize,
    /// Leaves are cut out of their texture, which walls need not wait for.
    leaf: bool,
    from: u32,
    to: u32,
    lo: Vec3,
    hi: Vec3,
}
/// What a static mesh is of. Some come in two versions, for near and far.
#[derive(Clone, Copy, PartialEq)]
pub enum Of {
    Things,
    /// Parts 0 and 1.
    Ground,
    /// Cars, trees and lamps of distant streets, parts 1 and 3.
    Dots,
}
struct Static {
    b: Buffers,
    cells: Vec<Cell>,
    of: Of,
    shown: bool,
    shadow: bool,
}
struct Model {
    b: Buffers,
    bones: Buffer,
    /// Another model that is good enough for its shadow.
    coarse: Option<usize>,
}
/// A mesh whose vertices follow bones; `bone` is (first, second, share of the second).
#[derive(Default, Clone)]
pub struct Rigged {
    pub geo: Geo,
    pub bone: Vec<[u8; 4]>,
    /// Clay is meshed this many times coarser. At least 1.
    pub detail: f32,
}

#[derive(Clone, Copy)]
pub struct Light {
    pub at: Vec3,
    /// Colour times strength, in the shader's units: sunlight is about 6.
    pub color: Vec3,
    pub range: f32,
    /// Shines only where the camera points.
    pub torch: bool,
}
/// Smoke, sparks, flashes, drops and bullet holes.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, serde::Serialize, serde::Deserialize)]
pub struct Sprite {
    pub pos: Vec3,
    pub size: f32,
    /// Half the length of a streak, or the way a hole or a stain faces.
    pub axis: Vec3,
    /// As in `fs_sprite`: 0 smoke, 1 streak, 2 flash, 3 hole, 4 drop, 6 soot, 7 blood, 8 footprint.
    pub kind: f32,
    pub color: Vec4,
}
pub struct Item {
    model: usize,
    first: u32,
    bones: u32,
    centre: Vec3,
    radius: f32,
    /// Casts a shadow but isn't seen itself.
    pub ghost: bool,
}
/// What to draw this frame.
#[derive(Default)]
pub struct Scene {
    pub eye: Vec3,
    pub turn: Quat,
    /// Vertical, radians.
    pub fov: f32,
    pub map: crate::city::Area,
    pub lights: Vec<Light>,
    /// Rigid models where they stand.
    pub props: Vec<(usize, Mat4, Vec3)>,
    pub items: Vec<Item>,
    pub mats: Vec<Mat4>,
    pub sprites: Vec<Sprite>,
    pub air: Air,
    /// Out of focus.
    pub blur: bool,
}
impl Scene {
    /// Draw a model with one matrix per bone.
    pub fn add(&mut self, model: usize, at: Vec3, reach: f32, bones: &[Mat4], tint: Vec3) {
        self.items.push(Item { model, first: self.mats.len() as u32, bones: bones.len() as u32, centre: at, radius: reach, ghost: false });
        self.mats.extend(bones.iter().map(|m| {
            let mut t = m.transpose();
            // The fourth component is available for expression weights.
            t.w_axis = tint.extend(0.0);
            t
        }));
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameData {
    clip: Mat4,
    unclip: Mat4,
    shadow: [Mat4; 3],
    splits: Vec4,
    eye: Vec4,
    ahead: Vec4,
    map: Vec4,
    lights: [[Vec4; 2]; MAX_LIGHTS],
    roof: Mat4,
    air: Air,
}

struct Pipes {
    world: RenderPipeline,
    world_open: RenderPipeline,
    ground: RenderPipeline,
    model: RenderPipeline,
    model_open: RenderPipeline,
    hair: RenderPipeline,
    sky: RenderPipeline,
    sprite: RenderPipeline,
    fall: RenderPipeline,
    shadow_world: RenderPipeline,
    shadow_model: RenderPipeline,
    leaf: RenderPipeline,
    shadow_leaf: RenderPipeline,
    ui: RenderPipeline,
    gather: RenderPipeline,
    lay: RenderPipeline,
    blur: RenderPipeline,
}
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub struct Gfx {
    device: Device,
    queue: Queue,
    surface: Option<Surface<'static>>,
    config: SurfaceConfiguration,
    samples: u32,
    colour: TextureView,
    depth: TextureView,
    /// Darkness in the crevices at half size, what it is made from, and how it is laid on.
    crevice: (TextureView, [BindGroup; 2]),
    /// The picture before it is blurred, and for reading it.
    sharp: (TextureView, BindGroup),
    crevice_layouts: [BindGroupLayout; 2],
    view: Buffer,
    /// Stand-in for the window when there is none.
    offscreen: Option<Texture>,
    pipes: Pipes,
    frame: Buffer,
    frame_bind: BindGroup,
    insts: Buffer,
    insts_bind: BindGroup,
    insts_layout: BindGroupLayout,
    shadow_layers: Vec<TextureView>,
    cascades: Buffer,
    cascade_bind: BindGroup,
    cut_bind: BindGroup,
    ui_bind: BindGroup,
    ui_size: Buffer,
    font: Texture,
    mask: Texture,
    ui_verts: Buffer,
    sprites: Buffer,
    /// The sun shadows as last drawn: middle, matrix and age in frames; None when something was built since.
    sun_at: [Option<(Vec3, Mat4, u32)>; 3],
    /// Where the map of roofs was last drawn; None when something was built since.
    roof_at: Option<Vec3>,
    statics: Vec<Option<Static>>,
    models: Vec<Model>,
    /// For measuring: models in view, their triangles, and those in the shadow maps drawn with them.
    pub drawn: [usize; 3],
}

impl Gfx {
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }
    /// Pass no window to draw off screen.
    pub async fn new(window: Option<SurfaceTarget<'static>>, w: u32, h: u32, mask: &Pixels, map: &Pixels) -> Gfx {
        let instance = Instance::new(&InstanceDescriptor { backends: Backends::PRIMARY, ..Default::default() });
        let surface = window.map(|w| instance.create_surface(w).expect("surface"));
        let adapter = instance.request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, compatible_surface: surface.as_ref(), ..Default::default() }).await.expect("no graphics card found");
        let (device, queue) = adapter.request_device(&DeviceDescriptor { required_limits: Limits { max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d, max_buffer_size: adapter.limits().max_buffer_size, ..Limits::default() }, ..Default::default() }).await.expect("graphics device");
        // Colours are encoded in the shaders, so the target must not do it again.
        let format = surface.as_ref().map_or(TextureFormat::Rgba8Unorm, |s| s.get_capabilities(&adapter).formats[0].remove_srgb_suffix());
        let config = SurfaceConfiguration { usage: TextureUsages::RENDER_ATTACHMENT, format, width: w.max(1), height: h.max(1), present_mode: PresentMode::AutoVsync, desired_maximum_frame_latency: 2, alpha_mode: CompositeAlphaMode::Auto, view_formats: vec![] };
        let samples = 4;

        // ---- textures
        // Statics, or the compiler may put them in twice.
        static LEAVES: &[u8] = include_bytes!("../assets/textures/leaves.png");
        static TEX: [(&[u8], &[u8]); 10] = {
            macro_rules! t {
                ($c:literal, $n:literal) => {
                    (include_bytes!(concat!("../assets/textures/", $c, "_col.jpg")), include_bytes!(concat!("../assets/textures/", $n, "_nor.jpg")))
                };
            }
            [t!("plaster", "plaster"), t!("iron", "iron"), t!("concrete", "concrete"), t!("planks", "planks"), t!("floor", "floor"), t!("rust", "rust"), t!("rubble", "rubble"), t!("road", "rubble"), t!("asphalt", "rubble"), t!("ground", "rubble")]
        };
        let mut cols: Vec<Pixels> = TEX.iter().map(|t| jpeg(t.0)).collect();
        let nors: Vec<Pixels> = TEX[..7].iter().map(|t| jpeg(t.1)).collect();
        cols.iter_mut().enumerate().for_each(|(i, c)| crate::relief::sink(c, nors.get(i)));
        cols.push(png(LEAVES));
        let cols = texture(&device, &queue, &cols, TextureFormat::Rgba8UnormSrgb, true);
        let nors = texture(&device, &queue, &nors, TextureFormat::Rgba8Unorm, true);
        let mask = texture(&device, &queue, std::slice::from_ref(mask), TextureFormat::Rgba8Unorm, false);
        let map = texture(&device, &queue, std::slice::from_ref(map), TextureFormat::Rgba8Unorm, false);
        let array = |t: &Texture| t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
        let flat = |t: &Texture| t.create_view(&Default::default());
        let lin = FilterMode::Linear;
        let tile = device.create_sampler(&SamplerDescriptor { address_mode_u: AddressMode::Repeat, address_mode_v: AddressMode::Repeat, mag_filter: lin, min_filter: lin, mipmap_filter: lin, anisotropy_clamp: 8, ..Default::default() });
        let smooth = device.create_sampler(&SamplerDescriptor { address_mode_u: AddressMode::Repeat, mag_filter: lin, min_filter: lin, ..Default::default() });
        let compare = device.create_sampler(&SamplerDescriptor { mag_filter: lin, min_filter: lin, compare: Some(CompareFunction::LessEqual), ..Default::default() });
        let shadow = device.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: SHADOW, height: SHADOW, depth_or_array_layers: 4 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: DEPTH, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[] });
        let shadow_layers = (0..4).map(|i| shadow.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2), base_array_layer: i, array_layer_count: Some(1), ..Default::default() })).collect();

        // ---- bindings
        let entry = |binding, visibility, ty| BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let layout = |e: &[BindGroupLayoutEntry]| device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: e });
        let (vs, fs, both) = (ShaderStages::VERTEX, ShaderStages::FRAGMENT, ShaderStages::VERTEX_FRAGMENT);
        let uniform = |dynamic| BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: if dynamic { std::num::NonZeroU64::new(64) } else { None } };
        let tex = |d, s| BindingType::Texture { sample_type: s, view_dimension: d, multisampled: false };
        let (d2, d2a, fl) = (TextureViewDimension::D2, TextureViewDimension::D2Array, TextureSampleType::Float { filterable: true });
        let samp = |t| BindingType::Sampler(t);
        let filt = SamplerBindingType::Filtering;
        let frame_layout = layout(&[
            entry(0, both, uniform(false)),
            entry(1, both, tex(d2a, TextureSampleType::Depth)),
            entry(2, both, samp(SamplerBindingType::Comparison)),
            entry(3, fs, samp(filt)),
            entry(4, fs, samp(filt)),
            entry(5, fs, tex(d2a, fl)),
            entry(6, fs, tex(d2a, fl)),
            entry(7, fs, tex(d2, fl)),
        ]);
        let insts_layout = layout(&[entry(0, vs, BindingType::Buffer { ty: BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None })]);
        let cascade_layout = layout(&[entry(0, vs, uniform(true))]);
        let ui_layout = layout(&[entry(0, vs, uniform(false)), entry(1, fs, samp(filt)), entry(2, fs, tex(d2, fl)), entry(3, fs, tex(d2, fl))]);
        let buf = |size, usage| device.create_buffer(&BufferDescriptor { label: None, size, usage: usage | BufferUsages::COPY_DST, mapped_at_creation: false });
        let frame = buf(size_of::<FrameData>() as u64, BufferUsages::UNIFORM);
        let cascades = buf(4 * 256, BufferUsages::UNIFORM);
        let ui_size = buf(16, BufferUsages::UNIFORM);
        let bind = |layout: &BindGroupLayout, r: &[BindingResource]| device.create_bind_group(&BindGroupDescriptor { label: None, layout, entries: &r.iter().enumerate().map(|(i, r)| BindGroupEntry { binding: i as u32, resource: r.clone() }).collect::<Vec<_>>() });
        use BindingResource::{Sampler as S, TextureView as T};
        let frame_bind = bind(
            &frame_layout,
            &[
                frame.as_entire_binding(),
                T(&shadow.create_view(&TextureViewDescriptor { dimension: Some(d2a), ..Default::default() })),
                S(&compare),
                S(&tile),
                S(&smooth),
                T(&array(&cols)),
                T(&array(&nors)),
                T(&flat(&mask)),
            ],
        );
        let cascade_bind = bind(&cascade_layout, &[BindingResource::Buffer(BufferBinding { buffer: &cascades, offset: 0, size: std::num::NonZeroU64::new(64) })]);
        let insts = buf(64 * 1024, BufferUsages::STORAGE);
        let insts_bind = bind(&insts_layout, &[insts.as_entire_binding()]);
        let font = device.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: Atlas::SIZE, height: Atlas::SIZE, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: TextureFormat::R8Unorm, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[] });
        let ui_bind = bind(&ui_layout, &[ui_size.as_entire_binding(), S(&smooth), T(&flat(&font)), T(&flat(&map))]);

        // ---- pipelines
        let shader = device.create_shader_module(ShaderModuleDescriptor { label: Some("world"), source: ShaderSource::Wgsl(include_str!("shaders/world.wgsl").into()) });
        let ui_shader = device.create_shader_module(ShaderModuleDescriptor { label: Some("ui"), source: ShaderSource::Wgsl(include_str!("shaders/ui.wgsl").into()) });
        let vert = VertexBufferLayout { array_stride: size_of::<Vertex>() as u64, step_mode: VertexStepMode::Vertex, attributes: &vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Snorm8x4, 3 => Float32x2, 4 => Unorm8x4] };
        let bone = VertexBufferLayout { array_stride: 4, step_mode: VertexStepMode::Vertex, attributes: &vertex_attr_array![5 => Uint8x4] };
        let pl = |g: &[&BindGroupLayout]| device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: g, push_constant_ranges: &[] });
        let main_layout = pl(&[&frame_layout, &insts_layout]);
        // Shadows need nothing of the frame but the shape of leaves.
        let cut = layout(&[entry(3, fs, samp(filt)), entry(5, fs, tex(d2a, fl))]);
        let cut_bind = device.create_bind_group(&BindGroupDescriptor { label: None, layout: &cut, entries: &[BindGroupEntry { binding: 3, resource: S(&tile) }, BindGroupEntry { binding: 5, resource: T(&array(&cols)) }] });
        let shadow_layout = pl(&[&cut, &insts_layout, &cascade_layout]);
        let ui_pl = pl(&[&ui_layout]);
        let sprite = VertexBufferLayout { array_stride: size_of::<Sprite>() as u64, step_mode: VertexStepMode::Instance, attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32, 4 => Float32x4] };
        let make = |v: &str, f: &str, buffers: &[VertexBufferLayout], cull: bool, depth: bool| {
            // Sprites are laid over what is there, or added to it.
            let blend = (f == "fs_sprite").then_some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(v),
                layout: Some(&main_layout),
                vertex: VertexState { module: &shader, entry_point: Some(v), compilation_options: Default::default(), buffers },
                primitive: PrimitiveState { cull_mode: cull.then_some(Face::Back), ..Default::default() },
                // Depth runs from 1 at the eye to 0 far away, which keeps distant walls from flickering.
                depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: depth, depth_compare: if depth { CompareFunction::Greater } else { CompareFunction::GreaterEqual }, stencil: Default::default(), bias: Default::default() }),
                // The alpha of leaves says how much of the pixel they cover.
                multisample: MultisampleState { count: samples, alpha_to_coverage_enabled: matches!(f, "fs_leaf" | "fs_hair"), ..Default::default() },
                fragment: Some(FragmentState { module: &shader, entry_point: Some(f), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format, blend, write_mask: if matches!(f, "fs_leaf" | "fs_hair") { ColorWrites::COLOR } else { ColorWrites::ALL } })] }),
                multiview: None,
                cache: None,
            })
        };
        let make_shadow = |v: &str, f: Option<&str>, buffers: &[VertexBufferLayout]| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(v),
                layout: Some(&shadow_layout),
                vertex: VertexState { module: &shader, entry_point: Some(v), compilation_options: Default::default(), buffers },
                primitive: Default::default(),
                depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: true, depth_compare: CompareFunction::Less, stencil: Default::default(), bias: DepthBiasState { constant: 2, slope_scale: 1.5, clamp: 0.0 } }),
                multisample: Default::default(),
                fragment: f.map(|f| FragmentState { module: &shader, entry_point: Some(f), compilation_options: Default::default(), targets: &[] }),
                multiview: None,
                cache: None,
            })
        };
        // Darkness in the crevices: gathered from depth, then laid over the picture.
        let deep = entry(1, fs, BindingType::Texture { sample_type: TextureSampleType::Depth, view_dimension: d2, multisampled: true });
        let crevice_layouts = [layout(&[entry(0, fs, uniform(false)), deep]), layout(&[entry(0, fs, uniform(false)), deep, entry(2, fs, tex(d2, TextureSampleType::Float { filterable: false }))])];
        let crevice_shader = device.create_shader_module(ShaderModuleDescriptor { label: Some("crevice"), source: ShaderSource::Wgsl(include_str!("shaders/crevice.wgsl").into()) });
        let times = BlendComponent { src_factor: BlendFactor::Dst, dst_factor: BlendFactor::Zero, operation: BlendOperation::Add };
        let whole = |f: &str, l: &BindGroupLayout, format, blend| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(f),
                layout: Some(&pl(&[l])),
                vertex: VertexState { module: &crevice_shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState { module: &crevice_shader, entry_point: Some(f), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format, blend, write_mask: ColorWrites::ALL })] }),
                multiview: None,
                cache: None,
            })
        };
        let view = buf(16, BufferUsages::UNIFORM);
        let (w1, m1) = (std::slice::from_ref(&vert), [vert.clone(), bone]);
        let pipes = Pipes {
            gather: whole("gather", &crevice_layouts[0], TextureFormat::Rg16Float, None),
            lay: whole("lay", &crevice_layouts[1], format, Some(BlendState { color: times, alpha: times })),
            blur: whole("blur", &crevice_layouts[1], format, None),
            world: make("vs_world", "fs_world", w1, true, true),
            world_open: make("vs_world", "fs_world", w1, false, true),
            ground: make("vs_world", "fs_ground", w1, true, true),
            model: make("vs_model", "fs_world", &m1, true, true),
            model_open: make("vs_model", "fs_world", &m1, false, true),
            hair: make("vs_model", "fs_hair", &m1, false, true),
            sky: make("vs_sky", "fs_sky", &[], false, false),
            sprite: make("vs_sprite", "fs_sprite", &[sprite], false, false),
            fall: make("vs_fall", "fs_sprite", &[], false, false),
            shadow_world: make_shadow("vs_shadow_world", None, w1),
            shadow_model: make_shadow("vs_shadow_model", None, &m1),
            leaf: make("vs_world", "fs_leaf", w1, false, true),
            shadow_leaf: make_shadow("vs_shadow_leaf", Some("fs_shadow_leaf"), w1),
            ui: device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("ui"),
                layout: Some(&ui_pl),
                vertex: VertexState { module: &ui_shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[VertexBufferLayout { array_stride: size_of::<UiVert>() as u64, step_mode: VertexStepMode::Vertex, attributes: &vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4, 3 => Uint32] }] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState { module: &ui_shader, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format, blend: Some(BlendState::ALPHA_BLENDING), write_mask: ColorWrites::ALL })] }),
                multiview: None,
                cache: None,
            }),
        };
        let ui_verts = buf(4096 * size_of::<UiVert>() as u64, BufferUsages::VERTEX);
        let sprites = buf(512 * size_of::<Sprite>() as u64, BufferUsages::VERTEX);
        let (colour, depth) = targets(&device, &config, samples);
        let crevice = crevices(&device, &config, &crevice_layouts, &view, &depth);
        let sharp = sharps(&device, &config, &crevice_layouts[1], &view, &depth);
        let mut g = Gfx { sharp, device, queue, surface, config, samples, colour, depth, crevice, crevice_layouts, view, offscreen: None, pipes, frame, frame_bind, insts, insts_bind, insts_layout, shadow_layers, cascades, cascade_bind, cut_bind, ui_bind, ui_size, font, mask, ui_verts, sprites, sun_at: [None; 3], roof_at: None, statics: vec![], models: vec![], drawn: [0; 3] };
        g.resize(w, h);
        g
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        let max = self.device.limits().max_texture_dimension_2d;
        (self.config.width, self.config.height) = (w.clamp(1, max), h.clamp(1, max));
        match &self.surface {
            Some(s) => s.configure(&self.device, &self.config),
            None => self.offscreen = Some(self.device.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: self.config.format, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, view_formats: &[] })),
        }
        (self.colour, self.depth) = targets(&self.device, &self.config, self.samples);
        self.crevice = crevices(&self.device, &self.config, &self.crevice_layouts, &self.view, &self.depth);
        self.sharp = sharps(&self.device, &self.config, &self.crevice_layouts[1], &self.view, &self.depth);
    }

    fn buffers(&self, parts: [&Geo; 4]) -> Buffers {
        let mut v: Vec<Vertex> = Vec::with_capacity(parts.iter().map(|g| g.v.len()).sum());
        let mut idx: Vec<u32> = Vec::with_capacity(parts.iter().map(|g| g.idx.len()).sum());
        let mut ends = [0; 4];
        for (g, e) in parts.iter().zip(&mut ends) {
            let k = v.len() as u32;
            v.extend_from_slice(&g.v);
            idx.extend(g.idx.iter().map(|i| i + k));
            *e = idx.len() as u32;
        }
        let (lo, hi) = v.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), v| (l.min(v.pos.into()), h.max(v.pos.into())));
        // Never in view when there is nothing to draw.
        let radius = if v.is_empty() { f32::NEG_INFINITY } else { (hi - lo).length() / 2.0 };
        let make = |contents: &[u8], usage| self.device.create_buffer_init(&util::BufferInitDescriptor { label: None, contents, usage });
        Buffers { v: make(bytemuck::cast_slice(&v), BufferUsages::VERTEX), i: make(bytemuck::cast_slice(&idx), BufferUsages::INDEX), ends, centre: (lo + hi) / 2.0, radius }
    }
    /// Upload world geometry: closed and two-sided surfaces, then those that cast no shadow. Returns a handle.
    /// For ground: the fine one, then the coarse one.
    pub fn add_static(&mut self, parts: [&Geo; 4], of: Of, shadow: bool) -> usize {
        let mut cells: Vec<Cell> = vec![];
        let mut start = 0;
        // Ground and the shells of distant streets are small enough as they come.
        let size = if of == Of::Ground || parts[0].is_empty() { 1e6 } else { CELL };
        let sorted: Vec<Geo> = parts
            .iter()
            .enumerate()
            .map(|(part, g)| {
                let mut tri: Vec<((bool, i32, i32), [u32; 3])> = g.idx.chunks_exact(3).map(|t| {
                    let c = ((Vec3::from(g.v[t[0] as usize].pos) + Vec3::from(g.v[t[1] as usize].pos) + Vec3::from(g.v[t[2] as usize].pos)).xz() / 3.0 / size + if size > CELL { 0.5 } else { 0.0 }).floor().as_ivec2();
                    ((g.v[t[0] as usize].col[3] == Mat::Leaf as u8, c.x, c.y), [t[0], t[1], t[2]])
                }).collect();
                tri.sort_by_key(|t| t.0);
                for same in tri.chunk_by(|a, b| a.0 == b.0) {
                    let (lo, hi) = same.iter().flat_map(|t| t.1).fold((Vec3::MAX, Vec3::MIN), |(l, h), i| (l.min(g.v[i as usize].pos.into()), h.max(g.v[i as usize].pos.into())));
                    let to = start + same.len() as u32 * 3;
                    cells.push(Cell { part, leaf: same[0].0.0, from: start, to, lo, hi });
                    start = to;
                }
                Geo { v: g.v.clone(), idx: tri.iter().flat_map(|t| t.1).collect(), ..default() }
            })
            .collect();
        let s = Some(Static { b: self.buffers([&sorted[0], &sorted[1], &sorted[2], &sorted[3]]), cells, of, shown: true, shadow });
        (self.roof_at, self.sun_at) = (None, [None; 3]);
        match self.statics.iter().position(|s| s.is_none()) {
            Some(i) => {
                self.statics[i] = s;
                i
            }
            None => {
                self.statics.push(s);
                self.statics.len() - 1
            }
        }
    }
    pub fn remove_static(&mut self, i: usize) {
        self.statics[i] = None;
        self.sun_at = [None; 3];
    }
    pub fn show_static(&mut self, i: usize, shown: bool) {
        self.statics[i].as_mut().unwrap().shown = shown;
        (self.roof_at, self.sun_at) = (None, [None; 3]);
    }
    /// Closed parts and two-sided parts of one model.
    pub fn add_model(&mut self, parts: &[Rigged; 2], coarse: Option<usize>) -> usize {
        // Hair comes last: it has a shader of its own.
        let (mut open, mut hair) = (parts[1].clone(), Rigged::default());
        if let Some(k) = open.geo.v.iter().position(|v| v.col[3] == Mat::Hair as u8) {
            let (is, not): (Vec<[u32; 3]>, Vec<[u32; 3]>) = open.geo.idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).partition(|t| open.geo.v[t[0] as usize].col[3] == Mat::Hair as u8);
            open.geo.idx = not.concat();
            hair.geo.idx = is.iter().flatten().map(|i| i - k as u32).collect();
            hair.geo.v = open.geo.v[k..].to_vec();
            hair.bone = open.bone[k..].to_vec();
        }
        let parts = [&parts[0], &open, &hair];
        let b = self.buffers([&parts[0].geo, &parts[1].geo, &parts[2].geo, &Geo::default()]);
        let bones: Vec<[u8; 4]> = parts.iter().flat_map(|p| p.bone.iter().copied().chain(std::iter::repeat([0; 4])).take(p.geo.v.len())).collect();
        let bones = self.device.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&bones), usage: BufferUsages::VERTEX });
        self.models.push(Model { b, bones, coarse });
        self.models.len() - 1
    }
    /// Bring part of the ground mask up to date.
    pub fn patch(&self, img: &Pixels, lo: UVec2, size: UVec2) {
        let px: Vec<u8> = (lo.y..lo.y + size.y).flat_map(|y| &img.rgba[((y * img.w + lo.x) * 4) as usize..][..size.x as usize * 4]).copied().collect();
        self.queue.write_texture(TexelCopyTextureInfo { texture: &self.mask, mip_level: 0, origin: Origin3d { x: lo.x, y: lo.y, z: 0 }, aspect: TextureAspect::All }, &px, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.x * 4), rows_per_image: None }, Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 });
    }
    pub fn render(&mut self, s: &mut Scene, ui: &[UiVert], atlas: &mut Atlas) {
        let (w, h) = self.size();
        for (m, t, tint) in std::mem::take(&mut s.props) {
            let b = &self.models[m].b;
            s.add(m, t.transform_point3(b.centre), b.radius * t.x_axis.length(), &[t], tint);
        }
        // ---- camera and shadow boxes
        let view = Mat4::from_rotation_translation(s.turn, s.eye).inverse();
        let aspect = w as f32 / h as f32;
        let clip = Mat4::perspective_infinite_reverse_rh(s.fov, aspect, 0.05) * view;
        let far_dir = Mat4::from_quat(s.turn) * Mat4::from_cols(Vec4::X * (s.fov / 2.0).tan() * aspect, Vec4::Y * (s.fov / 2.0).tan(), Vec4::NEG_Z, Vec4::ZERO);
        let turn = Mat4::look_to_rh(Vec3::ZERO, -s.air.to, Vec3::Y);
        let mut near = 0.0;
        let mut sun_old = [false; 3];
        let shadow = [0, 1, 2].map(|i| {
            let far = SPLITS[i];
            // Ball around this slice of the view, so its size never changes as you turn.
            let k = ((s.fov / 2.0).tan() * Vec2::new(aspect, 1.0).length()).powi(2);
            let mid = ((near + far) * (1.0 + k) / 2.0f32).min(far);
            // With a little room, so that the same shadows serve while you move.
            let (tight, room) = (((far - mid).powi(2) + far * far * k).sqrt(), if i == 0 { 1.0 } else { 1.05 });
            let r = tight * room;
            let c = turn.transform_point3(s.eye + s.turn * Vec3::NEG_Z * mid);
            near = far;
            if let Some((at, m, age)) = &mut self.sun_at[i] && *age + 1 < KEEP[i] && at.distance(c) < r - tight {
                *age += 1;
                sun_old[i] = true;
                return *m;
            }
            let texel = 2.0 * r / SHADOW as f32;
            let (x, y) = ((c.x / texel).round() * texel, (c.y / texel).round() * texel);
            let m = Mat4::orthographic_rh(x - r, x + r, y - r, y + r, -c.z - r - 120.0, -c.z + r) * turn;
            self.sun_at[i] = Some((c, m, 0));
            m
        });
        let mut lights = [[Vec4::ZERO; 2]; MAX_LIGHTS];
        for (o, l) in lights.iter_mut().zip(&s.lights) {
            *o = [l.at.extend(l.range), l.color.extend(l.torch as u32 as f32)];
        }
        let ahead = s.turn * Vec3::NEG_Z;
        // Seen from straight above, in steps so it is seldom drawn anew.
        let above = (s.eye / 8.0).round() * 8.0;
        let roof = Mat4::orthographic_rh(-ROOF, ROOF, -ROOF, ROOF, 0.0, 200.0) * Mat4::look_to_rh(above + Vec3::Y * 120.0, Vec3::NEG_Y, Vec3::NEG_Z);
        let roof_old = self.roof_at.replace(above) == Some(above);
        let data = FrameData { roof, air: s.air, clip, unclip: far_dir, shadow, splits: Vec3::from(SPLITS).extend(s.lights.len().min(MAX_LIGHTS) as f32), eye: s.eye.extend(0.0), ahead: ahead.extend(0.0), map: Vec4::from((s.map.lo, s.map.size())), lights };
        self.queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&data));
        let tan = (s.fov / 2.0).tan();
        self.queue.write_buffer(&self.view, 0, bytemuck::cast_slice(&[tan * aspect, tan, w as f32, h as f32]));
        let mut c = [0u8; 4 * 256];
        for (i, m) in shadow.iter().chain([&roof]).enumerate() {
            c[i * 256..i * 256 + 64].copy_from_slice(bytemuck::bytes_of(m));
        }
        self.queue.write_buffer(&self.cascades, 0, &c);

        // ---- which models show in each pass, equal ones side by side so they draw together
        let mut mats = s.mats.clone();
        let mut order: Vec<&Item> = s.items.iter().collect();
        order.sort_by_key(|i| i.model);
        let mut plan = |planes: &[Vec4], tiny: f32, shade: bool| -> Vec<(usize, u32, u32)> {
            let mut runs: Vec<(usize, u32, u32)> = vec![];
            for i in order.iter().filter(|i| i.radius > tiny && (shade || !i.ghost) && seen(planes, i.centre, i.radius)) {
                let model = self.models[i.model].coarse.filter(|_| shade).unwrap_or(i.model);
                if i.bones > 1 {
                    runs.push((model, i.first, 1));
                    continue;
                }
                let k = mats.len() as u32;
                mats.push(s.mats[i.first as usize]);
                match runs.last_mut() {
                    Some(r) if r.0 == model && r.1 + r.2 == k => r.2 += 1,
                    _ => runs.push((model, k, 1)),
                }
            }
            runs
        };
        let view_planes = planes(&clip, true);
        let main_runs = plan(&view_planes, 0.0, false);
        let shadow_planes = [shadow[0], shadow[1], shadow[2], roof].map(|m| planes(&m, false));
        let shadow_runs = [(0, 0.15), (1, 0.4), (2, 0.8)].map(|(k, tiny)| if sun_old[k] { vec![] } else { plan(&shadow_planes[k], tiny, true) });
        let tris = |runs: &[(usize, u32, u32)]| runs.iter().map(|r| self.models[r.0].b.ends[2] as usize / 3 * r.2 as usize).sum::<usize>();
        self.drawn = [main_runs.iter().map(|r| r.2 as usize).sum(), tris(&main_runs), shadow_runs.iter().map(|r| tris(r)).sum()];
        let bytes: &[u8] = bytemuck::cast_slice(&mats);
        if bytes.len() as u64 > self.insts.size() {
            self.insts = self.device.create_buffer(&BufferDescriptor { label: None, size: bytes.len() as u64 * 3 / 2 / 64 * 64, usage: BufferUsages::STORAGE | BufferUsages::COPY_DST, mapped_at_creation: false });
            self.insts_bind = self.device.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.insts_layout, entries: &[BindGroupEntry { binding: 0, resource: self.insts.as_entire_binding() }] });
        }
        self.queue.write_buffer(&self.insts, 0, bytes);

        let sb: &[u8] = bytemuck::cast_slice(&s.sprites);
        if sb.len() as u64 > self.sprites.size() {
            self.sprites = self.device.create_buffer(&BufferDescriptor { label: None, size: sb.len() as u64 * 2, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false });
        }
        self.queue.write_buffer(&self.sprites, 0, sb);

        // ---- UI
        for (x, y, w, h, px) in atlas.fresh.drain(..) {
            self.queue.write_texture(TexelCopyTextureInfo { texture: &self.font, mip_level: 0, origin: Origin3d { x, y, z: 0 }, aspect: TextureAspect::All }, &px, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: None }, Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        }
        let ub: &[u8] = bytemuck::cast_slice(ui);
        if ub.len() as u64 > self.ui_verts.size() {
            self.ui_verts = self.device.create_buffer(&BufferDescriptor { label: None, size: ub.len() as u64 * 2, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false });
        }
        self.queue.write_buffer(&self.ui_verts, 0, ub);
        self.queue.write_buffer(&self.ui_size, 0, bytemuck::cast_slice(&[w as f32, h as f32, 0.0, 0.0]));

        // ---- draw
        let far = |c: &Cell| s.eye.distance(s.eye.clamp(c.lo, c.hi));
        let right = |s: &Static, c: &Cell| match s.of {
            Of::Things => true,
            Of::Ground => (far(c) > FINE) == (c.part == 1),
            Of::Dots => (far(c) > SMALL) == (c.part == 3),
        };
        let shown = match &self.surface {
            Some(s) => match s.get_current_texture() {
                Ok(t) => Some(t),
                Err(_) => {
                    s.configure(&self.device, &self.config);
                    // The shadows planned above were never drawn.
                    (self.roof_at, self.sun_at) = (None, [None; 3]);
                    return;
                }
            },
            None => None,
        };
        let target = shown.as_ref().map_or_else(|| self.offscreen.as_ref().unwrap(), |t| &t.texture).create_view(&Default::default());
        let scene = if s.blur { &self.sharp.0 } else { &target };
        let mut enc = self.device.create_command_encoder(&Default::default());
        for (k, layer) in self.shadow_layers.iter().enumerate() {
            if if k == 3 { roof_old } else { sun_old[k] } {
                continue;
            }
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: layer, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }), stencil_ops: None }), ..Default::default() });
            p.set_bind_group(0, &self.cut_bind, &[]);
            p.set_bind_group(1, &self.insts_bind, &[]);
            p.set_bind_group(2, &self.cascade_bind, &[k as u32 * 256]);
            for (pipe, leaf) in [(&self.pipes.shadow_world, false), (&self.pipes.shadow_leaf, true)] {
                p.set_pipeline(pipe);
                for s in self.statics.iter().flatten().filter(|s| s.shown && s.shadow && seen(&shadow_planes[k], s.b.centre, s.b.radius)) {
                    s.b.set(&mut p);
                    // Neighbours in the buffer go together.
                    let mut run = 0..0;
                    for c in s.cells.iter().filter(|c| c.part < 2 && c.leaf == leaf && right(s, c) && boxed(&shadow_planes[k], c)) {
                        if c.from != run.end {
                            p.draw_indexed(run, 0, 0..1);
                            run = c.from..c.from;
                        }
                        run.end = c.to;
                    }
                    p.draw_indexed(run, 0, 0..1);
                }
            }
            p.set_pipeline(&self.pipes.shadow_model);
            for &(m, first, n) in shadow_runs.get(k).into_iter().flatten() {
                let m = &self.models[m];
                m.b.set(&mut p);
                p.set_vertex_buffer(1, m.bones.slice(..));
                p.draw_indexed(0..m.b.ends[2], 0, first..first + n);
            }
        }
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment { view: &self.colour, depth_slice: None, resolve_target: Some(scene), ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Discard } })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &self.depth, depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_bind_group(0, &self.frame_bind, &[]);
            p.set_bind_group(1, &self.insts_bind, &[]);
            // Nearest first, so hidden walls are skipped early.
            let mut near: Vec<&Static> = self.statics.iter().flatten().filter(|s| s.shown && seen(&view_planes, s.b.centre, s.b.radius)).collect();
            near.sort_by(|a, b| a.b.centre.distance_squared(s.eye).total_cmp(&b.b.centre.distance_squared(s.eye)));
            let cells: Vec<Vec<&Cell>> = near
                .iter()
                .map(|s| {
                    let mut c: Vec<&Cell> = s.cells.iter().filter(|c| right(s, c) && boxed(&view_planes, c)).collect();
                    c.sort_by(|a, b| far(a).total_cmp(&far(b)));
                    c
                })
                .collect();
            for (pipe, ground, part, leaf) in [(&self.pipes.world, false, 0, false), (&self.pipes.world_open, false, 1, false), (&self.pipes.ground, true, 0, false), (&self.pipes.leaf, false, 1, true)] {
                p.set_pipeline(pipe);
                for (s, cells) in near.iter().zip(&cells).filter(|(s, _)| (s.of == Of::Ground) == ground) {
                    s.b.set(&mut p);
                    for c in cells.iter().filter(|c| ground || c.part % 2 == part && c.leaf == leaf) {
                        p.draw_indexed(c.from..c.to, 0, 0..1);
                    }
                }
            }
            // After the walls, so that what is behind them costs little.
            for (k, pipe) in [&self.pipes.model, &self.pipes.model_open, &self.pipes.hair].into_iter().enumerate() {
                p.set_pipeline(pipe);
                for &(m, first, n) in &main_runs {
                    let m = &self.models[m];
                    let r = if k == 0 { 0 } else { m.b.ends[k - 1] }..m.b.ends[k];
                    if !r.is_empty() {
                        m.b.set(&mut p);
                        p.set_vertex_buffer(1, m.bones.slice(..));
                        p.draw_indexed(r, 0, first..first + n);
                    }
                }
            }
            p.set_pipeline(&self.pipes.sky);
            p.draw(0..3, 0..1);
            p.set_pipeline(&self.pipes.fall);
            p.draw(0..6, 0..(FALL * (s.air.rain + s.air.snow).min(1.0)) as u32);
            p.set_pipeline(&self.pipes.sprite);
            p.set_vertex_buffer(0, self.sprites.slice(..));
            p.draw(0..6, 0..s.sprites.len() as u32);
        }
        for (view, load, pipe, bind) in [(&self.crevice.0, LoadOp::Clear(Color::WHITE), &self.pipes.gather, &self.crevice.1[0]), (scene, LoadOp::Load, &self.pipes.lay, &self.crevice.1[1]), (&target, LoadOp::Clear(Color::BLACK), &self.pipes.blur, &self.sharp.1)].into_iter().take(if s.blur { 3 } else { 2 }) {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { color_attachments: &[Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } })], ..Default::default() });
            p.set_pipeline(pipe);
            p.set_bind_group(0, bind, &[]);
            p.draw(0..3, 0..1);
        }
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { color_attachments: &[Some(RenderPassColorAttachment { view: &target, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Load, store: StoreOp::Store } })], ..Default::default() });
            p.set_pipeline(&self.pipes.ui);
            p.set_bind_group(0, &self.ui_bind, &[]);
            p.set_vertex_buffer(0, self.ui_verts.slice(..));
            p.draw(0..ui.len() as u32, 0..1);
        }
        self.queue.submit([enc.finish()]);
        if let Some(t) = shown {
            t.present();
        }
    }

    /// Until everything asked for is drawn.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait(&self) {
        self.device.poll(PollType::wait_indefinitely()).unwrap();
    }
    /// Read back what was drawn off screen.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(&self) -> Pixels {
        let (w, h) = self.size();
        let row = (w * 4).next_multiple_of(256);
        let b = self.device.create_buffer(&BufferDescriptor { label: None, size: (row * h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(self.offscreen.as_ref().unwrap().as_image_copy(), TexelCopyBufferInfo { buffer: &b, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        self.queue.submit([enc.finish()]);
        b.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        self.device.poll(PollType::wait_indefinitely()).unwrap();
        let d = b.slice(..).get_mapped_range();
        Pixels { w, h, rgba: d.chunks(row as usize).flat_map(|r| &r[..w as usize * 4]).copied().collect() }
    }
}
impl Buffers {
    fn set(&self, p: &mut RenderPass) {
        p.set_vertex_buffer(0, self.v.slice(..));
        p.set_index_buffer(self.i.slice(..), IndexFormat::Uint32);
    }
}

/// Bounding planes of a clip matrix, pointing inwards. The camera has no far plane.
fn planes(m: &Mat4, camera: bool) -> Vec<Vec4> {
    let (x, y, z, w) = (m.row(0), m.row(1), m.row(2), m.row(3));
    let mut p = vec![w + x, w - x, w + y, w - y, w - z];
    if !camera {
        p.push(z);
    }
    p.iter().map(|p| *p / p.truncate().length()).collect()
}
fn seen(planes: &[Vec4], c: Vec3, r: f32) -> bool {
    planes.iter().all(|p| p.dot(c.extend(1.0)) > -r)
}
fn boxed(planes: &[Vec4], c: &Cell) -> bool {
    let (mid, half) = ((c.lo + c.hi) / 2.0, (c.hi - c.lo) / 2.0);
    planes.iter().all(|p| p.dot(mid.extend(1.0)) > -p.truncate().abs().dot(half))
}

fn targets(device: &Device, c: &SurfaceConfiguration, samples: u32) -> (TextureView, TextureView) {
    let t = |format, usage| device.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: c.width, height: c.height, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: TextureDimension::D2, format, usage, view_formats: &[] }).create_view(&Default::default());
    (t(c.format, TextureUsages::RENDER_ATTACHMENT), t(DEPTH, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING))
}
fn crevices(device: &Device, c: &SurfaceConfiguration, layouts: &[BindGroupLayout; 2], view: &Buffer, depth: &TextureView) -> (TextureView, [BindGroup; 2]) {
    let size = Extent3d { width: c.width.div_ceil(2), height: c.height.div_ceil(2), depth_or_array_layers: 1 };
    let t = device.create_texture(&TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: TextureFormat::Rg16Float, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[] }).create_view(&Default::default());
    let all = [BindGroupEntry { binding: 0, resource: view.as_entire_binding() }, BindGroupEntry { binding: 1, resource: BindingResource::TextureView(depth) }, BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&t) }];
    let bind = [0, 1].map(|i| device.create_bind_group(&BindGroupDescriptor { label: None, layout: &layouts[i], entries: &all[..2 + i] }));
    (t, bind)
}
/// Laid out like the crevices are for laying on.
fn sharps(device: &Device, c: &SurfaceConfiguration, layout: &BindGroupLayout, view: &Buffer, depth: &TextureView) -> (TextureView, BindGroup) {
    let size = Extent3d { width: c.width, height: c.height, depth_or_array_layers: 1 };
    let t = device.create_texture(&TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: c.format, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[] }).create_view(&Default::default());
    let bind = device.create_bind_group(&BindGroupDescriptor { label: None, layout, entries: &[BindGroupEntry { binding: 0, resource: view.as_entire_binding() }, BindGroupEntry { binding: 1, resource: BindingResource::TextureView(depth) }, BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&t) }] });
    (t, bind)
}

fn jpeg(b: &[u8]) -> Pixels {
    use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(b), DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA));
    let rgba = d.decode().expect("jpeg");
    let i = d.info().unwrap();
    Pixels { w: i.width as u32, h: i.height as u32, rgba }
}
pub fn png(b: &[u8]) -> Pixels {
    let mut d = png::Decoder::new(std::io::Cursor::new(b));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut r = d.read_info().expect("png");
    let mut rgba = vec![0; r.output_buffer_size().unwrap()];
    let i = r.next_frame(&mut rgba).expect("png");
    assert_eq!(i.color_type, png::ColorType::Rgba);
    Pixels { w: i.width, h: i.height, rgba }
}

/// One layer per image, all the same size.
fn texture(device: &Device, queue: &Queue, layers: &[Pixels], format: TextureFormat, mips: bool) -> Texture {
    let (w, h) = (layers[0].w, layers[0].h);
    let levels = if mips { w.min(h).ilog2() + 1 } else { 1 };
    let mut data = vec![];
    for l in layers {
        assert_eq!((l.w, l.h), (w, h));
        data.extend_from_slice(&l.rgba);
        let (mut prev, mut w, mut h) = (l.rgba.clone(), w as usize, h as usize);
        for _ in 1..levels {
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
        }
    }
    let desc = TextureDescriptor { label: None, size: Extent3d { width: w, height: h, depth_or_array_layers: layers.len() as u32 }, mip_level_count: levels, sample_count: 1, dimension: TextureDimension::D2, format, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[] };
    device.create_texture_with_data(queue, &desc, util::TextureDataOrder::LayerMajor, &data)
}
