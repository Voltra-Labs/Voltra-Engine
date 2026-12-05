# A spot light is a point light with a cone, aimed by its entity

Stage 56. `PointLight2D::cone: Option<LightCone>` (whole angle, edge
softness), Unity URP's spot `Light2D` — a point light with inner and outer
angles — rather than a second component: everything else (radius, falloff,
shadows, culling) is the point light's, and a cone of a full turn is a point
light. `None` is the default and not written.

- **Aimed by the entity**: the cone points along the entity's +x as its
  composed matrix carries it (`PointLight2D::placed`, shared by the gather
  and the editor overlay), so the rotate gizmo aims it, a parent carries
  it, and a mirroring scale flips it. No direction field to keep in step
  with the transform.
- **In the accumulate shader**: `within_cone` multiplies the point light's
  strength by `smoothstep(cos outer, cos inner, along)`; the inner
  half-angle is the outer × (1 − softness), kept strictly inside so the
  edges never meet. A point light is sent edges below any cosine, so one
  shader path serves both. Shadows need nothing: the shadow map is per
  direction already.
- A cone with no angle or no direction gives no light at all, as a light
  with no radius does; the editor outline uses the same
  `PointLight::gives_light`, so it never outlines a light that is not
  drawn.
- The editor draws the selected light's reach: a circle, or a spot light's
  arc and edges (`view::light`). The inspector's spot toggle keeps the
  tuned cone while off, as the shadows toggle does.
- A cone of a full turn or more is sent as a point light's edges; a narrow
  one keeps its inner edge at most 1, so its middle is fully lit.
- Culled by its cone since stage 60a, and given a cookie in 62, below.

Pinned by `headless_lights.rs` (lit ahead and inside the edge, ambient
behind and beside; a soft edge fading where a hard one does not), the
instance and cone unit tests, and the gather test (a quarter turn aims it
up). The sample scene's cool lamp is a spot light.
