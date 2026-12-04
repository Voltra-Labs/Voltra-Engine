// Image-based light in the browser: `cargo xtask dist --web` of
// sky3d.build.ron, opened on WebGPU and on WebGL2 — no lamp, a Radiance
// panorama (skies/sky3d.hdr, a blue sky over warm ground) drawn as the sky
// and lighting a chrome, a gold and a chalk sphere. The `.hdr` is read
// from the asset pack and its nine harmonics projected on the main
// thread; its specular cube (128² on WebGL2 by default, 256² on WebGPU) is
// prefiltered by fragment passes from the panorama into a separate cube —
// there is no compute on WebGL2, and GL samples nothing it draws into.
// The colours below are what the native headless frame draws
// (crates/fanalor-core/tests/sky3d.rs's scene).
//
//   node crates/fanalor-player/web/test/sky3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-sky3d). See harness.mjs for what it
// needs installed.

import { build, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-sky3d");
const site = build({ out, manifest: "sky3d.build.ron", skipBuild });

const server = await serve(site);
const colours = {
  // The panorama's ground, one radiance below the horizon: the lower half
  // of the picture (natively 56 322 pixels of 129 600 at 480 × 270, the
  // chrome's mirror of it among them, centred at y 210).
  ground: [186, 153, 100],
  // The chrome sphere's top mirroring the blue zenith, left of centre
  // (natively 135 pixels at 480 × 270, centred at x 158).
  zenith: [137, 159, 204],
  // The chalk sphere lit by the sky's irradiance alone, toward the eye,
  // right of centre (natively 993 pixels, centred at x 321).
  chalk: [172, 165, 178],
  // A texture that would not load.
  magenta: [255, 0, 255],
};
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "sky3d",
    check: async (page) => {
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => f.ground.count > 150_000 && f.ground.y > 330
          && f.zenith.count > 150 && f.zenith.x > 250 && f.zenith.x < 380
          && f.chalk.count > 1_500 && f.chalk.x > 580 && f.chalk.x < 720,
      );
      console.log(`on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the panorama's ground, the chrome's reflection or the chalk did not draw as natively";
      if (found.magenta.count > 0) return `${found.magenta.count} pixels of a missing texture`;
      return null;
    },
  });
} finally {
  server.close();
}
