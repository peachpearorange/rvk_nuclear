// Everything in the 3D world: static geometry, models, terrain, sky and shadows.
struct Light { pos: vec4<f32>, color: vec4<f32> } // pos.w = range, color.w = 1 for the torch
// The weather, as in weather.rs.
struct Air {
    sun: vec3<f32>, light: f32,
    fog: vec3<f32>, thick: f32,
    dark: vec3<f32>, cover: f32,
    pale: vec3<f32>, time: f32,
    wind: vec3<f32>, wet: f32,
    rainfall: vec3<f32>, rain: f32,
    snowfall: vec3<f32>, snow: f32,
    white: f32, flash: f32, drift: vec2<f32>,
    to: vec3<f32>, day: f32,
}
struct Frame {
    clip: mat4x4<f32>,
    unclip: mat4x4<f32>,          // clip space to directions, for the sky
    shadow: array<mat4x4<f32>, 3>,
    splits: vec4<f32>,            // cascade ends, metres; w = number of lights
    eye: vec4<f32>,
    ahead: vec4<f32>,
    map: vec4<f32>,               // the corner of the map, and its size
    lights: array<Light, 16>,
    roof: mat4x4<f32>,            // straight down, onto layer 3 of the shadow map
    air: Air,
}
struct Inst { m: mat4x4<f32> }    // rows 0-2 of a transform, then a tint

@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_s: sampler_comparison;
@group(0) @binding(3) var tile: sampler;
@group(0) @binding(4) var smooth_s: sampler;
@group(0) @binding(5) var cols: texture_2d_array<f32>;
@group(0) @binding(6) var nors: texture_2d_array<f32>;
@group(0) @binding(7) var mask: texture_2d<f32>;
@group(1) @binding(0) var<storage, read> insts: array<Inst>;
@group(2) @binding(0) var<uniform> cascade: mat4x4<f32>;

struct V {
    @location(0) pos: vec3<f32>,
    @location(1) nor: vec4<f32>,
    @location(2) tan: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) col: vec4<f32>,
}
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) own: vec3<f32>,  // position in the model, so patterns stick to it
    @location(2) nor: vec3<f32>,
    @location(3) tan: vec3<f32>,
    @location(4) uv: vec2<f32>,
    @location(5) col: vec3<f32>,
    @location(6) @interpolate(flat) mat: u32,
}

fn out(v: V, w: vec3<f32>, n: vec3<f32>, t: vec3<f32>, tint: vec3<f32>) -> Out {
    var o: Out;
    o.clip = F.clip * vec4(w, 1.0);
    o.world = w;
    o.own = v.pos;
    o.nor = n;
    o.tan = t;
    o.uv = v.uv;
    o.col = v.col.rgb * v.col.rgb * 2.0 * tint;
    o.mat = u32(v.col.a * 255.0 + 0.5);
    return o;
}
@vertex fn vs_world(v: V) -> Out {
    return out(v, v.pos, v.nor.xyz, v.tan.xyz, vec3(1.0));
}

// Models: each vertex follows up to two bones. Rigid models have one.
fn place(p: vec4<f32>, i: u32, bone: vec4<u32>) -> vec3<f32> {
    let k = f32(bone.z) / 255.0;
    let a = insts[i + bone.x].m;
    let b = insts[i + bone.y].m;
    return mix(vec3(dot(a[0], p), dot(a[1], p), dot(a[2], p)), vec3(dot(b[0], p), dot(b[1], p), dot(b[2], p)), k);
}
// Signed displacements are zero on props, clothing and other creatures.
fn expression(v: V, i: u32) -> vec3<f32> {
    var p = v.pos;
    if v.nor.w != 0.0 || v.tan.w != 0.0 {
        let blink = insts[i].m[3].w;
        let speech = insts[i + 1u].m[3].w;
        let jaw = speech * v.tan.w;
        p.y += 0.0127 * blink * v.nor.w - 0.009 * jaw;
        p.z -= 0.002 * jaw + 0.0015 * speech * max(0.0, v.tan.y) * select(0.0, 1.0, v.tan.w > 0.0);
    }
    return p;
}
@vertex fn vs_model(v: V, @location(5) bone: vec4<u32>, @builtin(instance_index) i: u32) -> Out {
    var o = out(v, place(vec4(expression(v, i), 1.0), i, bone), normalize(place(vec4(v.nor.xyz, 0.0), i, bone)), place(vec4(v.tan.xyz, 0.0), i, bone), insts[i].m[3].rgb);
    if v.tan.w > 0.0 && v.tan.y > 0.0 {
        let speech = insts[i + 1u].m[3].w;
        let inside = smoothstep(0.0, 0.39, speech) * smoothstep(0.12, 0.54, v.tan.y);
        let enamel = vec3(0.36, 0.293, 0.235) * smoothstep(0.18, 0.65, v.tan.z);
        o.col = mix(o.col, o.col * 0.16 + vec3(0.026, 0.006, 0.004) + enamel, inside);
    }
    return o;
}
@vertex fn vs_shadow_world(v: V) -> @builtin(position) vec4<f32> {
    return cascade * vec4(v.pos, 1.0);
}
@vertex fn vs_shadow_model(v: V, @location(5) bone: vec4<u32>, @builtin(instance_index) i: u32) -> @builtin(position) vec4<f32> {
    return cascade * vec4(place(vec4(expression(v, i), 1.0), i, bone), 1.0);
}

struct Cut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs_shadow_leaf(v: V) -> Cut {
    return Cut(cascade * vec4(v.pos, 1.0), v.uv);
}
@fragment fn fs_shadow_leaf(i: Cut) {
    if sprig(i.uv).a < 0.5 { discard; }
}
/// Leaves from their sheet. Seen from afar they blur into the gaps, so they count for more there.
fn sprig(uv: vec2<f32>) -> vec4<f32> {
    let t = textureSample(cols, tile, uv, 10);
    let step = 1024.0 * max(length(dpdx(uv)), length(dpdy(uv)));
    return vec4(t.rgb, t.a * (1.0 + 0.1 * max(log2(step), 0.0)));
}

// ------------------------------------------------------------------ noise
fn hash2(p: vec2<f32>) -> vec2<f32> {
    let q = vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}
fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}
fn blobs(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash2(i).x, hash2(i + vec2(1.0, 0.0)).x, u.x);
    let b = mix(hash2(i + vec2(0.0, 1.0)).x, hash2(i + vec2(1.0, 1.0)).x, u.x);
    return mix(a, b, u.y);
}
fn cloud(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2(0.0, 1.0);
    let a = mix(mix(hash3(i), hash3(i + e.yxx), u.x), mix(hash3(i + e.xyx), hash3(i + e.yyx), u.x), u.y);
    let b = mix(mix(hash3(i + e.xxy), hash3(i + e.yxy), u.x), mix(hash3(i + e.xyy), hash3(i + e.yyy), u.x), u.y);
    return mix(a, b, u.z);
}
// Detail for things held close, down to a millimetre. Each size fades out before it is smaller than a pixel.
fn grain(p: vec3<f32>, px: f32) -> f32 {
    var s = 0.0;
    var f = 250.0;
    var k = 0.5;
    for (var i = 0; i < 4 && f * px < 0.7; i++) {
        s += (cloud(p * f) - 0.5) * k * (1.0 - smoothstep(0.3, 0.7, f * px));
        f *= 2.3;
        k *= 0.8;
    }
    return s;
}
// Distance to the nearest edge between Voronoi cells: a net of cracks.
fn cracks(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var a = 9.0;
    var b = 9.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2(f32(x), f32(y));
            let d = distance(o + hash2(i + o), f);
            if d < a { b = a; a = d; } else if d < b { b = d; }
        }
    }
    return b - a;
}

