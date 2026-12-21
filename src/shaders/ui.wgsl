// Flat rectangles, letters and the map.
@group(0) @binding(0) var<uniform> size: vec4<f32>;
@group(0) @binding(1) var smooth_s: sampler;
@group(0) @binding(2) var font: texture_2d<f32>;
@group(0) @binding(3) var map: texture_2d<f32>;
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) col: vec4<f32>,
    @location(2) @interpolate(flat) kind: u32,
}
@vertex fn vs(@location(0) pos: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) col: vec4<f32>, @location(3) kind: u32) -> Out {
    return Out(vec4(pos.x / size.x * 2.0 - 1.0, 1.0 - pos.y / size.y * 2.0, 0.0, 1.0), uv, col, kind);
}
@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    let letter = textureSampleLevel(font, smooth_s, i.uv, 0.0).r;
    let pic = textureSampleLevel(map, smooth_s, i.uv, 0.0);
    if i.kind == 1u { return vec4(i.col.rgb, i.col.a * letter); }
    if i.kind == 2u { return pic; }
    return i.col;
}
