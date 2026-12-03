// Directional shadows in the browser: `cargo xtask dist --web` of
// shadows3d.build.ron, opened on WebGPU and on WebGL2 — one sun casting
// three cascades into a Depth32Float array, a floating box's shadow and a
// grate's cut-out on the ground, a box that does not cast, a glass box and
// a tile that does not receive. The map must be made an array on GL (two
// layers at least: a one-layer texture is a plain 2D one there), each
// layer drawn as a depth attachment with casters flattened in the vertex
// stage (no unclipped depth on WebGL2), and read through a comparison
// sampler at level 0 — `textureGrad` in GLSL ES 300, which has no
// `textureLod` for a shadow array. The colours below are what the native
// headless frame draws (crates/fanalor-core/tests/shadows3d.rs's scene at
// this size).
//
//   node crates/fanalor-player/web/test/shadows3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-shadows3d). See harness.mjs for what
// it needs installed.

import { build, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-shadows3d");
const site = build({ out, manifest: "shadows3d.build.ron", skipBuild });

const server = await serve(site);
const colours = {
  // The ground in the sun's shadow: the floating box's and the grate's
  // bars (natively 1 348 pixels, centred at x 443).
  shadow: [50, 56, 64],
  // The ground in the sun (natively 311 877).
  ground: [163, 162, 155],
  // The tile that does not receive, whole under a box's shadow (natively
  // 6 121; a quarter less if the shadow fell on it).
  tile: [187, 183, 175],
  // The gradient sky over the top of the picture.
  sky: [187, 190, 193],
  // A texture that would not load.
  magenta: [255, 0, 255],
};
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "shadows3d",
    check: async (page) => {
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => f.shadow.count > 900 && f.shadow.x > 380 && f.shadow.x < 500
          && f.tile.count > 5500 && f.tile.x > 700
          && f.ground.count > 250_000 && f.sky.count > 140_000 && f.sky.y < 150,
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the shadows, the unshadowed tile or the sky did not draw as natively";
      if (found.magenta.count > 0) return `${found.magenta.count} pixels of a missing texture`;
      return null;
    },
  });
} finally {
  server.close();
}