// --------------------------------------------------------------- lighting
/// How much of the sky is seen from here, 0 to 1: dark rooms, and dry ones when it rains.
fn open_sky(world: vec3<f32>, n: vec3<f32>) -> f32 {
    let q = (F.roof * vec4(world + n * 0.6 + vec3(0.0, 0.25, 0.0), 1.0)).xyz;
    let edge = max(abs(q.x), abs(q.y));
    if edge > 1.0 { return 1.0; }
    let uv = q.xy * vec2(0.5, -0.5) + 0.5;
    var s = 0.0;
    // From the rim inwards: where the first four agree, as they mostly do, so would the rest.
    for (var i = 11; i >= 0; i--) {
        if i == 7 && (s == 0.0 || s == 4.0) { s *= 3.0; break; }
        let r = sqrt((f32(i) + 0.5) / 12.0) * 0.027; // 3.5 m
        let a = f32(i) * 2.4;
        s += textureSampleCompareLevel(shadow_map, shadow_s, uv + vec2(cos(a), sin(a)) * r, 3, q.z);
    }
    return mix(s / 12.0, 1.0, smoothstep(0.85, 1.0, edge));
}
/// Beyond the shadow maps: shadows worked out a little at a time, see distance.rs.
fn far_shade(world: vec3<f32>, n: vec3<f32>) -> f32 {
    let uv = (world.xz + n.xz * 1.6 - F.map.xy) / F.map.zw;
    if any(uv != clamp(uv, vec2(0.0), vec2(1.0))) { return 1.0; }
    return smoothstep(-0.9, 0.5, world.y - 127.5 * textureSampleLevel(mask, smooth_s, uv, 0.0).a);
}
fn shade(world: vec3<f32>, n: vec3<f32>) -> f32 {
    let depth = dot(world - F.eye.xyz, F.ahead.xyz);
    if depth > F.splits.z { return far_shade(world, n); }
    var c = 0;
    if depth > F.splits.x { c = 1; }
    if depth > F.splits.y { c = 2; }
    let texel = array(0.02, 0.05, 0.14)[c];
    let q = (F.shadow[c] * vec4(world + n * texel * 1.6 + F.air.to * texel, 1.0)).xyz;
    let uv = q.xy * vec2(0.5, -0.5) + 0.5;
    var s = 0.0;
    // Corners first: where they agree, so would the rest.
    let at = array(vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0), vec2(1.0, 1.0), vec2(0.0, 0.0), vec2(0.0, -1.0), vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0));
    for (var i = 0; i < 9; i++) {
        if i == 4 && (s == 0.0 || s == 4.0) { s *= 9.0 / 4.0; break; }
        s += textureSampleCompareLevel(shadow_map, shadow_s, uv + at[i] / 2048.0, c, q.z);
    }
    let edge = smoothstep(F.splits.z * 0.85, F.splits.z, depth);
    if edge == 0.0 { return s / 9.0; }
    return mix(s / 9.0, far_shade(world, n), edge);
}
fn ggx(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, f0: vec3<f32>) -> vec3<f32> {
    let h = normalize(v + l);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 0.001);
    let nh = max(dot(n, h), 0.0);
    let a = rough * rough;
    let d = nh * nh * (a * a - 1.0) + 1.0;
    let k = a * 0.5;
    let vis = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    let fr = f0 + (1.0 - f0) * pow(1.0 - clamp(dot(v, h), 0.0, 1.0), 5.0);
    return fr * (a * a / (3.14159 * d * d) * vis);
}
/// How much light from this high up gets down into the pits of a surface.
fn reaches(pit: f32, nl: f32) -> f32 {
    return clamp(nl + 2.0 * pit * pit - 1.0, 0.0, 1.0);
}
/// Daylight that gets in: a white sky brightens the street, not the rooms.
fn indoors() -> f32 {
    let flash = F.air.flash * 1.6;
    return min(F.air.light - flash, 1.0) + flash;
}
/// Colours are stronger in sunlight than under clouds.
fn vivid(c: vec3<f32>, by: f32) -> vec3<f32> {
    return max(mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, by), vec3(0.0));
}
fn outdoors() -> f32 { return mix(1.2, 0.9, F.air.cover); }
/// `pit` is how deep this point lies in the surface: 1 on top, 0 at the bottom of a crack.
fn light(world: vec3<f32>, flat_n: vec3<f32>, n: vec3<f32>, albedo: vec3<f32>, rough: f32, metal: f32, open: f32, pit: f32) -> vec3<f32> {
    let v = normalize(F.eye.xyz - world);
    let f0 = mix(vec3(0.03), albedo, metal);
    let base = albedo * (1.0 - metal) / 3.14159;
    // Sky above, blue or clouded, and what the ground throws back below.
    let amb = mix(vec3(0.29, 0.285, 0.27), mix(vec3(0.33, 0.47, 0.66), vec3(0.46, 0.49, 0.52), F.air.cover), n.y * 0.5 + 0.5) * mix(0.2 * indoors(), F.air.light, smoothstep(0.0, 0.6, open)) * pit;
    let nv = max(dot(n, v), 0.0);
    let rim = f0 + (max(vec3(1.0 - rough), f0) - f0) * pow(1.0 - nv, 5.0);
    var c = amb * (albedo * (1.0 - metal) + rim * mix(1.0, 0.35, rough));
    let nl = dot(n, F.air.to);
    if nl > 0.0 && dot(flat_n, F.air.to) > 0.0 {
        c += F.air.sun * nl * shade(world, flat_n) * reaches(pit, nl) * (base + ggx(n, v, F.air.to, max(rough, 0.12), f0));
    }
    for (var i = 0; i < i32(F.splits.w); i++) {
        let l = F.lights[i];
        let d = l.pos.xyz - world;
        let r2 = dot(d, d);
        let q = r2 / (l.pos.w * l.pos.w);
        if q < 1.0 {
            let dir = d / sqrt(r2);
            var w = (1.0 - q * q) * (1.0 - q * q) / max(r2, 0.04);
            // The torch: a cone that starts beyond your own hands.
            if l.color.w > 0.0 { w *= smoothstep(0.8, 0.975, dot(F.ahead.xyz, -dir)) * smoothstep(0.3, 2.5, distance(l.pos.xyz, world)); }
            c += l.color.rgb * max(dot(n, dir), 0.0) * w * reaches(pit, max(dot(n, dir), 0.0)) * (base + ggx(n, v, dir, max(rough, 0.2), f0));
        }
    }
    return vivid(c, mix(0.88, outdoors(), smoothstep(0.0, 0.6, open)));
}
// Fog and a soft shoulder.
fn finish(c0: vec3<f32>, world: vec3<f32>) -> vec4<f32> {
    let d = distance(world, F.eye.xyz) * F.air.thick;
    // In dry weather it only thickens so far, and lies low: mountains across the bay rise out of it.
    let dry = 1.0 - smoothstep(0.0012, 0.0035, F.air.thick);
    let least = 0.62 * dry * exp(-d * (0.02 + 0.05 * exp(-max(world.y, 0.0) / 250.0)));
    // Far land stands darker and bluer than the sky behind it.
    let haze = F.air.fog * mix(vec3(1.0), vec3(0.42, 0.53, 0.68), dry * smoothstep(1500.0, 7000.0, distance(world, F.eye.xyz)));
    return grade(mix(haze, c0, mix(exp(-d * d), 1.0, least)));
}
fn grade(c0: vec3<f32>) -> vec4<f32> {
    let c = c0 * (1.0 + c0 * 0.12) / (c0 + 0.72);
    return vec4(pow(clamp(c, vec3(0.0), vec3(1.0)), vec3(1.0 / 2.2)), 1.0);
}

