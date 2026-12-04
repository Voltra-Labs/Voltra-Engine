// A 3D camera's automatic exposure, metered and adapted on the GPU with no
// readback (`render3d::exposure`): fragment passes, as WebGL2 has no
// compute.
//
// - `fs_luminance` meters the picture into a 256² level: each texel the
//   centre-weighted average of `log2` luminance over four bilinear taps,
//   stored as (weight · log, weight, dark weight), so a later average of
//   averages is still their ratio. The picture is premultiplied: a tap's
//   luminance is unpremultiplied before its log and weighs its alpha, so
//   an overlay's soft edge meters as the light it is, not darker. A tap
//   darker than the darkest scene the camera adapts to — a black clear,
//   the night sky past a window — weighs nothing in the average (forty
//   per cent of black would otherwise aim it six EV too bright) and counts
//   in the dark weight instead: a picture with nothing else aims at the
//   darkest exposure. A tap that is not a finite number weighs nothing at
//   all: NaN cannot poison the meter.
// - `fs_reduce` takes a level to a quarter on each side: four bilinear
//   taps, each the average of a 2 × 2 block, average 4 × 4 texels — down
//   to 1 × 1.
// - `fs_adapt` walks the last exposure towards what the 1 × 1 meters, in
//   EV a second, number for number `AutoSettings::adapt`. EV100 is stored
//   split as a coarse eighth and the rest, so a half float keeps a step of
//   a thousandth of an EV (one alone keeps 1/128 at EV 15, and a slow
//   adaptation's per-frame step would round to nothing).
//
// Must match `render3d::exposure::uniform::ExposureUniform`.

struct Exposure {
    // min EV100, max EV100, compensation, speed up (EV/s)
    range: vec4<f32>,
    // speed down (EV/s), seconds this frame, 1 to start over, log2(K·100/12.5)
    step: vec4<f32>,
}

@group(0) @binding(0)
var source: texture_2d<f32>;
@group(0) @binding(1)
var source_sampler: sampler;
@group(0) @binding(2)
var<uniform> exposure: Exposure;
// The last exposure (`fs_adapt` only; the meter's own source elsewhere).
@group(0) @binding(3)
var previous: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;
    var out: VertexOutput;
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

// Whether `v` is a finite number: an all-ones exponent is infinity or NaN.
// By its bits, as a compiler may fold `v != v` away.
fn finite(v: f32) -> bool {
    return (bitcast<u32>(v) & 0x7f800000u) != 0x7f800000u;
}

// The darkest and brightest log2 stored luminance metered: 2⁻²⁰ is black,
// 2¹⁶ past anything a half float holds.
const MIN_LOG: f32 = -20.0;
const MAX_LOG: f32 = 16.0;

// The log2 stored luminance under which a tap only counts as dark: the
// one whose exposure alone would be the range's minimum (`AutoSettings::
// dark_log`).
fn dark_log() -> f32 {
    return exposure.range.x - exposure.step.w + exposure.range.z;
}

// One tap: (weight · log2 luminance, weight, dark weight). The picture is
// premultiplied: the luminance is divided by alpha before its log, and the
// tap weighs its alpha, so a transparent texel (an overlay's background)
// weighs nothing and a half-covered one meters its own light.
fn meter(uv: vec2<f32>, centre: f32) -> vec3<f32> {
    let texel = textureSample(source, source_sampler, uv);
    let alpha = clamp(texel.a, 0.0, 1.0);
    let luminance = dot(texel.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)) / max(alpha, 1e-6);
    let ok = finite(luminance) && finite(texel.a);
    let l = select(1.0, luminance, ok);
    let log_l = clamp(log2(max(l, exp2(MIN_LOG))), MIN_LOG, MAX_LOG);
    let w = select(0.0, centre * alpha, ok);
    // Black is dark whatever the range: under 2⁻²⁰ the log is clamped.
    let dark = l <= exp2(MIN_LOG) || log_l < dark_log();
    return vec3<f32>(select(w * log_l, 0.0, dark), select(w, 0.0, dark), select(0.0, w, dark));
}

// The meter's level's side: `exposure::LUMINANCE_SIZE`.
const LUMINANCE_SIZE: f32 = 256.0;

@fragment
fn fs_luminance(in: VertexOutput) -> @location(0) vec4<f32> {
    // The centre counts four times what the corners do.
    let r = length(in.uv - vec2<f32>(0.5)) * 1.41421356;
    let centre = mix(1.0, 0.25, smoothstep(0.0, 1.0, r));
    // The four quarters of this texel's share of the picture.
    let q = 0.25 / LUMINANCE_SIZE;
    let sum = meter(in.uv + vec2<f32>(-q, -q), centre)
        + meter(in.uv + vec2<f32>(q, -q), centre)
        + meter(in.uv + vec2<f32>(-q, q), centre)
        + meter(in.uv + vec2<f32>(q, q), centre);
    return vec4<f32>(sum * 0.25, 1.0);
}

@fragment
fn fs_reduce(in: VertexOutput) -> @location(0) vec4<f32> {
    // A texel here is 4 × 4 of the source; a bilinear tap on the corner
    // shared by a 2 × 2 block averages it.
    let t = 1.0 / vec2<f32>(textureDimensions(source));
    let sum = textureSample(source, source_sampler, in.uv + vec2<f32>(-t.x, -t.y)).rgb
        + textureSample(source, source_sampler, in.uv + vec2<f32>(t.x, -t.y)).rgb
        + textureSample(source, source_sampler, in.uv + vec2<f32>(-t.x, t.y)).rgb
        + textureSample(source, source_sampler, in.uv + vec2<f32>(t.x, t.y)).rgb;
    return vec4<f32>(sum * 0.25, 1.0);
}

// EV100 split into a half float's coarse eighth and the rest.
fn split_ev(ev: f32) -> vec2<f32> {
    let coarse = floor(ev * 8.0) / 8.0;
    return vec2<f32>(coarse, ev - coarse);
}

@fragment
fn fs_adapt(in: VertexOutput) -> @location(0) vec4<f32> {
    let metered = textureLoad(source, vec2<i32>(0, 0), 0).rgb;
    let last = textureLoad(previous, vec2<i32>(0, 0), 0);
    let min_ev = exposure.range.x;
    let max_ev = exposure.range.y;
    // Only dark taps aim at the darkest exposure; nothing metered at all
    // (every tap weightless) aims nowhere.
    let lit = metered.y > 1e-6;
    let has_target = lit || metered.z > 1e-6;
    let log_l = metered.x / max(metered.y, 1e-6);
    let target_ev = select(min_ev, clamp(log_l + exposure.step.w - exposure.range.z, min_ev, max_ev), lit);
    let target_ok = has_target && finite(target_ev);
    let last_ev = last.r + last.g;
    // A reset, or a texel never written (alpha 0), starts over.
    let last_ok = finite(last_ev) && last.a > 0.5 && exposure.step.z < 0.5;
    let seconds = select(0.0, max(exposure.step.y, 0.0), finite(exposure.step.y));
    let delta = target_ev - last_ev;
    let rise = min(delta, exposure.range.w * seconds);
    let fall = max(delta, -exposure.step.x * seconds);
    let walked = last_ev + select(fall, rise, delta > 0.0);
    var ev = clamp(15.0, min_ev, max_ev);
    if last_ok && target_ok {
        ev = walked;
    } else if target_ok {
        ev = target_ev;
    } else if last_ok {
        ev = last_ev;
    }
    return vec4<f32>(split_ev(ev), 0.0, 1.0);
}
