# Upto: build and run

## Prerequisites

Rust (stable, via rustup) and Node 20+ (`.tool-versions` pins Node 26 for asdf), plus:

* **Ubuntu/Debian:**
  ```sh
  sudo apt install build-essential curl libwebkit2gtk-4.1-dev librsvg2-dev
  ```
* **macOS:** `xcode-select --install`
* **Windows:** Visual Studio Build Tools with "Desktop development with C++".

## Develop

```sh
npm install
npx tauri dev                   # builds the recorder too, next to the window
```

To work with made-up data instead of your own, use a separate data folder:

```sh
export UPTO_DATA_DIR=/tmp/upto-demo
cargo run -p upto-core --example demo_day
npx tauri dev
```

## Package

```sh
npx tauri build                 # this OS's installers, in target/release/bundle/
```

This first builds the recorder (`scripts/build-recorder.mjs`), which Tauri puts next to the
window in every package. Linux gets a `.deb` and `.rpm`, macOS a `.app` and `.dmg`, Windows
an NSIS `.exe`.

There is no AppImage: its files are only available while the window is open, and the
recorder has to keep running after that.

## Release

```sh
node scripts/bump-version.mjs 0.1.0   # Cargo.toml, package.json, tauri.conf.json, lockfiles
# add "## [0.1.0] - <date>" to CHANGELOG.md
git commit -am "Release v0.1.0" && git tag v0.1.0 && git push origin main v0.1.0
```

`.github/workflows/release.yml` runs on `v*` tags: `scripts/check-version.mjs` fails the
release if the tag and the app version differ; it then builds on Linux (x64, arm64), macOS
(Apple Silicon, Intel) and Windows, uploads the installers and `SHA256SUMS.txt` to a draft
release, publishes it with notes from `scripts/release-notes.mjs`, and writes the Homebrew
cask (`Casks/upto.rb`) to `main`. A tag with a suffix such as `v0.1.0-beta.1` becomes a
pre-release and leaves the cask alone. A failed build leaves the release as a draft. To
rebuild an existing tag, run the workflow by hand with the tag as input.

## Install scripts

`install.sh` (Linux and macOS, curl or wget) and `install.ps1` (Windows) download the
latest release asset for the machine, check it against `SHA256SUMS.txt` and install it.
They depend on the asset names the release produces; change both together. They only work
while the repository is public.

## Project layout

```
crates/upto-core       storage, privacy filters, time rules, control socket (no GUI, tested)
crates/upto-recorder   the `upto` program: recorder, tray icon and commands
src-tauri              Tauri v2 window: commands for the page
src                    Svelte 5 UI
scripts                recorder build, smoke test, version bump and check, release notes, cask
install.sh, install.ps1  one-line installers
.github/workflows      CI on Linux, macOS and Windows; release builds on tags
```

| Part | Where |
|---|---|
| Privacy filter | `upto-core/src/filter.rs`: everything recorded goes through it before it is saved |
| Time rules | `upto-core/src/day.rs`: active, watching and away are worked out when a day is shown, never stored |
| Storage | `upto-core/src/store.rs`: one SQLite table of events with a start, an end, a device id and a random id, in UTC |
| Recording | `upto-recorder/src/recorder.rs`: turns a reading every second into events; saves every 30 seconds |
| System access | `upto-recorder/src/platform/`: X11, D-Bus and accessibility names on Linux; Win32 and media sessions on Windows; AppKit and Accessibility on macOS |
| Control | `upto-core/src/control.rs`: the window and the commands reach the recorder over a local socket |

## Tests

```sh
npm run build:recorder -- --debug     # once; the window's build expects it
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
npm run check
scripts/smoke.sh target/debug/upto    # records for a few seconds in a throwaway folder
```

## Privacy rules for the code

* Nothing connects to the network. The page's content policy blocks it too.
* The page can only call the commands in `src-tauri/src/main.rs`. None of them takes a path
  or a program to run.
* Unfiltered titles stay in memory. Only what `filter.rs` returns may be saved or sent to
  the window.
* If it isn't certain that a browser window is a normal one, its title isn't saved.
* The recorder starts only when the user starts it, or at login if they turned that on.
