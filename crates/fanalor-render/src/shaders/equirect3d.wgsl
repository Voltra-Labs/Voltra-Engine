// Where a direction lands on an equirectangular panorama: `u` round the
// horizon, its centre down −Z and 0.75 toward +X; `v` 0 straight up —
// `Panorama::uv` on the CPU. Needs PI.

fn equirect_uv(direction: vec3<f32>) -> vec2<f32> {
    let u = 0.5 + atan2(direction.x, -direction.z) * (0.5 / PI);
    let v = acos(clamp(direction.y, -1.0, 1.0)) * (1.0 / PI);
    return vec2<f32>(u, v);
}
