# GPU particles: the CPU counts births, the GPU does the particles

Stage 45. `ParticleEmitter::simulation` is `Cpu` (default, the reference)
or `Gpu` — Godot's `CPUParticles2D` / `GPUParticles2D` pair as one switch on
one component, with the same parameters and look.

- **Split**: the CPU keeps rate, bursts and "births wait for room" — one
  piece of code for both — and a `GpuPlan` per emitter: a ring cursor and a
  ledger of births not yet known dead (by the *longest* lifetime plus a
  0.1 s margin, since the GPU ages newborns a frame late), so a live
  particle's slot is never handed out again. The GPU (`particles_sim.wgsl`,
  one invocation per slot) picks each newborn's angle, speed and lifetime
  from a PCG hash of slot and step, and integrates the rest — velocity then
  position, the CPU's order. Steps between two drawn frames merge into one
  dispatch, because a uniform written through the queue lands once per
  submission.
- **Drawing**: instanced, six vertices per slot, no vertex buffer — the
  vertex shader reads the ring as a read-only storage buffer; a dead slot
  collapses to a point. The batch records a `GpuEmitterDraw` where the
  emitter's sort key falls and **seals** the range before it, so
  `SceneDraw` (`Mesh` ranges and `Particles`) keeps painter's order across
  two pipelines. The HUD path is untouched (`MeshDraw`).
- **Capacity** is `max_particles`, up to `MAX_GPU_PARTICLES` (2²⁰) against
  the CPU's 10 000. `alive()` is an upper bound on the GPU.
- **Fallback**: `ParticlePipelines::supported` needs `COMPUTE_SHADERS` and
  `VERTEX_STORAGE`; without them (WebGL2, some GL) the renderer has no
  particle pipelines and `advance(.., gpu: false)` runs GPU emitters on the
  CPU. A switch either way lets the other side's particles die out.
- **Culled** (stage 50): each ledger entry also keeps where its births
  were and their *reach* — fastest speed × longest life + ½|a|·life² + half
  the widest size, scaled by the emitter for world space. The union of
  those boxes (carried by today's matrix for local space) is
  `gpu_bounds`; an emitter whose box misses the view, or whose ledger is
  empty — nothing alive — gets no draw. World-space sparks left behind a
  moving emitter keep it drawn while they could be on screen.
- **Not done**: sorting by age, collisions, sub-emitters, and repeating
  parallax copies of a GPU emitter (drawn once).
- **Verified** in `headless_particles.rs` on hardware: births and wrap,
  integration, the dead staying dead, and a particle drawn between two
  sprites in painter's order.
