// Soft dark where things meet: how much of the space around each point is taken up by what lies near it.
// Worked out at half size from depth alone, then smoothed and multiplied onto the picture.
struct View { tan: vec2<f32>, size: vec2<f32> } // half the view at 1 m, and pixels
@group(0) @binding(0) var<uniform> U: View;
@group(0) @binding(1) var depth: texture_depth_multisampled_2d;
@group(0) @binding(2) var half_ao: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
const NEAR = 0.05;
const REACH = 0.7; // metres
const FAR = 60.0;
fn away(p: vec2<i32>) -> f32 {
    return NEAR / max(textureLoad(depth, clamp(p, vec2(0), vec2<i32>(U.size) - 1), 0), 1e-6);
}
fn place(p: vec2<i32>) -> vec3<f32> {
    let z = away(p);
    let q = ((vec2<f32>(p) + 0.5) / U.size * 2.0 - 1.0) * vec2(1.0, -1.0);
    return vec3(q * U.tan * z, -z);
}
fn shorter(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    return select(b, a, abs(a.z) < abs(b.z));
}
@fragment fn gather(@builtin(position) at: vec4<f32>) -> @location(0) vec2<f32> {
    let px = vec2<i32>(at.xy) * 2;
    let p = place(px);
    if -p.z > FAR { return vec2(1.0, FAR); }
    // The way the surface faces, from whichever neighbours lie on it.
    let dx = shorter(place(px + vec2(1, 0)) - p, p - place(px - vec2(1, 0)));
    let dy = shorter(place(px - vec2(0, 1)) - p, p - place(px + vec2(0, 1)));
    let n = normalize(cross(dx, dy));
    let r = min(REACH / (-p.z * U.tan.y) * U.size.y * 0.5, U.size.y * 0.2);
    if r < 2.0 { return vec2(1.0, -p.z); }
    // Turned differently at each of four by four points; the smoothing takes them together.
    let c = vec2<u32>(at.xy) % 4u;
    let turn = f32((c.x * 5u + c.y * 7u + (c.x ^ c.y) * 3u) % 16u) / 16.0;
    var s = 0.0;
    for (var i = 0; i < 10; i++) {
        let t = (f32(i) + turn) / 10.0;
        let a = f32(i) * 2.4 + turn * 6.2832;
        let v = place(px + vec2<i32>(vec2(cos(a), sin(a)) * (1.5 + r * t * sqrt(t)))) - p;
        let d2 = dot(v, v);
        s += max(dot(v, n) - 0.012 + 0.004 * p.z, 0.0) / (d2 + 0.0008) * sqrt(d2) * max(1.0 - d2 / (REACH * REACH), 0.0);
    }
    return vec2(clamp(1.0 - s / 10.0 * 2.0, 0.0, 1.0), -p.z);
}
@fragment fn lay(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let z = away(vec2<i32>(at.xy));
    if z > FAR { return vec4(1.0); }
    let top = vec2<i32>(textureDimensions(half_ao)) - 1;
    let o = vec2<i32>(floor(at.xy * 0.5 - 0.5)) - 1;
    var s = vec2(0.0001, 0.0001);
    for (var i = 0; i < 16; i++) {
        let q = textureLoad(half_ao, clamp(o + vec2(i & 3, i >> 2u), vec2(0), top), 0).rg;
        s += vec2(q.r, 1.0) * max(1.0 - abs(q.g - z) / (0.04 * z + 0.02), 0.0);
    }
    let ao = mix(s.x / s.y, 1.0, smoothstep(FAR * 0.4, FAR, z));
    return vec4(vec3(ao), 1.0);
}
/// The whole picture out of focus, while you wait. Here the third binding is the picture itself.
@fragment fn blur(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let top = vec2<i32>(textureDimensions(half_ao)) - 1;
    let r = f32(top.y) * 0.012;
    var s = vec3(0.0);
    for (var i = 0; i < 48; i++) {
        let a = f32(i) * 2.39996;
        let o = vec2(cos(a), sin(a)) * r * sqrt((f32(i) + 0.5) / 48.0);
        s += textureLoad(half_ao, clamp(vec2<i32>(at.xy + o), vec2(0), top), 0).rgb;
    }
    return vec4(s / 48.0, 1.0);
}
