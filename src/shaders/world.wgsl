// Everything in the 3D world: static geometry, models, terrain, sky and shadows.
struct Light { pos: vec4<f32>, color: vec4<f32> } // pos.w = range
struct Frame {
    clip: mat4x4<f32>,
    unclip: mat4x4<f32>,          // clip space to directions, for the sky
    shadow: array<mat4x4<f32>, 3>,
    splits: vec4<f32>,            // cascade ends, metres; w = number of lights
    eye: vec4<f32>,
    ahead: vec4<f32>,
    half: vec4<f32>,              // map half size, crater x and z
    lights: array<Light, 16>,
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
@group(0) @binding(8) var sky: texture_2d<f32>;
@group(1) @binding(0) var<storage, read> insts: array<Inst>;
@group(2) @binding(0) var<uniform> cascade: mat4x4<f32>;

const SUN = vec3(-0.6408, 0.5684, 0.5167);
const SUN_COL = vec3(6.5, 5.15, 3.05);
const FOG = vec3(0.243, 0.243, 0.162);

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
@vertex fn vs_model(v: V, @location(5) bone: vec4<u32>, @builtin(instance_index) i: u32) -> Out {
    return out(v, place(vec4(v.pos, 1.0), i, bone), normalize(place(vec4(v.nor.xyz, 0.0), i, bone)), place(vec4(v.tan.xyz, 0.0), i, bone), insts[i].m[3].rgb);
}
@vertex fn vs_shadow_world(v: V) -> @builtin(position) vec4<f32> {
    return cascade * vec4(v.pos, 1.0);
}
@vertex fn vs_shadow_model(v: V, @location(5) bone: vec4<u32>, @builtin(instance_index) i: u32) -> @builtin(position) vec4<f32> {
    return cascade * vec4(place(vec4(v.pos, 1.0), i, bone), 1.0);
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
fn shade(world: vec3<f32>, n: vec3<f32>) -> f32 {
    let depth = dot(world - F.eye.xyz, F.ahead.xyz);
    if depth > F.splits.z { return 1.0; }
    var c = 0;
    if depth > F.splits.x { c = 1; }
    if depth > F.splits.y { c = 2; }
    let texel = array(0.02, 0.05, 0.14)[c];
    let q = (F.shadow[c] * vec4(world + n * texel * 1.6 + SUN * texel, 1.0)).xyz;
    let uv = q.xy * vec2(0.5, -0.5) + 0.5;
    var s = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            s += textureSampleCompareLevel(shadow_map, shadow_s, uv + vec2(f32(x), f32(y)) / 2048.0, c, q.z);
        }
    }
    return mix(s / 9.0, 1.0, smoothstep(F.splits.z * 0.85, F.splits.z, depth));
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
    let fr = f0 + (1.0 - f0) * pow(1.0 - max(dot(v, h), 0.0), 5.0);
    return fr * (a * a / (3.14159 * d * d) * vis);
}
fn light(world: vec3<f32>, flat_n: vec3<f32>, n: vec3<f32>, albedo: vec3<f32>, rough: f32, metal: f32) -> vec3<f32> {
    let v = normalize(F.eye.xyz - world);
    let f0 = mix(vec3(0.03), albedo, metal);
    let base = albedo * (1.0 - metal) / 3.14159;
    // Overcast sky above, brown bounce below.
    let amb = mix(vec3(0.30, 0.29, 0.25), vec3(0.42, 0.50, 0.53), n.y * 0.5 + 0.5);
    let nv = max(dot(n, v), 0.0);
    let rim = f0 + (max(vec3(1.0 - rough), f0) - f0) * pow(1.0 - nv, 5.0);
    var c = amb * (albedo * (1.0 - metal) + rim * mix(1.0, 0.35, rough));
    let nl = dot(n, SUN);
    if nl > 0.0 && dot(flat_n, SUN) > 0.0 {
        c += SUN_COL * nl * shade(world, flat_n) * (base + ggx(n, v, SUN, max(rough, 0.12), f0));
    }
    for (var i = 0; i < i32(F.splits.w); i++) {
        let l = F.lights[i];
        let d = l.pos.xyz - world;
        let r2 = dot(d, d);
        let q = r2 / (l.pos.w * l.pos.w);
        if q < 1.0 {
            let dir = d / sqrt(r2);
            let w = (1.0 - q * q) * (1.0 - q * q) / max(r2, 0.04);
            c += l.color.rgb * max(dot(n, dir), 0.0) * w * (base + ggx(n, v, dir, max(rough, 0.2), f0));
        }
    }
    return c;
}
// Fog, the washed-out green-brown grade, and a soft shoulder.
fn finish(c0: vec3<f32>, world: vec3<f32>) -> vec4<f32> {
    let d = distance(world, F.eye.xyz) * 0.0011;
    return grade(mix(FOG, c0, exp(-d * d)));
}
fn grade(c0: vec3<f32>) -> vec4<f32> {
    var c = c0 * vec3(1.02, 1.0, 0.96);
    c = mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, 0.88);
    c = c * (1.0 + c * 0.12) / (c + 0.72);
    return vec4(pow(clamp(c, vec3(0.0), vec3(1.0)), vec3(1.0 / 2.2)), 1.0);
}

