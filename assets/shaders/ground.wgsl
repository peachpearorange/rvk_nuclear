// Terrain: blends four tiling textures using the baked ground-cover mask.
// Vertex colour carries the blast: r = scorching, g = rubble strewn around ruins.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var mask: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var mask_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var road: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var tile_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var paved: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var soil: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var rubble: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var<uniform> half_size: vec4<f32>;

fn hash2(p: vec2<f32>) -> vec2<f32> {
    let q = vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}
fn blobs(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash2(i).x, hash2(i + vec2(1.0, 0.0)).x, u.x);
    let b = mix(hash2(i + vec2(0.0, 1.0)).x, hash2(i + vec2(1.0, 1.0)).x, u.x);
    return mix(a, b, u.y);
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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    let p = in.world_position.xz;
    let m = textureSample(mask, mask_s, (p + half_size.xy) / (2.0 * half_size.xy)).rgb;
    let r = textureSample(road, tile_s, p / 5.0).rgb;
    let cs = textureSample(paved, tile_s, p / 4.0).rgb;
    let c = mix(cs, vec3(dot(cs, vec3(0.333))), 0.6);
    // Volcanic soil: greyer and darker than the source photo.
    let gs = textureSample(soil, tile_s, p / 4.0).rgb;
    let g = mix(gs, vec3(dot(gs, vec3(0.333))), 0.55) * 0.8;
    let g2 = textureSample(soil, tile_s, p / 23.0).rgb;
    let b = textureSample(rubble, tile_s, p / 3.5).rgb;
    let large = dot(g2, vec3(0.333));           // breaks up tiling
    let fine = dot(g, vec3(0.333));
    // Dead yellow grass in what used to be parks, bare soil elsewhere.
    var col = mix(g * 0.85, g * vec3(0.92, 0.88, 0.62) + vec3(0.015, 0.013, 0.0), m.b * 0.8);
    // Pavement and asphalt, with soil creeping over the edges and through the cracks.
    let creep = smoothstep(0.25, 0.75, m.g + (fine - 0.35) * 0.9 + (large - 0.35) * 0.8);
    col = mix(col, c * 0.62, creep * step(0.05, m.g));
    let tar = smoothstep(0.35, 0.65, m.r + (large - 0.35) * 0.5);
    col = mix(col, r * 0.55, tar);
    let scorch = in.color.r;
    let debris = smoothstep(0.35, 0.6, in.color.g * (0.45 + 1.4 * large));
    col = mix(col, b * 0.55, debris * (1.0 - 0.5 * tar));
    col = mix(col, vec3(dot(col, vec3(0.333))) * vec3(0.3, 0.27, 0.24), scorch);
    let hard = clamp(max(tar, creep * step(0.05, m.g)), 0.0, 1.0) * (1.0 - debris);
    let away = distance(in.world_position.xyz, view.world_position.xyz);
    // Broken asphalt: a net of cracks, wider where frost got in.
    var lift = dot(col, vec3(0.333)) * mix(0.22, 0.1, hard);
    if hard > 0.05 && away < 90.0 {
        let warp = (vec2(large, fine) - 0.35) * 1.3;
        let gap = cracks(p / 2.7 + warp);
        let w = 0.012 + 0.07 * smoothstep(0.3, 0.5, textureSampleLevel(soil, tile_s, p / 41.0, 3.0).g);
        let c1 = (1.0 - smoothstep(w * 0.4, w, gap)) * hard * (1.0 - smoothstep(50.0, 90.0, away));
        col = mix(col, vec3(0.035, 0.032, 0.026), c1 * 0.85);
        lift -= c1 * 0.035;
    }
    // Standing water in the hollows.
    let wet = smoothstep(0.69, 0.73, blobs(p / 6.5) * 0.72 + blobs(p / 1.9) * 0.28 + (fine - 0.35) * 0.1) * (1.0 - scorch) * (0.35 + 0.65 * hard) * smoothstep(0.985, 0.998, in.world_normal.y);
    col *= 1.0 - 0.55 * wet;
    // Relief from the textures themselves, so light catches every stone.
    let N = normalize(in.world_normal);
    let dpx = dpdx(in.world_position.xyz);
    let dpy = dpdy(in.world_position.xyz);
    let r1 = cross(dpy, N);
    let r2 = cross(N, dpx);
    let det = dot(dpx, r1);
    let slope = sign(det) * (dpdx(lift) * r1 + dpdy(lift) * r2) * (1.0 - wet);
    pbr.N = normalize(abs(det) * N - slope);
    pbr.material.base_color = vec4(col * 1.15, 1.0);
    pbr.material.perceptual_roughness = mix(0.95, 0.15, wet);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    let glance = pow(1.0 - clamp(dot(N, pbr.V), 0.0, 1.0), 3.0);
    out.color = vec4(mix(out.color.rgb, vec3(0.23, 0.23, 0.19), wet * (0.1 + 0.75 * glance)), 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
