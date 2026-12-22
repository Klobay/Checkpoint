# Building Checkpoint

Requirements: Rust (stable), Node.js 22, and on Windows the WebView2 runtime (included with
Windows 10 and 11).

```bash
npm ci
```

```bash
npm run tauri dev
```

```bash
npm run tauri build
```

The standard installers are written to `target/release/bundle/nsis` and `target/release/bundle/msi`, and the
portable app is `target/release/checkpoint.exe`. To publish a release that installed copies
update to, use `npm run release` as described in [RELEASING.md](RELEASING.md).

To work on the interface in a normal browser, run `npm run dev` and open
`http://localhost:1420`. Outside the app window the UI uses built-in sample data
(`src/api/mock.ts`), so no Rust build is needed.

## Tests

```bash
cargo test --workspace
```

```bash
npm test
```

The game detection, archive, vault and restore code lives in `crates/checkpoint-core` and has
no Tauri dependency. Its tests use a fake registry and file system, so they also run on Linux.

## Updating the bundled save database

```bash
cargo run -p checkpoint-core --bin slim-manifest -- <path to ludusavi manifest.yaml> src-tauri/resources/manifest.slim.json.gz
```

This keeps only the Windows save locations and writes the compressed file that is embedded in
the app.

## Project layout

```
crates/checkpoint-core/   detection, save paths, archives, vault, restore (pure Rust)
src-tauri/                Tauri shell: commands, scheduler, tray, cover art, manifest updates
src/                      React interface
installer/                Checkpoint's setup window (installs and updates the app)
scripts/                  set-version, release, the logo files (logo.mts) and the README banner
docs/                     guide, building, releasing and the README pictures
docs/superpowers/         design spec and implementation plan
DESIGN.md                 visual design reference
```

## README pictures

The banner is generated from the app's own logo:

```bash
npx tsx scripts/readme-banner.mts
```

The screenshots in `docs/images` show the browser version with its sample games.