// --------------------------------------------------------------- surfaces
@fragment fn fs_world(i: Out, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let layer = min(i.mat, 6u);
    let tex = textureSample(cols, tile, i.uv, layer);
    let bump = (textureSample(nors, tile, i.uv, layer).xyz * 2.0 - 1.0) * vec3(1.7, 1.7, 1.0);
    let fw = fwidth(i.uv);
    var n = normalize(i.nor);
    if !front && n.y < 0.98 { n = -n; }
    let flat_n = n;
    var col = i.col;
    var rough = 0.95;
    var metal = 0.0;
    var pit = 1.0;
    let p = i.own;
    let next = Next(dpdx(i.world), dpdy(i.world), dpdx(p), dpdy(p));
    let px = length(abs(next.px) + abs(next.py));
    let ux = dpdx(i.uv);
    let uy = dpdy(i.uv);
    if i.mat < 7u {
        col *= tex.rgb * 1.5;
        pit = tex.a;
        let t = normalize(i.tan - n * dot(i.tan, n) + vec3(1e-5));
        n = normalize(t * bump.x + cross(n, t) * bump.y + n * bump.z);
        rough = array(0.95, 0.7, 0.95, 0.95, 0.95, 0.6, 1.0)[i.mat];
        if i.mat == 5u { metal = 0.3; }
    } else if i.mat == 8u {
        return finish(i.col, i.world);
    } else if i.mat == 9u { // facade
        let w = i.world;
        let kind = u32(i.uv.y / 32.0);
        let px = length(max(abs(next.wx), abs(next.wy))); // metres to a pixel
        if kind > 5u && n.y > 0.2 {
            // Thirty years of weather, in patches as large as a room and as a sheet.
            col *= 0.72 + 0.56 * blobs(w.xz * 0.45 + 9.0);
            if kind == 6u {
                // Iron sheets, ribbed down the slope. Some have rusted, and a few have blown away.
                let down = normalize(n.xz + vec2(1e-4, 0.0));
                let q = vec2(dot(w.xz, vec2(-down.y, down.x)), dot(w.xz, down));
                let sheet = hash2(floor(q / vec2(0.95, 2.4)));
                col *= 0.86 + 0.28 * sheet.x;
                col = mix(col, vec3(0.15, 0.062, 0.028), 0.6 * smoothstep(0.6, 0.85, blobs(q * vec2(0.9, 0.3) + 40.0) * 0.75 + sheet.y * 0.3));
                col *= select(1.0, 0.3, sheet.y > 0.975);
                col *= 1.0 + 0.3 * sin(q.x * 25.0) * (1.0 - smoothstep(0.03, 0.1, px));
            } else {
                // Tar and gravel: seams, puddle stains and moss.
                let seam = abs(fract(w.x * 0.45 + w.z * 0.2) - 0.5);
                col *= 1.0 - 0.35 * (1.0 - smoothstep(0.02, 0.05 + px * 0.4, seam)) * (1.0 - smoothstep(0.1, 0.5, px));
                col = mix(col, vec3(0.085, 0.092, 0.045), 0.7 * smoothstep(0.55, 0.75, blobs(w.xz * 0.23 + 70.0)));
                col = mix(col, vec3(0.3, 0.29, 0.26), 0.45 * smoothstep(0.6, 0.8, blobs(w.xz * 0.6 + 20.0)));
            }
        } else {
            // Half width, half height and middle of the window, for each kind and then for shops.
            let k = array(vec3(0.24, 0.225, 0.455), vec3(0.365, 0.233, 0.45), vec3(0.47, 0.233, 0.45), vec3(0.154, 0.34, 0.475), vec3(0.45, 0.467, 0.5), vec3(0.42, 0.358, 0.508))[min(kind, 5u)];
            let q = abs(fract(i.uv) - vec2(0.5, k.z));
            let e = max(fw, vec2(0.001));
            let blend = smoothstep(0.3, 0.9, max(fw.x, fw.y));
            let r = clamp((k.xy - q) / e + 0.5, vec2(0.0), vec2(1.0));
            let f = clamp((k.xy + vec2(0.03, 0.022) - q) / e + 0.5, vec2(0.0), vec2(1.0));
            // Too far off to tell windows apart: use their average.
            let hole = mix(r.x * r.y, 4.0 * k.x * k.y, blend);
            let frame = max(f.x * f.y - r.x * r.y, 0.0) * (1.0 - blend);
            // Streaks below the eaves and the sills, damp from the ground up, and paint gone in patches.
            let along = dot(w.xz, normalize(vec2(-n.z, n.x) + vec2(1e-4, 0.0)));
            let streak = blobs(vec2(along * 1.7, w.y * 0.16)) * 0.6 + blobs(vec2(along * 5.0, w.y * 0.3 + 30.0)) * 0.4;
            col *= 0.95 * (0.62 + 0.62 * streak);
            col = mix(col, col * vec3(0.55, 0.52, 0.47) + 0.025, 0.7 * smoothstep(0.52, 0.72, blobs(vec2(along * 0.5 + 11.0, w.y * 0.45)) * 0.7 + streak * 0.3));
            // Dark rooms, a curtain, or boards. Each window has its own.
            let own = hash2(floor(i.uv) + n.xz * 17.0 + floor(w.xz / 40.0) * 3.0);
            var room = vec3(0.012 + 0.03 * own.y);
            // Large panes only mirror the sky, each a little askew.
            if kind == 4u { room = i.col * (0.12 + 0.5 * own.y * own.y); } else if own.x < 0.13 { room = vec3(0.13, 0.095, 0.06); }
            if own.x > 0.88 && kind != 4u { room = vec3(0.17, 0.16, 0.135); }
            col = mix(mix(col, i.col * 0.4 + vec3(0.14), frame * 0.75), mix(room, select(vec3(0.04), i.col * 0.3, kind == 4u), blend), hole);
        }
    } else if i.mat == 10u { // water
        let q = i.world.xz;
        n = normalize(vec3(blobs(q * 0.8) - 0.5, 18.0, blobs(q * 0.8 + 40.0) - 0.5) + vec3(blobs(q * 3.1) - 0.5, 0.0, blobs(q * 3.1 + 70.0) - 0.5) * 0.6);
        rough = 0.14;
    } else if i.mat == 11u { // painted metal
        let c = cloud(p * 9.0) * 0.6 + cloud(p * 31.0) * 0.3 + cloud(p * 90.0) * 0.1;
        let g = grain(p, px);
        let edge = clamp(px * 12.0, 0.003, 0.02);
        let chip = smoothstep(0.58 - edge, 0.58 + edge, c + 0.12 * g);
        let rust = vec3(0.13, 0.055, 0.025) * (0.6 + cloud(p * 60.0)) * (1.0 + 1.6 * g);
        col = mix(col * (0.72 + 0.5 * cloud(p * 5.0)) * (1.0 + 0.3 * g), rust, chip);
        rough = mix(0.5, 0.9, chip);
        metal = 0.2;
    } else if i.mat == 12u { // cloth
        let k = u32(i.uv.x / 10.0);
        let q = laid(p, next);
        let h = woven(p, q, px);
        n = tilt(dent(n, p, next), next, woven(p + next.px, q + laid(next.px, next), px) - h, woven(p + next.py, q + laid(next.py, next), px) - h);
        if k == 1u { // checks
            col *= select(1.0, 0.33, fract(q.x / 0.05) < 0.44) * select(1.0, 0.38, fract(q.y / 0.05) < 0.44);
        } else if k == 2u { // stripes
            col *= mix(vec3(1.0), vec3(0.3, 0.12, 0.1), step(0.5, fract(q.y / 0.042)));
        } else if k == 3u { // blots of camouflage
            let c = cloud(p * vec3(11.0, 17.0, 11.0)) * 0.8 + cloud(p * 47.0) * 0.2;
            col = select(select(col, col * vec3(0.38, 0.36, 0.3), c > 0.56), col * vec3(1.5, 1.35, 1.1), c < 0.4);
        }
        col *= (0.72 + 0.44 * cloud(p * 7.0)) * (1.0 + 900.0 * h) * (1.0 + 0.5 * fine(p, px));
        // Stains have edges.
        let dirt = cloud(p * 5.0 + 7.0) * 0.66 + cloud(p * 26.0) * 0.22 + cloud(p * 120.0) * 0.12;
        col = mix(col, vec3(0.05, 0.038, 0.027), 0.3 * smoothstep(0.54, 0.64, dirt) + 0.07 * smoothstep(0.49, 0.51, dirt));
    } else if i.mat == 13u { // skin
        if i.uv.x >= 11.5 && distance(i.world, F.eye.xyz) > 3.0 {
            let sky = open_sky(i.world, n);
            return finish(light(i.world, n, n, col, 0.68, 0.0, sky, 1.0) * (0.94 + 0.52 * n.y), i.world);
        }
        let h = pores(p, px, i.uv);
        n = tilt(n, next, pores(p + next.px, px, i.uv).x - h.x, pores(p + next.py, px, i.uv).x - h.x);
        if i.uv.x >= 11.5 {
            let q = p - vec3(0.0, 1.652, 0.008);
            let age = i.uv.y;
            let freckles = clamp(floor((i.uv.x - 12.0) * 0.5) / 7.0, 0.0, 1.0);
            let seed = vec3(1.31, 3.77, 0.57) * (freckles + age * 2.3);
            let weather = cloud(q * 43.0 + seed);
            let flush = cloud(q * 87.0 + 2.0 * seed);
            // Separate the broad windburn from the fine, dry grain.
            // Use a single pixel footprint across the face for the filter.
            let footprint = max(length(next.px), length(next.py));
            let small = fine(p + seed, footprint);
            let grain_skin = grain(q + seed, footprint);
            col *= 0.926 + 0.144 * weather + 0.195 * small + 0.29 * grain_skin;
            col *= vec3(1.0, 0.988, 0.98) + vec3(0.08, -0.098, -0.11) * (flush - 0.5);
            // Ochre freckles favour the cheeks and the bridge. Filter
            // them out before they turn into crawling black pixels.
            let near = 1.0 - smoothstep(0.0009, 0.0028, footprint);
            let cheek = (1.0 - smoothstep(0.012, 0.039, abs(q.y + 0.022)))
                * smoothstep(0.034, 0.069, q.z);
            let cluster = smoothstep(0.27, 0.69, cloud(q * 50.0 + seed + 4.1));
            let spots = smoothstep(0.692, 0.895, cloud(q * 426.0 + seed * 3.0));
            let pigment = near * spots * cluster * (0.09 + 0.91 * freckles)
                * (0.17 + 0.83 * cheek);
            col *= vec3(1.0) - vec3(0.36, 0.57, 0.67) * pigment;
            let age_spot = smoothstep(0.7, 0.9, cloud(q * 182.0 + 2.5 * seed))
                * smoothstep(0.34, 0.68, weather) * age * age;
            col *= 1.0 - 0.25 * age_spot * near;
            col *= 1.0 - h.y;
            let oil = smoothstep(0.06, 0.098, q.z) * (1.0 - smoothstep(0.009, 0.036, abs(q.x)));
            rough = 0.63 + 0.09 * age + 0.12 * (flush - 0.5) - 0.13 * oil;
            let sky = open_sky(i.world, flat_n);
            // Smooth large changes in irradiance across thin ridges.
            let soft = normalize(mix(flat_n, n, 0.45));
            let lid_zone = (1.0 - smoothstep(0.004, 0.015, abs(q.y + 0.003)))
                * (1.0 - smoothstep(0.012, 0.021, abs(abs(q.x) - 0.031))) * smoothstep(0.05, 0.067, q.z);
            let result = light(i.world, soft, soft, col, rough, 0.0, sky, 1.0)
                * (1.0 - 0.26 * lid_zone * max(soft.y, 0.0));
            // Broad cool light above, a little warm reflected light below.
            // The colour already includes the short-range occlusion of
            // the lids, nostrils, mouth and other small concavities.
            let plane = 0.94 + (0.20 + 0.30 * F.air.cover) * mix(flat_n.y, n.y, 0.48);
            let bounce = col * vec3(0.023, 0.009, 0.006)
                * max(-n.y, 0.0) * mix(0.2 * indoors(), F.air.light, sky);
            let view = normalize(F.eye.xyz - i.world);
            let edge = pow(1.0 - clamp(dot(n, view), 0.0, 1.0), 4.0);
            let pigment_guard = mix(vec3(1.0), clamp(col * 2.4, vec3(0.055), vec3(1.0)), 0.96 * edge);
            // A grazing specular highlight must not turn the cavity of
            // the mouth, a nostril or the lash line into a white thread.
            let cavity = 0.34 + 0.66 * smoothstep(0.015, 0.119, max(col.r, max(col.g, col.b)));
            // A broad sky lobe on the oil film and a softer, warm
            // terminator under raking sunlight. Limit transmission to
            // the thin parts of the shell, especially the outer ear.
            let ear = smoothstep(0.064, 0.077, abs(q.x))
                * (1.0 - smoothstep(0.012, 0.036, abs(q.z)));
            let thin = max(ear, smoothstep(0.089, 0.105, q.z));
            let nl = dot(flat_n, F.air.to);
            let wrap = max(0.0, 1.0 - abs(nl) * 2.15);
            let through = thin * max(0.0, -nl) * max(0.0, -dot(view, F.air.to));
            var transmission = 0.0;
            if F.air.sun.r > 0.0 && (through > 0.0 || wrap > 0.0) {
                transmission = shade(i.world, F.air.to);
            }
            let scatter = col * vec3(0.23, 0.073, 0.041) * F.air.sun * transmission
                * (0.06 * wrap * wrap + 0.48 * through) * sky;
            let film = normalize(view + vec3(-0.32, 0.82, 0.38));
            let gloss = (1.0 - smoothstep(0.046, 0.08, q.y)) * pow(max(0.0, dot(n, film)), 24.0 + 30.0 * oil)
                * (0.009 + 0.026 * oil) * mix(0.2 * indoors(), F.air.light, sky);
            return finish((result * plane + gloss + scatter) * pigment_guard * cavity + bounce, i.world);
        }
        col *= (0.85 + 0.25 * cloud(p * 26.0)) * (1.0 + 0.35 * fine(p, px)) * (1.0 - h.y);
        // Moles and freckles.
        col *= 1.0 - 0.4 * smoothstep(0.80, 0.83, cloud(p * 210.0)) * smoothstep(0.45, 0.7, cloud(p * 15.0 + 3.0));
        rough = 0.52 + 0.2 * cloud(p * 60.0);
    } else if i.mat == 14u { // plastic
        col = mix(col, vec3(0.09, 0.075, 0.055), 0.55 * smoothstep(0.42, 0.8, cloud(p * 8.0) * 0.7 + cloud(p * 40.0) * 0.3 + 0.3 * grain(p, px)));
        rough = 0.45;
    } else if i.mat == 15u { // gloss
        rough = 0.12;
        if i.uv.x >= 10.0 { // pitted shell
            let h = pits(p);
            let near = 0.0035 * (1.0 - smoothstep(0.0012, 0.004, px));
            n = tilt(n, next, near * (pits(p + next.px) - h), near * (pits(p + next.py) - h));
            col *= (0.5 + 0.7 * h) * (0.7 + 0.7 * cloud(p * 25.0));
            rough = 0.22 + 0.3 * smoothstep(0.5, 0.62, cloud(p * 9.0) * 0.6 + cloud(p * 60.0) * 0.4);
        }
    } else if i.mat == 16u { // steel
        let c = cloud(p * 14.0) * 0.6 + cloud(p * 70.0) * 0.4 + 0.35 * grain(p, px);
        col = mix(col, vec3(0.12, 0.07, 0.04), smoothstep(0.55, 0.75, c) * 0.7);
        rough = 0.35 + 0.35 * c;
        metal = 0.75;
    } else if i.mat == 17u { // leather
        let q = laid(p, next);
        let h = hide(p, q, px);
        n = tilt(dent(n, p, next), next, hide(p + next.px, q + laid(next.px, next), px) - h, hide(p + next.py, q + laid(next.py, next), px) - h);
        col *= (0.7 + 0.5 * cloud(p * 18.0)) * (1.0 + 700.0 * h);
        // Rubbed pale where it folds, scratched here and there.
        let worn = smoothstep(0.62, 0.7, cloud(p * 13.0 + 4.0) * 0.6 + cloud(p * 70.0) * 0.25 + cloud(p * 320.0) * 0.15);
        col = mix(col, col * 1.9 + vec3(0.02, 0.014, 0.008), 0.6 * worn);
        rough = 0.5 + 0.3 * worn;
    } else if i.mat == 22u { // eye
        let kind = floor((i.uv.x + 4.0) / 8.0);
        let q = vec2(i.uv.x - 8.0 * kind, i.uv.y);
        let r = length(q);
        if kind == 0.0 {
            // The geometry ends exactly at the lid margins. The tangent
            // length carries the local shadow of the overhanging lid.
            let lid = clamp(length(i.tan), 0.17, 1.0);
            let aa = clamp(0.47 * max(fw.x, fw.y), 0.005, 0.17);
            if distance(i.world, F.eye.xyz) > 3.0 {
                let disc = mix(col * 0.42, vec3(0.185, 0.153, 0.128), smoothstep(0.43 - aa, 0.47 + aa, r));
                let sky = open_sky(i.world, n);
                return finish(light(i.world, n, n, disc * lid, 0.48, 0.0, sky, 1.0), i.world);
            }
            let way = q / max(r, 0.001);
            let fibre = cloud(vec3(way * 10.0, r * 5.0))
                + 0.5 * cloud(vec3(way * 24.0, r * 3.0 + 5.0));
            let detail = 1.0 - smoothstep(0.036, 0.13, aa);
            let grain_iris = mix(0.76, fibre, detail);
            let inner = 1.0 - smoothstep(0.2, 0.38, r);
            let limbal = smoothstep(0.337, 0.432, r);
            var iris = i.col * (0.36 + 0.59 * grain_iris);
            iris = mix(iris, iris * vec3(1.5, 1.11, 0.66), 0.42 * inner);
            iris *= 1.0 - 0.81 * limbal;
            // The iris is behind a clear cornea: the lower half catches
            // a little more light than the top, even on grey days.
            iris *= 1.0 - 0.41 * smoothstep(-0.2, 0.33, q.y);
            let pupil = vec3(0.0034, 0.0027, 0.0024);
            let pupil_radius = 0.193 + 0.014 * (grain_iris - 0.75) * detail;
            let disc = mix(pupil, iris, smoothstep(pupil_radius - aa, pupil_radius + aa, r));
            let ends = smoothstep(0.53, 1.13, abs(q.x));
            let veins = (1.0 - smoothstep(0.01, 0.065, abs(cloud(vec3(q * 8.0, 6.0)) - 0.5)))
                * detail * smoothstep(0.51, 0.92, r);
            let white = mix(vec3(0.234, 0.203, 0.177), vec3(0.285, 0.146, 0.118),
                clamp(0.88 * ends + 0.25 * veins, 0.0, 1.0));
            col = mix(disc, white, smoothstep(0.452 - aa, 0.452 + aa, r));
            col *= lid * (1.0 - 0.21 * ends);
            let sky = open_sky(i.world, n);
            let view = normalize(F.eye.xyz - i.world);
            let eye_light = light(i.world, n, n, col, 0.36, 0.0, sky, 1.0);
            // Broad sky reflection and a small catchlight near the pupil.
            let reflected = reflect(-view, n);
            // Keep the bright spot low enough to clear the upper lid.
            let right = normalize(cross(vec3(0.0, 1.0, 0.0), view) + vec3(0.00001));
            let half_vec = normalize(view + 0.205 * right + vec3(0.0, 0.078, 0.0));
            let glint_d = length(n - half_vec);
            let glint_size = 0.048 + aa * 0.46;
            let glint = (1.0 - smoothstep(glint_size * 0.32, glint_size + aa, glint_d))
                * (1.0 - smoothstep(0.53, 0.83, r))
                * (0.056 / max(glint_size, 0.056));
            let tear = smoothstep(0.16, 0.31, -q.y) * (1.0 - smoothstep(0.84, 1.0, lid));
            let reflection = smoothstep(0.08, 0.58, reflected.y) * 0.015 + 0.048 * tear;
            let environment = mix(0.19 * indoors(), F.air.light, smoothstep(0.0, 0.65, sky));
            let shine = vec3(0.88, 0.945, 1.0) * (1.85 * glint + 1.65 * reflection)
                * environment * lid;
            let contact = 0.62 + 0.38 * lid;
            return finish(eye_light * contact + shine, i.world);
        }
        let e = max(fw.y, 0.004);
        let way = q / max(r, 0.001);
        let ray = cloud(vec3(way * 9.0, r * 7.0)) * 0.7 + cloud(vec3(way * 23.0, r * 3.0)) * 0.5;
        var iris = i.col * (0.45 + 1.1 * ray) * mix(1.25, 0.8, smoothstep(0.25, 0.45, r)) * mix(1.0, 0.25, smoothstep(0.43, 0.5, r));
        let red = smoothstep(0.9, 0.99, 1.0 - abs(cloud(vec3(q * 5.0, 3.0)) - 0.5) * 2.0) * smoothstep(0.6, 1.1, r);
        var white = mix(vec3(0.37, 0.33, 0.3), vec3(0.34, 0.15, 0.12), max(0.5 * red, 0.7 * smoothstep(0.75, 1.3, abs(q.x))));
        var pupil = vec3(0.003);
        if kind == 1.0 { iris = i.col * (0.7 + 0.5 * ray); pupil = iris * 0.55; white = vec3(0.42, 0.37, 0.24) * (1.0 - 0.5 * red); }
        if kind == 2.0 { white *= vec3(1.0, 0.65, 0.5); }
        col = mix(mix(pupil, iris, smoothstep(0.2 - e, 0.2 + e, r)), white, smoothstep(0.5 - e, 0.5 + e, r));
        // The lid above throws its shadow.
        col *= 1.0 - 0.7 * smoothstep(0.02, 0.36, q.y);
        if kind == 2.0 { return finish(light(i.world, n, n, col, 0.1, 0.0, open_sky(i.world, n), 1.0) + i.col * 1.6 * (1.0 - smoothstep(0.35, 0.52, r)) * smoothstep(0.15, 0.25, r), i.world); }
        rough = 0.1;
    } else if i.mat == 23u { // wool, stitch by stitch
        let q = laid(p, next);
        let size = vec2(0.0062, 0.0052);
        let h = stitch(q / size);
        let near = 1.0 - smoothstep(0.35, 0.8, px / size.y);
        n = dent(n, p, next);
        n = tilt(n, next, 0.0011 * near * (stitch((q + laid(next.px, next)) / size) - h), 0.0011 * near * (stitch((q + laid(next.py, next)) / size) - h));
        if i.uv.x >= 10.0 {
            // The yoke of a lopapeysa: rings of small figures round the neck, one colour to a stitch.
            let ring = i32(length(vec3(p.x, (p.y - 1.5) * 0.9, p.z)) / 0.0068) - 11;
            let turn = i32(floor(atan2(p.z, p.x) * 19.0986));      // 120 to the round
            let c = ((turn % 12) + 12) % 12;
            let d = abs(c - 6);
            let light = vec3(0.52, 0.47, 0.38);
            let dark = vec3(0.04, 0.032, 0.028);
            let own = array(vec3(0.3, 0.05, 0.03), vec3(0.05, 0.13, 0.24), vec3(0.07, 0.16, 0.08), vec3(0.32, 0.2, 0.05))[u32(i.uv.y) % 4u];
            if ring >= 0 && ring < 19 {
                if ring == 0 || ring == 1 { col = dark; }
                else if ring < 4 { col = select(light, dark, (c % 2) == 0); }
                else if ring < 12 { col = select(light, own, d <= 3 - abs(ring - 8)); if d == 6 || (d == 5 && ring > 6 && ring < 10) { col = dark; } }
                else if ring < 14 { col = dark; }
                else if ring < 17 { col = select(i.col, light, (c % 4) == abs(ring - 15) * 2); }
                else { col = select(i.col, dark, (c % 4) == 2 && ring == 17); }
            }
        }
        col *= mix(0.8, 0.4 + 0.75 * h, near) * (0.8 + 0.35 * cloud(p * 9.0)) * (1.0 + 0.9 * fine(p, px));
    } else if i.mat == 24u { // dead flesh
        let h = max(rotten(p, px), vec3(-1.0, gash(col, p), 0.0));
        n = tilt(n, next, rotten(p + next.px, px).x - h.x, rotten(p + next.py, px).x - h.x);
        col *= (0.7 + 0.6 * cloud(p * 19.0)) * (1.0 + 0.7 * fine(p, px));
        col = mix(col, col * vec3(0.3, 0.32, 0.42), 0.75 * h.z);
        let gore = mix(vec3(0.15, 0.02, 0.014), vec3(0.05, 0.012, 0.01), cloud(p * 80.0));
        col = mix(col, gore, h.y);
        rough = mix(0.7, 0.28, h.y);
    } else if i.mat == 25u { // short fur, lying backwards
        let q = p + 0.02 * vec3(cloud(p * 14.0), cloud(p * 14.0 + 5.0), 0.0);
        let near = 1.0 - smoothstep(0.0008, 0.0035, px);
        let h = furry(q, near);
        n = tilt(n, next, furry(q + next.px, near) - h, furry(q + next.py, near) - h);
        let bare = gash(col, p);
        col *= (0.75 + 0.45 * cloud(p * 11.0)) * (1.0 + 260.0 * (h - 0.0012));
        col = mix(col, vec3(0.17, 0.04, 0.028) * (0.6 + 0.8 * cloud(p * 60.0)), bare);
        rough = mix(rough, 0.35, bare);
    } else if i.mat == 19u { // hills and mountains
        let q = i.world.xz;
        // Far mountains are raised (tools/bake_land.py).
        let high = i.world.y / mix(1.0, 1.6, smoothstep(6000.0, 11000.0, length(q)));
        // Finer gullies than those of the land itself run down the slope.
        let down = normalize(n.xz + vec2(1e-4, 0.0));
        let across = dot(q, vec2(-down.y, down.x));
        let slope = smoothstep(0.02, 0.15, 1.0 - n.y);
        let hollow = i.uv.x / 11.0 + slope * 1.3 * (blobs(vec2(across / 45.0, dot(q, down) / 500.0)) - 0.5);
        let steep = 1.0 - smoothstep(0.68, 0.86, n.y);
        let ledge = 0.65 + 0.7 * smoothstep(0.35, 0.65, blobs(vec2(high / 26.0, across / 900.0)));
        col = mix(mix(vec3(0.085, 0.075, 0.04), vec3(0.078, 0.06, 0.044), blobs(q / 420.0)) * (0.7 + 0.6 * blobs(q / 23.0)) * (0.7 + 0.6 * blobs(q / 2.7)), vec3(0.075, 0.06, 0.056) * ledge, max(steep, 0.8 * smoothstep(250.0, 500.0, high)));
        col *= 1.0 - 0.55 * clamp(hollow, -1.0, 1.0);
        // Snow covers the top and reaches far down the gullies, between bare ribs of rock. When it snows they stay bare too.
        let lies = smoothstep(-0.1, 0.2, max(hollow, -0.5) + (high - 730.0) / 170.0 - 0.5 * steep);
        let snow = max(lies * smoothstep(400.0, 560.0, high), F.air.white * smoothstep(-0.75, -0.25, hollow + high / 1500.0 - 0.6 * steep));
        col = mix(col, vec3(0.6, 0.63, 0.67), snow);
        return finish(light(i.world, n, n, col, 0.95, 0.0, 1.0, 1.0), i.world);
    } else if i.mat == 20u {
        // Its own derivatives: the pattern runs round and along, whatever way the limb points.
        let b = bark(i.uv, fw.y);
        n = tilt(n, next, bark(i.uv + ux, fw.y).a - b.a, bark(i.uv + uy, fw.y).a - b.a);
        col *= b.rgb;
        pit = clamp(0.55 + b.a * 45.0, 0.3, 1.0);
        rough = 0.9;
    }
    let open = open_sky(i.world, flat_n);
    if i.mat < 7u || i.mat == 20u {
        // Rain darkens what it reaches; snow settles on what faces up.
        let out_of_doors = smoothstep(0.3, 0.6, open);
        col *= 1.0 - 0.35 * F.air.wet * out_of_doors;
        rough = mix(rough, 0.5, F.air.wet * out_of_doors * 0.7);
        let s = F.air.white * out_of_doors * smoothstep(0.35, 0.7, n.y + 0.25 * blobs(i.world.xz * 1.7));
        col = mix(col, vec3(0.62, 0.65, 0.68), s);
        metal *= 1.0 - s;
    }
    return finish(light(i.world, flat_n, n, col, rough, metal, open, pit), i.world);
}

