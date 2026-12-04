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
    // xy: the square's centre on the ground, (x, z) metres; zw: the
    // grid's origin, a major line's crossing near the centre, which the
    // lines are found from — far from the world's origin a fragment's
    // place relative to it keeps the precision its absolute place lost.
    center: vec4<f32>,
    // The lines' colour, linear, straight alpha.
    color: vec4<f32>,
};

@group(1) @binding(0) var<uniform> grid: Grid3D;

struct GridOut {
    @builtin(position) clip: vec4<f32>,
    // Where the fragment is on the ground, metres from the grid's origin.
    @location(0) local: vec2<f32>,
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
    let corner = corners[index] * grid.params.w;
    let ground = grid.center.xy + corner;
    var out: GridOut;
    out.clip = frame.view_proj * vec4<f32>(ground.x, 0.0, ground.y, 1.0);
    // Both near each other, so the difference is exact.
    out.local = (grid.center.xy - grid.center.zw) + corner;
    return out;
}

// How much of a line of the grid every `spacing` metres covers the
// fragment at `ground`: 1 on a line, 0 a pixel away.
fn lines(local: vec2<f32>, spacing: f32) -> f32 {
    let coord = local / spacing;
    let width = max(fwidth(coord), vec2<f32>(1.0e-6));
    let distance = abs(fract(coord - 0.5) - 0.5) / width;
    return 1.0 - min(min(distance.x, distance.y), 1.0);
}

@fragment
fn fs_grid(in: GridOut) -> @location(0) vec4<f32> {
    let spacing = max(grid.params.x, 1.0e-6);
    let major_spacing = spacing * max(grid.params.y, 1.0);
    // Derivatives first, in uniform control flow.
    let minor = lines(in.local, spacing);
    let major = lines(in.local, major_spacing);
    let cell = fwidth(in.local / spacing);
    let major_cell = fwidth(in.local / major_spacing);
    let axis_width = max(fwidth(in.local), vec2<f32>(1.0e-6));
    // Lines closer than some three pixels apart fade out — the minor ones
    // first, the major ones too at a grazing angle near the horizon.
    let crowd = 1.0 - smoothstep(0.15, 0.35, max(cell.x, cell.y));
    let major_crowd = 1.0 - smoothstep(0.15, 0.35, max(major_cell.x, major_cell.y));
    // The axes, where the world's x or z is 0.
    let world = in.local + grid.center.zw;
    let along_x = 1.0 - min(abs(world.y) / axis_width.y, 1.0);
    let along_z = 1.0 - min(abs(world.x) / axis_width.x, 1.0);
    let distance = length(in.local - (grid.center.xy - grid.center.zw));
    let fade = 1.0 - smoothstep(grid.params.z, grid.params.w, distance);
    var color = grid.color.rgb;
    var coverage = max(minor * 0.5 * crowd, major * major_crowd);
    color = mix(color, vec3<f32>(0.9, 0.15, 0.15), along_x);
    color = mix(color, vec3<f32>(0.15, 0.3, 0.95), along_z);
    coverage = max(coverage, max(along_x, along_z));
    let alpha = clamp(coverage * grid.color.a * fade, 0.0, 1.0);
    return vec4<f32>(color, alpha);
}
