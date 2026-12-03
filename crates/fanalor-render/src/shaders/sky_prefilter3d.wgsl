// The specular cube's prefilter: one face of one mip a pass, each texel
// the panorama convolved with GGX about its direction (n = v = r, Karis's
// split sum), by samples the CPU drew and the level each reads
// (`sky_light::prefilter`). A mirror mip reads the panorama once. Follows
// equirect3d.wgsl.

const PI: f32 = 3.14159265358979;
const SAMPLES: u32 = 128u;

struct Prefilter {
    // x: the face, 0–5 (+X, −X, +Y, −Y, +Z, −Z); y: the samples used, 0
    // for a mirror's single read; z: the mirror's panorama level.
    params: vec4<f32>,
    // xyz: a half vector about +Z; w: the panorama level it reads.
    samples: array<vec4<f32>, 128>,
};

@group(0) @binding(0) var<uniform> prefilter: Prefilter;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var source_sampler: sampler;

struct PrefilterOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_prefilter(@builtin(vertex_index) index: u32) -> PrefilterOut {
    let xy = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    var out: PrefilterOut;
    out.clip = vec4<f32>(xy, 0.0, 1.0);
    out.ndc = xy;
    return out;
}

// The direction texel (s, t) of `face` looks along — s right, t down,
// each −1..1: the cube lookup's own table (`prefilter::face_direction`).
fn face_direction(face: u32, s: f32, t: f32) -> vec3<f32> {
    var d: vec3<f32>;
    switch face {
        case 0u: { d = vec3<f32>(1.0, -t, -s); }
        case 1u: { d = vec3<f32>(-1.0, -t, s); }
        case 2u: { d = vec3<f32>(s, 1.0, t); }
        case 3u: { d = vec3<f32>(s, -1.0, -t); }
        case 4u: { d = vec3<f32>(s, -t, 1.0); }
        default: { d = vec3<f32>(-s, -t, -1.0); }
    }
    return normalize(d);
}

fn read(direction: vec3<f32>, level: f32) -> vec3<f32> {
    return textureSampleLevel(source, source_sampler, equirect_uv(direction), level).rgb;
}

@fragment
fn fs_prefilter(in: PrefilterOut) -> @location(0) vec4<f32> {
    // Row 0 of a target is NDC y +1 on every backend, and t −1.
    let n = face_direction(u32(prefilter.params.x), in.ndc.x, -in.ndc.y);
    let count = u32(prefilter.params.y);
    if count == 0u {
        return vec4<f32>(read(n, prefilter.params.z), 1.0);
    }
    // A frame about n for the half vectors drawn about +Z.
    let up = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(n.z) < 0.999);
    let tangent = normalize(cross(up, n));
    let bitangent = cross(n, tangent);
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var i = 0u; i < SAMPLES; i = i + 1u) {
        let sample = prefilter.samples[i];
        let h = tangent * sample.x + bitangent * sample.y + n * sample.z;
        let l = 2.0 * dot(n, h) * h - n;
        let n_dot_l = dot(n, l);
        let light = read(l, sample.w);
        // Karis's weighting by n·l; what falls below the horizon, none.
        let w = select(0.0, n_dot_l, n_dot_l > 0.0 && i < count);
        sum = sum + light * w;
        weight = weight + w;
    }
    return vec4<f32>(sum / max(weight, 1.0e-6), 1.0);
}