@fragment fn fs_leaf(i: Out) -> @location(0) vec4<f32> {
    let t = sprig(i.uv);
    let cover = clamp((t.a - 0.5) / max(fwidth(t.a), 0.001) + 0.5, 0.0, 1.0);
    if cover <= 0.0 { discard; }
    let n = normalize(i.nor);
    return vec4(finish(light(i.world, n, n, i.col * t.rgb, 0.95, 0.0, open_sky(i.world, n), 1.0), i.world).rgb, cover);
}

/// Hair: strands side by side on a strip, each with its own width, colour and end.
@fragment fn fs_hair(i: Out) -> @location(0) vec4<f32> {
    let e = fwidth(i.uv.x);
    let along_px = fwidth(i.uv.y);
    if i.uv.x < 0.0 {
        // Portrait hair. Negative u encodes a lock number and a
        // continuous coordinate across the full width of the card.
        let id = floor((-i.uv.x - 1.0) * 0.5);
        let across = clamp(-i.uv.x - 1.5 - 2.0 * id, 0.0, 1.0);
        // Negative v retains the original wispy hair on the dead.
        let living = i.uv.y > 0.0;
        let count = max(floor(abs(i.uv.y) * 0.5), 1.0);
        let along = clamp(abs(i.uv.y) - count * 2.0 - 0.5, 0.0, 1.0);
        if living && distance(i.world, F.eye.xyz) > 3.5 {
            let up = normalize(i.nor);
            let sky = open_sky(i.world, up);
            let fade = smoothstep(0.0, 0.22, along) * (1.0 - smoothstep(0.58, 0.93, along));
            let alpha = fade * (1.0 - smoothstep(0.31, 0.51, abs(across - 0.5)));
            if alpha < 0.025 { discard; }
            let lit = light(i.world, up, up, i.col * 0.82, 0.78, 0.0, sky, 1.0);
            return vec4(finish(lit * (0.89 + 0.23 * up.y), i.world).rgb, alpha);
        }
        let own_lock = hash2(vec2(id, 18.0));
        let phase = own_lock.x * 6.28319;
        let bundle = across * count;
        let curve = 0.19 * sin(phase + along * 5.1)
            + 0.075 * sin(phase * 3.0 + along * 11.0);
        let fibre_u = bundle + curve;
        let own_fibre = hash2(vec2(floor(fibre_u) + id * 19.0, 5.0));
        let fibre_px = max(e * count, 0.001);
        let resolved = 1.0 - smoothstep(0.42, 1.52, fibre_px);

        // Stagger the ends, and fade the fine hairline wisps into the
        // scalp over a longer distance than the dense interior locks.
        let root = select(0.22 + 0.78 * smoothstep(0.0, 0.19, along), 0.05 + 0.95 * smoothstep(0.0, 0.27, along), living);
        let fine_end = mix(0.89, 0.74 + 0.26 * own_fibre.x, resolved);
        let tips = 1.0 - smoothstep(0.61, 1.02, along);
        let fray = 0.065 * sin(phase + along * 12.0)
            + 0.035 * sin(phase * 1.7 + along * 23.0);
        let half_width = root * select((0.19 + 0.31 * tips), (0.05 + 0.45 * tips), living);
        let edge_d = half_width - abs(across - 0.5 + fray * (0.38 + 0.62 * along));
        let edge_aa = clamp(e * 0.58, 0.012, 0.19);
        let border = select(smoothstep(-edge_aa, edge_aa + 0.023, edge_d), smoothstep(-edge_aa - 0.05, edge_aa + 0.095, edge_d + 0.12 * (own_fibre.x - 0.5) * resolved), living);
        let end_aa = clamp(along_px, 0.008, 0.12);
        let end_fade = 1.0 - smoothstep(fine_end - 0.09 - end_aa, fine_end + end_aa, along);
        let gap = abs(fract(fibre_u) - 0.5);
        let cuts = smoothstep(0.36, 0.49, gap) * resolved;
        let fringe = 1.0 - smoothstep(0.015, 0.17, edge_d);
        let split = cuts * (0.12 + 0.74 * max(fringe, 1.0 - tips));
        let start_fade = smoothstep(0.0, select(0.13, 0.39, count == 2.0 || count == 4.0), along);
        let coverage = border * end_fade * (1.0 - split) * (0.15 + 0.85 * start_fade);
        if coverage < 0.025 { discard; }

        // Groups of two or three strands remain visible after the finer
        // fibres merge. Both bands taper off with their projected width.
        let q = i.own - vec3(0.0, 1.652, 0.008);
        let mass = cloud(q * 37.0);
        let group_u = fibre_u * 0.37 + phase;
        let group_px = 0.37 * fibre_px;
        let groups = 1.0 - smoothstep(0.45, 1.5, group_px);
        let streak = blobs(vec2(group_u, along * 2.7 + id * 5.0)) - 0.5;
        let fibre = mix(1.0, select(0.71 + 0.58 * own_fibre.y, 0.62 + 0.76 * own_fibre.y, living), resolved);
        let ridge = 1.0 + resolved * 0.087 * cos(6.28319 * fibre_u) + select(groups * streak * 0.62, groups * streak * 0.21, living);
        let depth = select((0.73 + 0.45 * mass) * (0.8 + 0.24 * smoothstep(0.0, 0.48, along)), (0.49 + 0.66 * mass) * (0.95 + 0.06 * smoothstep(0.0, 0.48, along)), living);
        let hair_col = i.col * depth * fibre * ridge;

        let v = normalize(F.eye.xyz - i.world);
        let t = normalize(i.tan);
        let up = normalize(i.nor);
        let base_n = normalize(up + v * select(0.58, 0.23, living));
        let strand_n = normalize(base_n - select(0.61 * t * dot(base_n, t), 0.23 * t * dot(base_n, t), living)
            + t * (own_fibre.y - 0.5) * 0.24 * resolved);
        let sky = open_sky(i.world, up);
        let lit = light(i.world, select(up, strand_n, living), strand_n, hair_col, 0.78, 0.0, sky, 1.0);
        // Cut the broad white grazing rim on dark hair, while keeping
        // the fine changes of value which describe the comb direction.
        let grazing = 1.0 - clamp(dot(strand_n, v), 0.0, 1.0);
        let dark_hair = 1.0 - smoothstep(0.025, 0.2, hair_col.r);
        let rim_guard = 1.0 - 0.48 * dark_hair * grazing * grazing;
        let sheen = 1.0 - abs(dot(t, normalize(v + vec3(0.0, 0.84, 0.0))));
        let broad = select((0.9 + 0.21 * up.y + 0.24 * pow(sheen, 5.0)), (0.82 + 0.34 * up.y + 0.24 * pow(sheen, 6.0)), living)
            * (1.0 + 0.26 * (ridge * fibre - 1.0) * dark_hair);
        return vec4(finish(lit * broad * rim_guard, i.world).rgb, coverage);
    }
    let own = hash2(vec2(floor(i.uv.x), 3.0));
    let more = hash2(vec2(floor(i.uv.x), 11.0));
    let end = 0.72 + 0.31 * own.x;
    let left = 1.0 - smoothstep(0.52 * end, end, i.uv.y);
    let wide = (0.29 + 0.21 * own.y) * (0.15 + 0.85 * left) * step(i.uv.y, end);
    let off = abs(fract(i.uv.x) - 0.5 - 0.115 * sin(i.uv.y * 7.0 + own.x * 40.0));
    let sharp = clamp((wide - off) / max(e, 0.001) + 0.5, 0.0, 1.0);
    // Once several strands fit in one pixel, use the coverage of a
    // whole lock instead of selecting one random strand from that pixel.
    let average = 0.94 * (1.0 - smoothstep(0.56, 1.0, i.uv.y));
    let cover = mix(sharp, average, smoothstep(0.45, 1.45, e))
        * smoothstep(0.0, 0.035, i.uv.y + 0.025);
    if cover <= 0.03 { discard; }
    // Light runs along the strand: tilt the normal round it, and shift the shine from one to the next.
    let t = normalize(i.tan);
    let v = normalize(F.eye.xyz - i.world);
    let up = normalize(i.nor);
    let resolved = 1.0 - smoothstep(0.55, 1.35, e);
    let n = normalize(up * 0.9 + 0.29 * v + t * 0.32 * (more.x - 0.5) * resolved);
    let col = i.col * mix(1.0, 0.7 + 0.58 * more.y, resolved);
    let strand_n = normalize(n - 0.7 * t * dot(n, t));
    let sky = open_sky(i.world, up);
    let lit = light(i.world, up, strand_n, col, 0.57, 0.0, sky, 1.0);
    let broad = 0.91 + 0.15 * up.y;
    return vec4(finish(lit * broad, i.world).rgb, cover);
}

