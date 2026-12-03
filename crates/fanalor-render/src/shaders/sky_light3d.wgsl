// The sky's light on a surface: its diffuse irradiance from nine
// spherical-harmonic coefficients, its specular from the prefiltered cube
// through the split sum's BRDF table (`render3d::sky_light`). Follows
// frame3d.wgsl (the bindings) and surface3d_light.wgsl (`lights`).

// The sky light in the light block (`lighting::LightsUniform3D`): nine
// coefficients (rgb), the cosine lobe and basis constants folded in and
// the energy multiplied in; x: 1 when they light the diffuse, y: the
// cube's last level, z: the energy the cube is read at, w: 1 when the
// cube lights the specular.
struct SkyLightGpu {
    sh: array<vec4<f32>, 9>,
    params: vec4<f32>,
};

// The sky's diffuse light toward `n`: irradiance over π, so a uniform sky
// of radiance L gives L. `SkyIrradiance::at` on the CPU.
fn sky_irradiance(n: vec3<f32>) -> vec3<f32> {
    let c = lights.sky.sh;
    let e = c[0].rgb
        + c[1].rgb * n.y + c[2].rgb * n.z + c[3].rgb * n.x
        + c[4].rgb * (n.x * n.y) + c[5].rgb * (n.y * n.z)
        + c[6].rgb * (3.0 * n.z * n.z - 1.0)
        + c[7].rgb * (n.x * n.z) + c[8].rgb * (n.x * n.x - n.y * n.y);
    return max(e, vec3<f32>(0.0));
}

// The prefiltered sky along `r` for perceptual `roughness`: the cube at
// level roughness × its last, times its energy.
fn sky_specular(r: vec3<f32>, roughness: f32) -> vec3<f32> {
    let level = roughness * lights.sky.params.y;
    return textureSampleLevel(sky_cube, sky_sampler, r, level).rgb * lights.sky.params.z;
}

// The split sum's (A, B) at `n_dot_v` and `roughness`, from the table.
fn sky_dfg(n_dot_v: f32, roughness: f32) -> vec2<f32> {
    return textureSampleLevel(brdf_table, sky_sampler, vec2<f32>(n_dot_v, roughness), 0.0).rg;
}
