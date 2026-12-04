// Automatic exposure in the browser: `cargo xtask dist --web` of
// fixtures/exposure.build.ron, opened on WebGPU and on WebGL2 — a camera
// looking down at an unlit floor of linear 0.25, in a project of physical
// light units, exposed automatically. The meter (a 256² Rgba16Float
// target reduced by fours), the adaptation's two 1 × 1 targets and the
// tone curve's `textureLoad` of the latest must all run in GLSL ES 300 as
// in WGSL: a uniform picture meters to EV100 log2(0.25·K·100/12.5) =
// 16.263, which shows the floor at 0.104 linear — where EV100 15, what a
// broken meter falls back to, would show 0.25. Where the device cannot
// draw a float target (WebGL2 without EXT_color_buffer_float) the engine
// says so and exposes at 15; the check accepts that only with the warning.
//
//   node crates/fanalor-player/web/test/exposure3d.mjs [--skip-build] [--out DIR]
//
// Builds into DIR (default: target/web-exposure3d). See harness.mjs for
// what it needs installed.

import { build, encode, onEveryBackend, options, serve, waitFor } from "./harness.mjs";

const { skipBuild, out } = options("web-exposure3d");
const site = build({
  out,
  manifest: "crates/fanalor-player/web/test/fixtures/exposure.build.ron",
  skipBuild,
});

// log2(K·100/12.5), K = 1.2·2^15: the EV100 a uniform luminance of one
// energy unit meters to.
const EV100_OF_LOG_ENERGY = Math.log2(1.2 * 2 ** 15 * 100 / 12.5);
const floor = 0.25;
const metered = EV100_OF_LOG_ENERGY + Math.log2(floor);
const colours = {
  adapted: encode([1, 1, 1].map(() => floor * 2 ** (15 - metered))),
  fixed: encode([floor, floor, floor]),
};
const fallback = "automatic exposure needs a float target";

const server = await serve(site);
try {
  await onEveryBackend({
    site,
    url: server.url,
    name: "exposure3d",
    initScript: () => {
      window.__lines = [];
      const warn = console.warn.bind(console);
      console.warn = (...args) => { window.__lines.push(args.join(" ")); warn(...args); };
    },
    check: async (page) => {
      const full = 960 * 540 * 0.9;
      const { ok, found } = await waitFor(
        page,
        colours,
        (f) => f.adapted.count > full || f.fixed.count > full,
      );
      console.log(`expected ${JSON.stringify(colours)}; on screen: ${JSON.stringify(found)}`);
      if (!ok) return "the floor is neither the adapted nor the fixed grey";
      if (found.adapted.count > full) return null;
      const warned = await page.evaluate((text) => window.__lines.some((l) => l.includes(text)), fallback);
      return warned ? null : "exposed at EV100 15 without saying the target is not float";
    },
  });
} finally {
  server.close();
}
