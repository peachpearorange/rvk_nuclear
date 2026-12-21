// Terrain: blends four tiling textures using the baked ground-cover mask.
// Vertex colour carries the blast: r = scorching, g = rubble strewn around ruins.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var mask: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var mask_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var road: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var tile_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var paved: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var soil: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var rubble: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var<uniform> half_size: vec4<f32>;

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
    pbr.material.base_color = vec4(col * 1.15, 1.0);
    pbr.material.perceptual_roughness = 0.95;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
