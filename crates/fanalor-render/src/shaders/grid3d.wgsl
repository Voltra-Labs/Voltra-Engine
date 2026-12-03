// The editor's ground grid: a square on the plane y = 0 round a centre,
// drawn after the opaque and the sky and before the blended, depth-tested
// without writing, blended over what is there. Minor lines every
// `spacing`, major ones every `major` of them, the X axis red and the Z
// axis blue; each line a pixel wide whatever the distance (screen-space
// derivatives), the minor lines thinning out where they would crowd under
// a pixel, everything fading to nothing at `extent` from its centre. Follows
// frame3d.wgsl; `render3d::grid` is the CPU side.

struct Grid3D {
    // x: between two minor lines, metres; y: minor lines a major one
    // spans; z: where the fade starts and w: where it ends, metres from
    // the centre — w is also the square's half size.
    params: vec4<f32>,
    // xy: the square's centre on the ground, (x, z) metres.
    center: vec4<f32>,
    // The lines' colour, linear, straight alpha.
    color: vec4<f32>,
};

@group(1) @binding(0) var<uniform> grid: Grid3D;

struct GridOut {
    @builtin(position) clip: vec4<f32>,
    // Where the fragment is on the ground, in metres.
    @location(0) ground: vec2<f32>,
};

@vertex
fn vs_grid(@builtin(vertex_index) index: u32) -> GridOut {
    // Two triangles: (0, 1, 2) and (2, 1, 3) of the corners (−1, −1),
    // (1, −1), (−1, 1), (1, 1).
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
    );
    let ground = grid.center.xy + corners[index] * grid.params.w;
    var out: GridOut;
    out.clip = frame.view_proj * vec4<f32>(ground.x, 0.0, ground.y, 1.0);
    out.ground = ground;
    return out;
}

// How much of a line of the grid every `spacing` metres covers the
// fragment at `ground`: 1 on a line, 0 a pixel away.
fn lines(ground: vec2<f32>, spacing: f32) -> f32 {
    let coord = ground / spacing;
    let width = max(fwidth(coord), vec2<f32>(1.0e-6));
    let distance = abs(fract(coord - 0.5) - 0.5) / width;
    return 1.0 - min(min(distance.x, distance.y), 1.0);
}

@fragment
fn fs_grid(in: GridOut) -> @location(0) vec4<f32> {
    let spacing = max(grid.params.x, 1.0e-6);
    // Derivatives first, in uniform control flow.
    let minor = lines(in.ground, spacing);
    let major = lines(in.ground, spacing * max(grid.params.y, 1.0));
    let cell = fwidth(in.ground / spacing);
    let axis_width = max(fwidth(in.ground), vec2<f32>(1.0e-6));
    // Minor lines closer than some three pixels apart fade out.
    let crowd = 1.0 - smoothstep(0.15, 0.35, max(cell.x, cell.y));
    let along_x = 1.0 - min(abs(in.ground.y) / axis_width.y, 1.0);
    let along_z = 1.0 - min(abs(in.ground.x) / axis_width.x, 1.0);
    let distance = length(in.ground - grid.center.xy);
    let fade = 1.0 - smoothstep(grid.params.z, grid.params.w, distance);
    var color = grid.color.rgb;
    var coverage = max(minor * 0.5 * crowd, major);
    color = mix(color, vec3<f32>(0.9, 0.15, 0.15), along_x);
    color = mix(color, vec3<f32>(0.15, 0.3, 0.95), along_z);
    coverage = max(coverage, max(along_x, along_z));
    let alpha = clamp(coverage * grid.color.a * fade, 0.0, 1.0);
    return vec4<f32>(color, alpha);
}
