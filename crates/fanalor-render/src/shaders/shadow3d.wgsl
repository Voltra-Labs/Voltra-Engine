// The shadowed directional light's cascades, read by the lit surface:
// which cascade a point falls in, where in its layer, and how much of the
// light reaches it through a 3 × 3 PCF of bilinear comparisons. Follows
// surface3d_light.wgsl (`shader::SURFACE_3D`); `render3d::shadow` is the
// CPU side.

// `lighting::LightsUniform3D`'s shadow block (`shadow::ShadowGpu`).
struct ShadowGpu {
    // Each cascade's world-to-clip matrix: standard depth, 0 toward the
    // light.
    cascades: array<mat4x4<f32>, 4>,
    // Each cascade's end, in view depth.
    splits: vec4<f32>,
    // Each cascade's bias toward the light, and along the normal before the
    // slope, in metres.
    depth_bias: vec4<f32>,
    normal_bias: vec4<f32>,
    // x: the shadowed light's index (past every light: none); y: how many
    // cascades.
    params: vec4<u32>,
    // x: where the fade starts, y: where shadows end, in view depth; z: one
    // texel in texture coordinates.
    range: vec4<f32>,
};

// The light attribute's bit saying shadows fall on the instance
// (`Instance3D::RECEIVES_SHADOWS`).
const RECEIVES_SHADOWS: u32 = 256u;

@group(0) @binding(2) var shadow_map: texture_depth_2d_array;
@group(0) @binding(3) var shadow_sampler: sampler_comparison;

// How much of the shadowed light reaches `world` on a surface whose
// geometric normal is `normal`: 1 all of it, 0 none. 1 where nothing is
// shadowed — no shadowed light, a surface that does not receive, past the
// last cascade. The point is moved toward the light by the depth bias and
// along the normal by the normal bias times the sine of its angle to the
// light (the slope: nothing facing the light, the whole bias edge-on),
// then compared at nine taps a texel apart, each a bilinear blend of four
// comparisons — a 4 × 4-texel tent. Every tap is read whatever the
// answer, at level 0: no derivative, no choice before it.
fn sun_shadow(world: vec3<f32>, normal: vec3<f32>, receives: bool) -> f32 {
    let s = lights.shadow;
    let count = min(s.params.y, 4u);
    let toward = lights.directional[min(s.params.x, 3u)].toward.xyz;
    let depth = dot(world - frame.eye.xyz, frame.forward.xyz);
    var cascade = count;
    for (var i = 0u; i < 4u; i = i + 1u) {
        if cascade == count && i < count && depth < s.splits[i] {
            cascade = i;
        }
    }
    let c = min(cascade, 3u);
    let n_dot_l = clamp(dot(normal, toward), -1.0, 1.0);
    let sine = sqrt(max(1.0 - n_dot_l * n_dot_l, 0.0));
    let moved = world + normal * (s.normal_bias[c] * sine) + toward * s.depth_bias[c];
    let clip = s.cascades[c] * vec4<f32>(moved, 1.0);
    let uv = clip.xy * vec2<f32>(0.5, -0.5) + 0.5;
    let reference = clip.z;
    let texel = s.range.z;
    var lit = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let at = uv + vec2<f32>(f32(x), f32(y)) * texel;
            lit = lit + textureSampleCompareLevel(shadow_map, shadow_sampler, at, c, reference);
        }
    }
    lit = lit / 9.0;
    let fade = clamp((depth - s.range.x) / max(s.range.y - s.range.x, 1.0e-4), 0.0, 1.0);
    let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) && reference <= 1.0;
    let shadowed = receives && s.params.x < lights.counts.x && cascade < count && inside;
    return select(1.0, mix(lit, 1.0, fade), shadowed);
}

// The editor's cascade debug view: what a lit surface at `world` is
// multiplied by — red, green, blue, yellow for the first to the fourth
// cascade — or white with the view off, no shadowed light, or past the
// last cascade. `params.z` turns it on (`ShadowGpu::tinted`).
fn cascade_tint(world: vec3<f32>) -> vec3<f32> {
    let s = lights.shadow;
    let count = min(s.params.y, 4u);
    let depth = dot(world - frame.eye.xyz, frame.forward.xyz);
    var cascade = count;
    for (var i = 0u; i < 4u; i = i + 1u) {
        if cascade == count && i < count && depth < s.splits[i] {
            cascade = i;
        }
    }
    var tints = array<vec3<f32>, 4>(
        vec3<f32>(1.0, 0.25, 0.25),
        vec3<f32>(0.25, 1.0, 0.25),
        vec3<f32>(0.3, 0.45, 1.0),
        vec3<f32>(1.0, 1.0, 0.25),
    );
    let on = s.params.z != 0u && s.params.x < lights.counts.x && cascade < count;
    return select(vec3<f32>(1.0), tints[min(cascade, 3u)], on);
}