// --------------------------------------------------------------- surfaces
@fragment fn fs_world(i: Out, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let layer = min(i.mat, 6u);
    let tex = textureSample(cols, tile, i.uv, layer).rgb;
    let bump = textureSample(nors, tile, i.uv, layer).xyz * 2.0 - 1.0;
    let fw = fwidth(i.uv);
    var n = normalize(i.nor);
    if !front && n.y < 0.98 { n = -n; }
    let flat_n = n;
    var col = i.col;
    var rough = 0.95;
    var metal = 0.0;
    let p = i.own;
    let next = Next(dpdx(i.world), dpdy(i.world), dpdx(p), dpdy(p));
    if i.mat < 7u {
        col *= tex * 1.5;
        let t = normalize(i.tan - n * dot(i.tan, n) + vec3(1e-5));
        n = normalize(t * bump.x + cross(n, t) * bump.y + n * bump.z);
        rough = array(0.95, 0.7, 0.95, 0.95, 0.95, 0.6, 1.0)[i.mat];
        if i.mat == 5u { metal = 0.3; }
    } else if i.mat == 8u {
        return finish(i.col, i.world);
    } else if i.mat == 9u { // facade
        let q = abs(fract(i.uv) - vec2(0.5, 0.455));
        let e = max(fw, vec2(0.001));
        let w = clamp((vec2(0.24, 0.225) - q) / e + 0.5, vec2(0.0), vec2(1.0));
        // Too far off to tell windows apart: use their average.
        col *= mix(0.95, 0.1, mix(w.x * w.y, 0.216, smoothstep(0.3, 0.9, max(fw.x, fw.y))));
    } else if i.mat == 10u { // water
        let q = i.world.xz;
        n = normalize(vec3(blobs(q * 0.8) - 0.5, 18.0, blobs(q * 0.8 + 40.0) - 0.5) + vec3(blobs(q * 3.1) - 0.5, 0.0, blobs(q * 3.1 + 70.0) - 0.5) * 0.6);
        rough = 0.14;
    } else if i.mat == 11u { // painted metal
        let c = cloud(p * 9.0) * 0.6 + cloud(p * 31.0) * 0.3 + cloud(p * 90.0) * 0.1;
        let chip = smoothstep(0.56, 0.6, c);
        let rust = vec3(0.13, 0.055, 0.025) * (0.6 + cloud(p * 60.0));
        col = mix(col * (0.72 + 0.5 * cloud(p * 5.0)), rust, chip);
        rough = mix(0.5, 0.9, chip);
        metal = 0.2;
    } else if i.mat == 12u { // cloth
        n = dent(n, p, next);
        let weave = sin(p.x * 900.0) * sin(p.y * 900.0 + p.z * 700.0);
        col *= (0.62 + 0.6 * cloud(p * 7.0)) * (0.94 + 0.12 * weave * smoothstep(0.004, 0.0005, length(abs(next.px) + abs(next.py))));
        col = mix(col, vec3(0.07, 0.055, 0.04), 0.45 * smoothstep(0.5, 0.75, cloud(p * 4.0 + 7.0)));
    } else if i.mat == 13u { // skin
        col *= 0.8 + 0.35 * cloud(p * 26.0) - 0.12 * cloud(p * 110.0);
        rough = 0.6;
    } else if i.mat == 14u { // plastic
        col = mix(col, vec3(0.09, 0.075, 0.055), 0.55 * smoothstep(0.42, 0.8, cloud(p * 8.0) * 0.7 + cloud(p * 40.0) * 0.3));
        rough = 0.45;
    } else if i.mat == 15u { // gloss
        rough = 0.12;
    } else if i.mat == 16u { // steel
        let c = cloud(p * 14.0) * 0.6 + cloud(p * 70.0) * 0.4;
        col = mix(col, vec3(0.12, 0.07, 0.04), smoothstep(0.55, 0.75, c) * 0.7);
        rough = 0.35 + 0.35 * c;
        metal = 0.75;
    } else if i.mat == 17u { // leather
        col *= 0.65 + 0.6 * cloud(p * 18.0);
        rough = 0.65;
        n = dent(n, p, next);
    }
    return finish(light(i.world, flat_n, n, col, rough, metal), i.world);
}