/// Steps to the next pixel, in the world and on the model.
struct Next { wx: vec3<f32>, wy: vec3<f32>, px: vec3<f32>, py: vec3<f32> }
/// Tilt a normal by how much the surface rises to the next pixels, in metres.
fn tilt(n: vec3<f32>, d: Next, hx: f32, hy: f32) -> vec3<f32> {
    let a = cross(d.wy, n);
    let det = dot(d.wx, a);
    return normalize(abs(det) * n - sign(det) * (hx * a + hy * cross(n, d.wx)));
}
/// Tilt a normal by the slope of the creases.
fn dent(n: vec3<f32>, p: vec3<f32>, d: Next) -> vec3<f32> {
    let h = crease(p);
    return tilt(n, d, crease(p + d.px) - h, crease(p + d.py) - h);
}
// Detail from a centimetre down, for whatever may be looked at from close by.
fn fine(p: vec3<f32>, px: f32) -> f32 {
    var s = 0.0;
    var f = 90.0;
    var k = 0.5;
    for (var i = 0; i < 5 && f * px < 0.7; i++) {
        s += (cloud(p * f) - 0.5) * k * (1.0 - smoothstep(0.3, 0.7, f * px));
        f *= 2.3;
        k *= 0.85;
    }
    return s;
}
/// Which two axes a pattern runs along here: those the surface faces least.
fn facing_axis(d: Next) -> u32 {
    let g = abs(cross(d.px, d.py));
    if g.y > 1.6 * max(g.x, g.z) { return 1u; }
    return select(2u, 0u, g.x > g.z);
}
fn laid(p: vec3<f32>, d: Next) -> vec2<f32> {
    let a = facing_axis(d);
    if a == 1u { return p.xz; }
    return select(p.xy, p.zy, a == 0u);
}
/// Threads over and under each other, thicker here and there. Metres.
fn woven(p: vec3<f32>, q: vec2<f32>, px: f32) -> f32 {
    let t = q * 3140.0; // 2 mm to a pair
    let near = 1.0 - smoothstep(0.0007, 0.0016, px);
    let slub = cloud(vec3(q.x * 500.0, q.y * 30.0, 1.0)) + cloud(vec3(q.x * 30.0, q.y * 500.0, 7.0)) - 1.0;
    return 0.00016 * near * (sin(t.x) * sin(t.y) + 0.7 * sin(t.x + t.y)) + 0.0002 * slub * (1.0 - smoothstep(0.001, 0.003, px)) + 0.0004 * fine(p, px);
}
/// One column of V-shaped loops to a unit of u, one row to a unit of v.
fn stitch(q: vec2<f32>) -> f32 {
    let u = fract(q.x) - 0.5;
    let v = fract(q.y - 1.1 * abs(u) + 0.3) - 0.5;
    let leg = 1.0 - smoothstep(0.1, 0.27, abs(abs(u) - 0.24));
    return leg * (1.0 - 2.2 * v * v * 1.6);
}
/// Grain: small plates with creases between them. Metres.
fn hide(p: vec3<f32>, q: vec2<f32>, px: f32) -> f32 {
    let near = 1.0 - smoothstep(0.0006, 0.002, px);
    var h = 0.0005 * fine(p, px);
    if near > 0.0 { h += 0.00028 * near * (smoothstep(0.0, 0.35, cracks(q * 420.0 + 2.0 * cloud(p * 60.0))) - 0.7); }
    return h;
}
/// Height of skin in metres, and how much darker hair and folds make it. For faces `uv` is stubble + 10, and age.
fn pores(p: vec3<f32>, px: f32, uv: vec2<f32>) -> vec2<f32> {
    let near = 1.0 - smoothstep(0.0004, 0.0012, px);
    var h = 0.00035 * fine(p, px);
    var dark = 0.0;
    if near > 0.0 {
        let pit = smoothstep(0.62, 0.8, cloud(p * 820.0)) * near;
        h -= 0.00014 * pit;
        dark += 0.12 * pit;
    }
    if uv.x >= 11.5 {
        let q = p - vec3(0.0, 1.652, 0.008);
        let x = abs(q.x);
        let age = uv.y;
        let visible = 1.0 - smoothstep(0.0015, 0.0045, px);
        let forehead = smoothstep(0.021, 0.031, q.y)
            * (1.0 - smoothstep(0.052, 0.072, q.y))
            * (1.0 - smoothstep(0.027, 0.054, x)) * smoothstep(0.038, 0.067, q.z);
        let warp = cloud(vec3(q.x * 60.0, q.y * 32.0, 7.0 + age * 4.0));
        let level = q.y + 0.003 * warp + 0.0035 * sin(q.x * 46.0 + age)
            + 0.0012 * sin(q.x * 119.0 + 2.0 * age);
        let wrinkle = 1.0 - smoothstep(0.025, 0.16, abs(fract(level * 113.0) - 0.5));
        let crow = vec2(x - 0.043, q.y + 0.002);
        let fan = smoothstep(0.003, 0.009, crow.x)
            * (1.0 - smoothstep(0.015, 0.026, length(crow)))
            * (1.0 - smoothstep(0.006, 0.015, abs(crow.y)))
            * smoothstep(0.025, 0.05, q.z);
        let ray = atan2(crow.y, max(crow.x, 0.0001)) * 2.48 + 0.23 * warp;
        let creased = 1.0 - smoothstep(0.04, 0.23, abs(fract(ray) - 0.5));
        let worry = (1.0 - smoothstep(0.0004, 0.0017,
            abs(x - 0.0047 - 0.0018 * warp - 0.12 * (q.y - 0.02))))
            * smoothstep(0.008, 0.019, q.y)
            * (1.0 - smoothstep(0.026, 0.042, q.y))
            * smoothstep(0.06, 0.08, q.z);
        let folds = clamp(wrinkle * forehead * (0.43 + 0.57 * warp)
            + fan * creased + 0.8 * worry, 0.0, 1.0)
            * age * visible;
        h *= 0.39;
        dark *= 0.58;
        // Pore pits break up the flat planes of the cheeks even under
        // an overcast sky with almost no directional specular light.
        let pits = smoothstep(0.56, 0.82, cloud(q * 682.0 + 13.7))
            * (1.0 - smoothstep(0.00076, 0.00195, px));
        h -= 0.00028 * folds + 0.000031 * pits;
        dark += 0.091 * pits;
        dark += 0.26 * folds;
        // Local density was calculated on the actual jaw and upper lip
        // when the mesh was built. It therefore follows long and short
        // faces, the mouth corners and the shape of the beard.
        // The .375 guard interval is intentional. Never decode zero
        // stubble with fract at an integer interpolation boundary.
        let band = floor((uv.x - 12.0) * 0.5);
        let density = clamp(uv.x - 12.375 - 2.0 * band, 0.0, 1.0);
        let stubble = max(density - 0.002, 0.0);
        let resolved = 1.0 - smoothstep(0.00055, 0.0018, px);
        let whisker = smoothstep(0.62, 0.81, cloud(q * vec3(1020.0, 670.0, 1020.0)));
        let patchy = 0.73 + 0.44 * cloud(q * 105.0);
        dark += stubble * patchy * (0.145 + 0.45 * mix(0.22, whisker, resolved));
        h += stubble * whisker * 0.000085 * resolved;
        return vec2(h, min(dark, 0.77));
    }
    if uv.x >= 10.0 {
        let q = p - vec3(0.0, 1.652, 0.008);
        let x = abs(q.x);
        let sway = 0.6 * cloud(vec3(q.x * 45.0, q.y * 20.0, 2.0));
        // Across the forehead, out from the corners of the eyes, and round the mouth.
        let brow = smoothstep(0.03, 0.036, q.y) * (1.0 - smoothstep(0.058, 0.068, q.y)) * (1.0 - smoothstep(0.03, 0.05, x)) * step(0.03, q.z);
        let l1 = 1.0 - smoothstep(0.05, 0.22, abs(fract(q.y * 105.0 + sway) - 0.5));
        let c = vec2(x - 0.04, q.y + 0.002);
        let side = smoothstep(0.011, 0.014, c.x) * (1.0 - smoothstep(0.02, 0.028, length(c))) * (1.0 - smoothstep(0.009, 0.016, abs(c.y)));
        let l2 = 1.0 - smoothstep(0.05, 0.25, abs(fract(atan2(c.y, c.x) * 2.6 + sway * 0.5) - 0.5));
        let fold = clamp(brow * l1 + side * l2, 0.0, 1.0) * uv.y;
        h -= 0.0007 * fold;
        dark += 0.22 * fold;
        // Stubble, hair by hair.
        let line = select(-0.04 - (1.0 - min(x / 0.055, 1.0)) * 0.004, -0.02, x > 0.06);
        let grows = (1.0 - smoothstep(line - 0.012, line, q.y)) * smoothstep(-0.135, -0.112, q.y) * smoothstep(-0.01, 0.01, q.z) * (1.0 - (1.0 - smoothstep(0.022, 0.029, x)) * (1.0 - smoothstep(0.008, 0.012, abs(q.y + 0.0625))));
        let dots = mix(0.3, smoothstep(0.6, 0.72, cloud(p * vec3(1100.0, 750.0, 1100.0))), near);
        dark += (uv.x - 10.0) * grows * (0.62 * dots + 0.16);
    }
    return vec2(h, min(dark, 0.85));
}
/// Dried and split skin: height in metres, raw flesh, and veins.
fn rotten(p: vec3<f32>, px: f32) -> vec3<f32> {
    let bend = p + 0.03 * vec3(cloud(p * 17.0), cloud(p * 17.0 + 5.0), cloud(p * 17.0 + 9.0));
    let sore = smoothstep(0.6, 0.625, cloud(p * 13.0) * 0.6 + cloud(p * 41.0) * 0.25 + cloud(p * 170.0) * 0.15);
    let vein = 1.0 - smoothstep(0.012, 0.045, abs(cloud(bend * 20.0 + 3.0) - 0.5) + 0.02 * cloud(p * 300.0));
    let near = 1.0 - smoothstep(0.0012, 0.004, px);
    let split = 1.0 - smoothstep(0.0, 0.07, abs(cloud(bend * vec3(95.0, 40.0, 95.0)) - 0.5));
    return vec3(0.0012 * fine(p, px) - 0.0006 * split * near - 0.0022 * sore + 0.0007 * vein, sore, vein * (1.0 - sore));
}
/// Where the colour laid on is red enough to be raw flesh, with a torn edge.
fn gash(col: vec3<f32>, p: vec3<f32>) -> f32 {
    let red = col.r / max(col.g, 0.001);
    return smoothstep(1.9, 1.98, red + 0.7 * (cloud(p * 28.0) * 0.6 + cloud(p * 110.0) * 0.4 - 0.5));
}
/// Rows of pits, 1 between them and 0 at the bottom.
fn pits(p: vec3<f32>) -> f32 { return smoothstep(0.25, 0.45, cloud(p * vec3(140.0, 140.0, 90.0))) * (0.75 + 0.25 * cloud(p * 400.0)); }
fn furry(p: vec3<f32>, near: f32) -> f32 {
    return 0.0012 * mix(0.5, 0.55 * cloud(p * vec3(620.0, 620.0, 70.0)) + 0.45 * cloud(p * vec3(1300.0, 1300.0, 150.0) + 3.0), near) + 0.0012 * cloud(p * vec3(130.0, 130.0, 30.0));
}
/// Colour of bark, and how far it stands out in metres. `uv` is the turn round the limb and metres along it, plus 64
/// for each kind of tree in `Bark`. `px` is the metres to a pixel.
fn bark(uv: vec2<f32>, px: f32) -> vec4<f32> {
    let kind = u32(uv.y / 64.0);
    let y = uv.y - f32(kind) * 64.0;
    let round = vec2(cos(uv.x * 6.28319), sin(uv.x * 6.28319));
    let near = 1.0 - smoothstep(0.004, 0.02, px);
    let foot = 1.0 - smoothstep(0.15, 1.1, y + 0.5 * cloud(vec3(round * 1.5, y * 2.0)));
    let fine = (cloud(vec3(round * 22.0, y * 160.0)) - 0.5) * near;
    // Furrows: long plates between dark cracks that wander and meet.
    let wander = vec3(round * 4.2, y * 4.5) + 0.8 * vec3(cloud(vec3(round * 3.0, y * 5.0)), cloud(vec3(round * 3.0, y * 5.0 + 40.0)), 0.0);
    let furrow = smoothstep(0.0, 0.28, abs(cloud(wander) - 0.5) + 0.35 * abs(cloud(wander * vec3(2.1, 2.1, 2.6) + 9.0) - 0.5) - 0.02);
    // Lenticels: short dark lines across.
    let line = smoothstep(0.68, 0.76, cloud(vec3(round * 2.6, y * 75.0)) * 0.75 + cloud(vec3(round * 5.0 + 7.0, y * 9.0)) * 0.3);
    var c = vec3(1.0);
    var h = 0.0;
    if kind == 0u { // birch: white sheets, dark scars, and a black, broken foot
        let scar = smoothstep(0.66, 0.74, cloud(vec3(round * 1.7 + 20.0, y * 6.5)) + 0.12 * (cloud(vec3(round * 9.0, y * 30.0)) - 0.5));
        let peel = smoothstep(0.5, 0.56, cloud(vec3(round * 1.3 + 50.0, y * 13.0)));
        c = mix(vec3(1.0), vec3(0.92, 0.77, 0.63), 0.75 * peel) * (0.82 + 0.3 * cloud(vec3(round * 2.0, y * 3.0)));
        c = mix(c, vec3(0.2, 0.17, 0.15), max(line * 0.8, scar));
        c = mix(c, mix(vec3(0.09, 0.08, 0.075), vec3(0.42, 0.38, 0.34), furrow), foot);
        h = 0.0012 * peel - 0.0015 * line - 0.004 * scar + 0.011 * furrow * foot;
    } else if kind == 1u { // willow
        c = mix(vec3(0.28, 0.24, 0.2), vec3(1.15), furrow);
        h = 0.012 * furrow;
    } else if kind == 2u { // spruce: small round scales
        let q = vec3(round * 5.0, y * 24.0);
        let scale = smoothstep(0.02, 0.2, abs(cloud(q) - 0.5)) * 0.7 + 0.3 * smoothstep(0.02, 0.2, abs(cloud(q * 1.9 + 5.0) - 0.5));
        c = mix(vec3(0.38, 0.3, 0.27), mix(vec3(1.25, 1.05, 0.95), vec3(0.95, 1.0, 1.0), cloud(q * 0.6 + 9.0)), scale);
        h = 0.005 * scale;
    } else if kind == 5u { // bare: grey wood that splits along the grain
        let grown = cloud(vec3(round * 9.0, y * 1.3)) * 0.6 + cloud(vec3(round * 26.0, y * 4.0)) * 0.4 * near + 0.2 * (1.0 - near);
        let split = smoothstep(0.0, 0.07, abs(cloud(vec3(round * 3.2 + 3.0, y * 0.9)) - 0.5) + 0.05 * grown);
        c = vec3(1.0) * (0.5 + grown) * mix(0.25, 1.0, split);
        h = 0.003 * grown + 0.006 * split;
    } else { // poplar and rowan: smooth and grey, cracked at the foot
        c = vec3(1.0) * (0.8 + 0.35 * cloud(vec3(round * 2.5, y * 4.0)));
        c = mix(c, vec3(0.45, 0.4, 0.36), line * 0.85);
        c = mix(c, mix(vec3(0.3, 0.27, 0.23), vec3(0.95), furrow), foot);
        // Moss and yellow lichen on the weather side.
        c = mix(c, vec3(1.1, 1.05, 0.5), 0.5 * smoothstep(0.62, 0.72, cloud(vec3(round * 3.0 + 80.0, y * 7.0))));
        h = 0.0015 * line + 0.011 * furrow * foot;
    }
    return vec4(c * (1.0 + 0.7 * fine), h + 0.0012 * fine);
}
/// Creases in worn cloth: sharp valleys, mostly running across the body.
fn crease(p: vec3<f32>) -> f32 {
    let q = p + 0.09 * vec3(cloud(p * 5.0), cloud(p * 5.0 + 9.0), cloud(p * 5.0 + 5.0));
    return 0.03 * sqrt(pow(cloud(q * vec3(6.0, 13.0, 6.0)) - 0.5, 2.0) + 0.0025) + 0.006 * abs(cloud(q * vec3(19.0, 27.0, 19.0)) - 0.5);
}
@fragment fn fs_ground(i: Out) -> @location(0) vec4<f32> {
    let p = i.world.xz;
    let grey = vec3(0.333);
    let m = textureSample(mask, smooth_s, (p - F.map.xy) / F.map.zw).rgb;
    let r = textureSample(cols, tile, p / 5.0, 7);
    let cs = textureSample(cols, tile, p / 4.0, 8);
    let c = mix(cs.rgb, vec3(dot(cs.rgb, grey)), 0.6);
    // Volcanic soil: greyer and darker than the source photo.
    let gs = textureSample(cols, tile, p / 4.0, 9);
    let g = mix(gs.rgb, vec3(dot(gs.rgb, grey)), 0.92) * 0.8;
    let g2 = textureSample(cols, tile, p / 23.0, 9).rgb;
    let b = textureSample(cols, tile, p / 3.5, 6);
    let large = dot(g2, grey);           // breaks up tiling
    let fine = dot(g, grey);
    // Dead yellow grass in what used to be parks, grey stone elsewhere, and moss on both.
    let moss = smoothstep(0.42, 0.62, blobs(p / 4.3) * 0.6 + blobs(p / 1.3) * 0.25 + (large - 0.35) * 0.8);
    var col = mix(g * 0.85, g * vec3(0.92, 0.91, 0.7) + vec3(0.01, 0.01, 0.0), m.b * 0.8);
    col = mix(col, g * vec3(0.86, 0.95, 0.4), moss * 0.85);
    // Pavement and asphalt, with soil creeping over the edges and through the cracks.
    let creep = smoothstep(0.25, 0.75, m.g + (fine - 0.35) * 0.9 + (large - 0.35) * 0.8);
    col = mix(col, c * 0.62, creep * step(0.05, m.g));
    var pit = mix(gs.a, cs.a, creep * step(0.05, m.g));
    let tar = smoothstep(0.35, 0.65, m.r + (large - 0.35) * 0.5);
    col = mix(col, r.rgb * 0.55, tar);
    pit = mix(pit, r.a, tar);
    let scorch = i.col.r;
    let debris = smoothstep(0.35, 0.6, i.col.g * (0.45 + 1.4 * large));
    col = mix(col, b.rgb * 0.55, debris * (1.0 - 0.5 * tar));
    pit = mix(pit, b.a, debris * (1.0 - 0.5 * tar));
    col = mix(col, vec3(dot(col, grey)) * vec3(0.3, 0.27, 0.24), scorch);
    let hard = clamp(max(tar, creep * step(0.05, m.g)), 0.0, 1.0) * (1.0 - debris);
    let away = distance(i.world, F.eye.xyz);
    // Broken asphalt: a net of cracks, wider where frost got in.
    var lift = dot(col, grey) * mix(0.22, 0.1, hard);
    if hard > 0.05 && away < 90.0 {
        let warp = (vec2(large, fine) - 0.35) * 1.3;
        let gap = cracks(p / 2.7 + warp);
        let w = 0.012 + 0.07 * smoothstep(0.3, 0.5, textureSampleLevel(cols, tile, p / 41.0, 9, 3.0).g);
        let c1 = (1.0 - smoothstep(w * 0.4, w, gap)) * hard * (1.0 - smoothstep(50.0, 90.0, away));
        col = mix(col, vec3(0.035, 0.032, 0.026), c1 * 0.85);
        lift -= c1 * 0.035;
    }
    // Paving slabs in staggered rows, sunk and tilted.
    let slab = creep * step(0.05, m.g) * (1.0 - tar) * (1.0 - debris) * (1.0 - smoothstep(25.0, 60.0, away));
    if slab > 0.02 {
        let row = floor(p.y / 0.6);
        let q = vec2(p.x / 0.6 + 0.5 * (row - 2.0 * floor(row / 2.0)), p.y / 0.6);
        let id = floor(q);
        let e = min(fract(q), 1.0 - fract(q));
        let own = fract(sin(dot(id, vec2(12.99, 78.23))) * 43758.5);
        let joint = 1.0 - smoothstep(0.02, 0.05, min(e.x, e.y));
        col *= 1.0 + slab * (0.3 * (own - 0.5) - 0.5 * joint);
        col = mix(col, vec3(0.075, 0.085, 0.03), slab * joint * moss);
        lift += slab * (0.025 * (own - 0.5) - 0.03 * joint);
    }
    let N = normalize(i.nor);
    let open = open_sky(i.world, N);
    // Standing water in the hollows.
    let wet = smoothstep(0.69 - 0.2 * F.air.wet, 0.73 - 0.14 * F.air.wet, blobs(p / 6.5) * 0.72 + blobs(p / 1.9) * 0.28 + (fine - 0.35) * 0.1) * (1.0 - scorch) * (0.35 + 0.65 * hard) * smoothstep(0.985, 0.998, N.y);
    col *= (1.0 - 0.55 * wet) * (1.0 - 0.3 * F.air.wet * open);
    let snow = F.air.white * open * smoothstep(0.1, 0.45, F.air.white * 0.75 + (large - 0.35) * 0.9 - wet * 0.5 - hard * 0.12);
    col = mix(col, vec3(0.62, 0.65, 0.68), snow);
    lift *= 1.0 - 0.6 * snow;
    pit = mix(pit, 1.0, max(wet, 0.6 * snow));
    // Relief from the textures themselves, so light catches every stone.
    let dpx = dpdx(i.world);
    let dpy = dpdy(i.world);
    let r1 = cross(dpy, N);
    let r2 = cross(N, dpx);
    let det = dot(dpx, r1);
    // Capped, or far stones turn to pepper.
    var slope = (dpdx(lift) * r1 + dpdy(lift) * r2) / max(abs(det), 1e-9) * sign(det) * (1.0 - wet) * (1.0 - smoothstep(8.0, 50.0, away));
    slope *= min(1.0, 0.55 / max(length(slope), 1e-5));
    let n = normalize(N - slope);
    var o = light(i.world, N, n, col * 1.15, mix(0.95, 0.15, wet * (1.0 - snow)), 0.0, open, pit);
    let glance = pow(1.0 - clamp(dot(N, normalize(F.eye.xyz - i.world)), 0.0, 1.0), 3.0);
    o = mix(o, F.air.fog * open, wet * (1.0 - snow) * (0.1 + 0.75 * glance));
    return finish(o, i.world);
}

