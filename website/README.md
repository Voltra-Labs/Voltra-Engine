# Fanalor project site

The project was formerly called Voltra. The public site for the engine: a landing page, the guide, the changelog, the roadmap, how to contribute, and the three single-player samples in the browser. It is static HTML, CSS, and a few lines of JavaScript. Nothing here is a Cargo crate.

The pages live in this folder. GitHub Actions (`.github/workflows/pages.yml`) builds the web demos and publishes the result to GitHub Pages on every push to `main`.

Public URL, once Pages is enabled:

**https://fanalor-labs.github.io/Fanalor-Engine/**

## Preview locally

From the repository root, the pages only:

```sh
python3 -m http.server -d website 8080
```

Open http://127.0.0.1:8080 . The sample games are not in git. Each play page says so, and explains the build, until you assemble them.

The three demos are the same web export as `docs/WEB.md`. Once per machine:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.126 --locked
```

The CLI version has to match the `wasm-bindgen` crate in `Cargo.lock`. On Linux the pack step also needs `libasound2-dev`, `libudev-dev`, and `pkg-config`. Then:

```sh
out=$(mktemp -d)
cargo xtask dist --web --manifest platformer.build.ron --out "$out"
cargo xtask dist --web --manifest games/breakout/build.ron --out "$out"
cargo xtask dist --web --manifest games/dodge/build.ron --out "$out"
website/assemble.sh /tmp/fanalor-site --with-demos "$out"
python3 -m http.server -d /tmp/fanalor-site 8080
```

`assemble.sh` copies this folder and the three `<Name>-web` builds into `demos/platformer`, `demos/breakout`, and `demos/dodge`. Opening `index.html` from disk does not work for the games: a `file://` page may not fetch the wasm or the pack.

Check links and the Open Graph tags without a server:

```sh
python3 website/check.py website
```

## Arena

Arena’s web client builds, and CI already joins it to a native server over WebSocket. It is not on the site. A browser cannot host or search the LAN, solo play is a native `--solo` flag rather than a page query, and GitHub Pages cannot run `arena-server`. The lobby would load and then be unable to start a match. `play.html` says this, with the links to run it yourself.

## Enable GitHub Pages (once)

The workflow does not turn Pages on. After this lands on `main`:

1. Open the repository **Settings → Pages**.
2. Under **Build and deployment**, set **Source** to **GitHub Actions**.
3. If the Pages workflow’s deploy job failed before that setting existed, open **Actions → Pages** and run it again. **Run workflow** dispatches the same file.

The address above is the project site for `Fanalor-Labs/Fanalor-Engine`. No custom domain is configured.
