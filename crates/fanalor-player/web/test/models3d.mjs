// A glTF model in the browser: `cargo xtask dist --web` of
// models3d.build.ron, opened on WebGPU and on WebGL2 — models/pair.gltf's
// two meshes, each named by its sub-asset path, read from the asset pack
// (the model, its `data:` buffer and the PNG inside it never touch a
// disk): a panel textured with that PNG and a tile in its flat colour,
// both unlit through no tone curve. The colours are what the native
// headless frame draws (crates/fanalor-core/tests/models3d.rs): the PNG's
// own bytes, so an image sampled as linear on either backend — or a model
// that failed to load, drawn as magenta cubes — fails here.
//
//   node crates/fanalor-player/web/test/models3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-models3d). See harness.mjs for what
// it needs installed.

import { build, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-models3d");
const site = build({ out, manifest: "models3d.build.ron", skipBuild });

const server = await serve(site);
const colours = {
  // The panel: the PNG inside the model, (200, 100, 50) in sRGB.
  panel: [200, 100, 50],
  // The tile: its material's linear (0.05, 0.4, 0.3), encoded.
  tile: [63, 170, 149],
  // A mesh no loaded model provides.
  magenta: [255, 0, 255],
};
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "models3d",
    check: async (page) => {
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => f.panel.count > 20_000 && f.tile.count > 20_000
          // Where the scene puts them: the panel left of the middle, the
          // tile right.
          && f.panel.x < 480 && f.tile.x > 480,
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the model's panel or tile did not draw as natively";
      if (found.magenta.count > 0) return `${found.magenta.count} pixels of a missing mesh`;
      return null;
    },
  });
} finally {
  server.close();
}
