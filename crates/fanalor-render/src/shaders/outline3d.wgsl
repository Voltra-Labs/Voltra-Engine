// The editor's selection outline (stage 146): an edge drawn round the
// selected meshes' silhouettes, from the ID pass's mask of them — 1 where
// a selected mesh covers a pixel, 2 where the primary does.

struct Outline {
    // Straight alpha: the primary's colour, the rest's.
    primary: vec4<f32>,
    other: vec4<f32>,
    // x: the edge's width in pixels, a whole number from 1.
    width: vec4<f32>,
};

@group(0) @binding(0) var mask: texture_2d<u32>;
@group(0) @binding(1) var<uniform> outline: Outline;

// One triangle over the whole target.
@vertex
fn vs_outline(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// Outside every selected silhouette and within the width of one: its
// colour, the primary's where it is the primary's edge.
@fragment
fn fs_outline(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(mask));
    let at = vec2<i32>(position.xy);
    if textureLoad(mask, at, 0).r != 0u {
        discard;
    }
    let r = i32(outline.width.x);
    var best = 0u;
    for (var dy = -r; dy <= r; dy = dy + 1) {
        for (var dx = -r; dx <= r; dx = dx + 1) {
            if dx * dx + dy * dy > r * r {
                continue;
            }
            let near = clamp(at + vec2<i32>(dx, dy), vec2<i32>(0), size - vec2<i32>(1));
            best = max(best, textureLoad(mask, near, 0).r);
        }
    }
    if best == 0u {
        discard;
    }
    return select(outline.other, outline.primary, best >= 2u);
}