// -------------------------------------------------------------------- sky
struct SkyOut { @builtin(position) clip: vec4<f32>, @location(0) far: vec4<f32> }
@vertex fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let q = vec2(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0);
    var o: SkyOut;
    o.clip = vec4(q, 0.0, 1.0);
    o.far = F.unclip * vec4(q, 1.0, 1.0);
    return o;
}
/// Curtains of light over clear nights, green below and violet at the top.
fn northern_lights(d: vec3<f32>) -> vec3<f32> {
    let k = smoothstep(0.2, 0.06, F.air.day) * smoothstep(0.7, 0.3, F.air.cover) * smoothstep(0.05, 0.3, d.y);
    if k <= 0.0 { return vec3(0.0); }
    var c = vec3(0.0);
    for (var i = 0; i < 12; i++) {
        let h = f32(i) / 12.0;
        let p = d.xz / d.y * (1.0 + 0.5 * h);
        // The lights lie from east to west, and wave slowly.
        let bend = blobs(vec2(p.x * 0.5 + F.air.time * 0.02, 3.0)) * 2.4 + 0.35 * blobs(vec2(p.x * 2.3 - F.air.time * 0.07, 9.0));
        let off = p.y + 2.6 - bend;
        let ray = 0.35 + 0.65 * blobs(vec2(p.x * 7.0 + F.air.time * 0.15, 5.0));
        c += exp(-off * off * 26.0) * ray * mix(vec3(0.05, 0.6, 0.22), vec3(0.3, 0.08, 0.42), h) * (1.0 - h);
    }
    return c * k * 0.16;
}
@fragment fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
    let d = normalize(i.far.xyz);
    var p = d.xz / (max(d.y, 0.0) + 0.12) * 0.9 - F.air.drift;
    var n = 0.0;
    for (var o = 1.0; o < 32.0; o *= 2.0) {
        n += blobs(p * o + o * 17.0) * 0.5 / o;
    }
    let sun = max(dot(d, F.air.to), 0.0);
    let blue = mix(vec3(0.26, 0.43, 0.66), vec3(0.03, 0.12, 0.37), sqrt(max(d.y, 0.0))) + F.air.sun * (pow(sun, 900.0) * 3.0 + pow(sun, 12.0) * 0.04);
    let cloud = mix(F.air.dark, F.air.pale, clamp((n - 0.32) * 2.6, 0.0, 1.0));
    let c = vivid(mix(blue, cloud, smoothstep(0.62, 0.9, n + F.air.cover * 0.9)), outdoors());
    return grade(mix(F.air.fog, c * F.air.day + northern_lights(d), clamp(d.y * 4.5 - 0.1, 0.0, 1.0)) + F.air.flash * F.air.pale);
}