/// Steps to the next pixel, in the world and on the model.
struct Next { wx: vec3<f32>, wy: vec3<f32>, px: vec3<f32>, py: vec3<f32> }
/// Tilt a normal by the slope of the creases.
fn dent(n: vec3<f32>, p: vec3<f32>, d: Next) -> vec3<f32> {
    let a = cross(d.wy, n);
    let det = dot(d.wx, a);
    let h = crease(p);
    return normalize(abs(det) * n - sign(det) * ((crease(p + d.px) - h) * a + (crease(p + d.py) - h) * cross(n, d.wx)));
}
/// Creases in worn cloth: sharp valleys, mostly running across the body.
fn crease(p: vec3<f32>) -> f32 {
    let q = p + 0.09 * vec3(cloud(p * 5.0), cloud(p * 5.0 + 9.0), cloud(p * 5.0 + 5.0));
    return 0.03 * sqrt(pow(cloud(q * vec3(6.0, 13.0, 6.0)) - 0.5, 2.0) + 0.0025) + 0.006 * abs(cloud(q * vec3(19.0, 27.0, 19.0)) - 0.5);
}
@fragment fn fs_ground(i: Out) -> @location(0) vec4<f32> {
    let p = i.world.xz;
    let grey = vec3(0.333);
    let m = textureSample(mask, smooth_s, (p + F.half.xy) / (2.0 * F.half.xy)).rgb;
    let r = textureSample(cols, tile, p / 5.0, 7).rgb;
    let cs = textureSample(cols, tile, p / 4.0, 8).rgb;
    let c = mix(cs, vec3(dot(cs, grey)), 0.6);
    // Volcanic soil: greyer and darker than the source photo.
    let gs = textureSample(cols, tile, p / 4.0, 9).rgb;
    let g = mix(gs, vec3(dot(gs, grey)), 0.55) * 0.8;
    let g2 = textureSample(cols, tile, p / 23.0, 9).rgb;
    let b = textureSample(cols, tile, p / 3.5, 6).rgb;
    let large = dot(g2, grey);           // breaks up tiling
    let fine = dot(g, grey);
    // Dead yellow grass in what used to be parks, bare soil elsewhere.
    var col = mix(g * 0.85, g * vec3(0.92, 0.88, 0.62) + vec3(0.015, 0.013, 0.0), m.b * 0.8);
    // Pavement and asphalt, with soil creeping over the edges and through the cracks.
    let creep = smoothstep(0.25, 0.75, m.g + (fine - 0.35) * 0.9 + (large - 0.35) * 0.8);
    col = mix(col, c * 0.62, creep * step(0.05, m.g));
    let tar = smoothstep(0.35, 0.65, m.r + (large - 0.35) * 0.5);
    col = mix(col, r * 0.55, tar);
    let scorch = i.col.r;
    let debris = smoothstep(0.35, 0.6, i.col.g * (0.45 + 1.4 * large));
    col = mix(col, b * 0.55, debris * (1.0 - 0.5 * tar));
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
    let N = normalize(i.nor);
    // Standing water in the hollows.
    let wet = smoothstep(0.69, 0.73, blobs(p / 6.5) * 0.72 + blobs(p / 1.9) * 0.28 + (fine - 0.35) * 0.1) * (1.0 - scorch) * (0.35 + 0.65 * hard) * smoothstep(0.985, 0.998, N.y);
    col *= 1.0 - 0.55 * wet;
    // Relief from the textures themselves, so light catches every stone.
    let dpx = dpdx(i.world);
    let dpy = dpdy(i.world);
    let r1 = cross(dpy, N);
    let r2 = cross(N, dpx);
    let det = dot(dpx, r1);
    let slope = sign(det) * (dpdx(lift) * r1 + dpdy(lift) * r2) * (1.0 - wet) * (1.0 - smoothstep(30.0, 80.0, away));
    let n = normalize(abs(det) * N - slope);
    var o = light(i.world, N, n, col * 1.15, mix(0.95, 0.15, wet), 0.0);
    let glance = pow(1.0 - clamp(dot(N, normalize(F.eye.xyz - i.world)), 0.0, 1.0), 3.0);
    o = mix(o, vec3(0.23, 0.23, 0.19), wet * (0.1 + 0.75 * glance));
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
@fragment fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
    let d = normalize(i.far.xyz);
    let uv = vec2(atan2(d.z, d.x) / 6.28319 + 0.5, 0.5 - asin(clamp(d.y, -1.0, 1.0)) / 3.14159);
    return grade(textureSampleLevel(sky, smooth_s, uv, 0.0).rgb);
}
