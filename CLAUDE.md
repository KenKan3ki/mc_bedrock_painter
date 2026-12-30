# Bedrock Painter

A WorldPainter-like terrain painter for Minecraft Bedrock: paint heights, ground, biomes,
trees, caves, ores and structures on a map, then export a Bedrock world. Rust (edition 2024)
for everything that touches worlds and maps, Tauri 2 for the app window, TypeScript + Vite +
three.js for the front end. `README.md` is the user guide; `ROADMAP.md` is the plan; `BACKLOG.md` holds the ideas for
later, open and done.

## Folders

```
crates/bedrock/    writes Bedrock worlds: NBT, subchunks, LevelDB, level.dat, add-on packs,
                   .mcstructure files, updating an exported world in place
crates/terrain/    the land: heightmaps, made-up landscapes (landscape.rs), surface rules,
                   painted layers (paint.rs), caves and decorated caves, ores, erosion,
                   climate biomes (climate.rs), world generation (generate.rs)
crates/project/    the .bpaint project: 128 x 128 tiles (tile.rs), undo/redo, brushes, shapes
                   and limits, paint, presets, structures, own trees/objects, add-ons,
                   new-map settings (newmap.rs), map pictures (render.rs), 3D view data
                   (preview.rs), export a strip at a time (export.rs), opening a world
                   (open_world.rs); tests in src/tests.rs
crates/cli/        `bpaint`, the command-line tool (USAGE at the top of main.rs)
app/src-tauri/     the app's Rust side: Tauri commands in src/lib.rs, texture download in
                   src/textures.rs, window config in tauri.conf.json
app/src/           front end: main.ts (window, tools, dialogs), map.ts, api.ts (one typed
                   wrapper per Tauri command), view3d*.ts, structures.ts, brushmaker.ts
app/structure/     the structure editor window (a copy of the stand-alone editor and
                   .nbt <-> .mcstructure converter); see its README.md
scripts/           build-mac.sh: one Terminal line that builds the Mac app on your own Mac
.github/workflows/ ci.yml (tests, then Windows / Mac / Linux builds as artifacts),
                   retry-mac.yml (re-runs a Mac job that got no GitHub Mac machine)
```

`target/`, `app/node_modules/`, `app/dist/` and `app/src-tauri/gen/` are build output and
are ignored. Don't add build output, worlds (`*.mcworld`) or Minecraft's own textures to git:
the app downloads Mojang's textures on the user's machine.

## Commands

All from the repo root unless noted. `app/src-tauri` is a workspace member, so the workspace
commands cover it.

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                 # unit tests + independent_reader / island_read_back
cd app && npm ci                       # once
cd app && npm run build                # tsc on app/ and app/structure/, then vite build
cd app && npx tsc --noEmit && npx tsc --noEmit -p structure   # type-check only
cd app && npx tauri dev                # run the app with live reload
cd app && npx tauri build --no-bundle  # release app at target/release/bedrock-painter
cargo build --release --bin bpaint     # the CLI at target/release/bpaint
```

CI runs exactly the first three plus `npm run build`; all must pass before a push.
On Linux the app needs `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev
libssl-dev`.

Quick CLI checks, for example:

```
target/release/bpaint project new /tmp/t.bpaint --generate continent --size 512x512 --biomes
target/release/bpaint project export /tmp/t.bpaint --out /tmp/world
```

### Trying the app without a screen

```
Xvfb :99 -screen 0 1600x1000x24 &
DISPLAY=:99 target/release/bedrock-painter &
DISPLAY=:99 import -window root /tmp/shot.png   # screenshot; drive it with xdotool
```

The window opens at 1280 x 800. Don't close the 3D view window with `xdotool windowclose`:
that kills the whole app.

## How the code fits together

- A Tauri command in `app/src-tauri/src/lib.rs` gets a wrapper in `app/src/api.ts`; register
  new commands in the `generate_handler!` list. Long work runs in `background(...)`. A
  command can't return `Option<Response>`: return an empty `Response` instead.
- Project files must keep opening: every new field in a saved struct gets
  `#[serde(default)]` (or a `Default` that matches the old behaviour).
- Edits that change the map go between `begin_edit` and `end_edit`, so one action is one
  undo step; return the changed tiles so the app redraws only those.
- Anything that runs over a whole map works a band of tile rows at a time (see
  `generated_painted`, `export.rs`), so a 16384 x 16384 map still fits in memory.
- New front-end controls follow the existing groups in `main.ts` (`GEN_GROUPS` for
  New > Generate, the dialogs in `index.html`).
- `cargo check --target aarch64-apple-darwin` doesn't work on Linux (it needs Apple's
  compiler); CI cross-builds the Mac app on an Intel Mac instead.

## Docs

Each feature updates README.md (what the user sees) and BACKLOG.md (its line moved to Done,
with the date and the request it answers), in the same commit as the work.

## Releases and CI

- Every push builds Windows, Mac and Linux apps as artifacts (kept 7 days). The Mac app is
  for Apple Silicon (M1 and newer) only, built on `macos-15-intel`.
- GitHub's Mac machines are often all busy; a job that waits 15 minutes is cancelled. That
  makes the run red even when the code is fine. `retry-mac.yml` re-runs it up to 8 times.
  Only start more Mac retries by hand when the owner asks.
- The builds are unsigned on purpose (the owner chose to keep them unsigned).
- `origin` is `BoiJean2331799/mc_bedrock_painter`, which redirects to
  `KenKan3ki/mc_bedrock_painter`; the redirect message on push is normal. Rebase on
  `origin/main` before pushing; other sessions push here too.
- `crates/bedrock/target/` was committed early by mistake and untracked later; it is still
  in the history, so a full clone is larger than the tree.

## The owner's rules

- Every idea the owner suggests goes into the backlog: a row in the Backlog table of the
  project guide (the Claude Doc "Building a better WorldPainter") and a line in BACKLOG.md. The phase order stays as it is.
- On hold until the owner says to start: the dungeon generator (it will be a tool inside
  this app) and custom add-on blocks in structures.
- Keep the repo free of private details: it is public.