// ------------------------------------------------- smoke, flashes, drops, holes, rain and snow
struct Puff {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) col: vec4<f32>,
    @location(2) @interpolate(flat) kind: u32,
    @location(3) world: vec3<f32>,
    @location(4) @interpolate(flat) seed: vec2<f32>,
}
fn corner(i: u32) -> vec2<f32> {
    return array(vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(1.0, 1.0))[i];
}
/// Quad along `axis`, turned to the eye.
fn streak(at: vec3<f32>, axis: vec3<f32>, size: f32, uv: vec2<f32>) -> vec3<f32> {
    return at + axis * uv.x + normalize(cross(axis, at - F.eye.xyz)) * size * uv.y;
}
/// Quad facing `n`.
fn facing(at: vec3<f32>, n: vec3<f32>, size: f32, uv: vec2<f32>) -> vec3<f32> {
    let u = normalize(cross(select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(n.y) > 0.9), n));
    return at + (u * uv.x + cross(n, u) * uv.y) * size;
}
@vertex fn vs_sprite(@builtin(vertex_index) i: u32, @location(0) pos: vec3<f32>, @location(1) size: f32, @location(2) axis: vec3<f32>, @location(3) kind: f32, @location(4) col: vec4<f32>) -> Puff {
    var o: Puff;
    o.uv = corner(i);
    o.kind = u32(kind);
    if o.kind == 1u { o.world = streak(pos, axis, size, o.uv); } else if o.kind == 8u {
        // A foot, the way it went: that is in the colour.
        let n = normalize(axis);
        let h = vec3(col.r, 0.0, col.g);
        let f = normalize(h - n * dot(h, n));
        o.world = pos + (cross(n, f) * o.uv.x * 0.42 + f * o.uv.y) * size;
    } else if o.kind == 3u || o.kind > 5u { o.world = facing(pos, axis, size, o.uv); } else { o.world = facing(pos, normalize(F.eye.xyz - pos), size, o.uv); }
    o.clip = F.clip * vec4(o.world, 1.0);
    // Holes lie on a surface; keep them clear of it at any distance.
    if o.kind == 3u { o.clip.z *= 1.004; }
    if o.kind > 5u { o.clip.z *= 1.015; }
    o.col = col;
    // Lit ones take the light of the place.
    if o.kind == 0u || o.kind == 4u || o.kind == 7u { o.col = vec4(grade(col.rgb * indoors() * (0.12 + 1.1 * open_sky(pos, vec3(0.0)))).rgb, col.a); }
    o.seed = axis.xy * 9.0 + pos.xz * f32(o.kind == 3u || o.kind > 5u);
    return o;
}
/// Drops and flakes fill a box around the eye that wraps round as you move.
@vertex fn vs_fall(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Puff {
    let box = vec3(26.0, 18.0, 26.0);
    let h = vec3(hash2(vec2(f32(k), 3.0)), hash2(vec2(f32(k), 8.0)).x);
    let wet = hash2(vec2(f32(k), 5.0)).x * (F.air.rain + F.air.snow) < F.air.rain;
    let fallen = select(F.air.snowfall, F.air.rainfall, wet);
    var at = F.eye.xyz + (fract(h + fallen - F.eye.xyz / box) - 0.5) * box;
    var o: Puff;
    o.uv = corner(i);
    if wet {
        o.kind = 5u;
        o.world = streak(at, (F.air.wind + vec3(0.0, -13.0, 0.0)) * 0.022, 0.006, o.uv);
        o.col = vec4(F.air.fog * 0.75 + 0.18 * F.air.day, 0.34);
    } else {
        o.kind = 4u;
        at += 0.25 * sin(F.air.time * 1.3 + h * 40.0);
        o.world = facing(at, normalize(F.eye.xyz - at), 0.009 + 0.012 * h.x, o.uv);
        o.col = vec4(0.8, 0.82, 0.84, 0.9);
    }
    let q = (F.roof * vec4(at, 1.0)).xyz;
    let sky = textureSampleCompareLevel(shadow_map, shadow_s, q.xy * vec2(0.5, -0.5) + 0.5, 3, q.z);
    o.clip = select(vec4(0.0), F.clip * vec4(o.world, 1.0), sky > 0.5 && distance(at, F.eye.xyz) > 0.7);
    return o;
}
@fragment fn fs_sprite(i: Puff) -> @location(0) vec4<f32> {
    let r = length(i.uv);
    let c = i.col;
    if i.kind == 1u { // streak of light
        return vec4(c.rgb * c.a * (1.0 - i.uv.y * i.uv.y) * (1.0 - i.uv.x * i.uv.x), 0.0);
    }
    if i.kind == 2u { // burning gas: a hot middle and ragged tongues
        let a = atan2(i.uv.y, i.uv.x);
        let tongue = 0.35 + 0.65 * pow(blobs(vec2(cos(a), sin(a)) * 2.3 + i.seed), 2.0);
        let f = clamp(1.0 - r / tongue, 0.0, 1.0);
        return vec4((c.rgb * f + vec3(1.0, 0.9, 0.7) * f * f * f) * c.a, 0.0);
    }
    if i.kind == 3u { // bullet hole: a dark pit in a chipped, cracked rim
        let a = atan2(i.uv.y, i.uv.x);
        let rag = blobs(vec2(cos(a), sin(a)) * 3.0 + i.seed);
        let pit = 1.0 - smoothstep(0.2, 0.32, r + rag * 0.12);
        let rim = (1.0 - smoothstep(0.3, 0.75, r + rag * 0.5)) * 0.45;
        return vec4(0.0, 0.0, 0.0, max(pit * 0.92, rim) * c.a);
    }
    if i.kind == 4u { // drop
        let a = c.a * (1.0 - smoothstep(0.75, 1.0, r));
        return vec4(c.rgb * a, a);
    }
    if i.kind == 5u { // rain
        let a = c.a * (1.0 - abs(i.uv.y)) * (1.0 - i.uv.x * i.uv.x);
        return vec4(c.rgb * a, a);
    }
    if i.kind == 6u { // soot: black where it burned, streaks outwards
        let a = atan2(i.uv.y, i.uv.x);
        let rag = blobs(vec2(cos(a), sin(a)) * 4.0 + i.seed) * 0.6 + blobs(i.uv * 5.0 + i.seed) * 0.4;
        return vec4(0.0, 0.0, 0.0, c.a * (1.0 - smoothstep(0.12, 0.55 + 0.45 * rag, r)) * (0.75 + 0.25 * rag));
    }
    if i.kind == 7u { // blood: a pool with ragged edges, and drops around it
        let a = atan2(i.uv.y, i.uv.x);
        let edge = 0.42 + 0.35 * blobs(vec2(cos(a), sin(a)) * 1.7 + i.seed);
        let drops = smoothstep(0.76, 0.8, blobs(i.uv * 7.0 + i.seed)) * (1.0 - smoothstep(0.8, 1.0, r));
        let k = c.a * max(1.0 - smoothstep(edge - 0.06, edge, r), drops);
        return vec4(c.rgb * k, k);
    }
    if i.kind == 8u { // a boot: sole and heel
        let sole = length((i.uv - vec2(0.0, 0.3)) / vec2(0.85, 0.62));
        let heel = length((i.uv - vec2(0.0, -0.68)) / vec2(0.62, 0.3));
        return vec4(0.0, 0.0, 0.0, c.a * (1.0 - smoothstep(0.75, 1.0, min(sole, heel))));
    }
    let a = c.a * clamp((1.0 - r) * 1.6, 0.0, 1.0) * smoothstep(0.15, 0.65, blobs(i.uv * 2.2 + i.seed) + 0.35 * (1.0 - r));
    return vec4(c.rgb * a, a);
}
