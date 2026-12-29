# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Offline clipboard manager for Windows (also builds on Linux/macOS), pure Rust: egui/eframe UI, redb storage, text in
images read by Windows or by a vision model on a server, and semantic search with an OpenAI-compatible embedding server.
The user saves their servers in Settings, each with the models used on it.

## Commands

```bash
cargo run                                   # debug build; image crates are still optimised (see Cargo.toml)
cargo test --config ci/fast-build.toml      # what the pre-push hook runs; much faster from a cold cache
cargo test search::tests::hybrid_is_ordered_by_relevance   # one test
cargo clippy --all-targets --config ci/fast-build.toml
cargo check --target x86_64-pc-windows-gnu  # Windows-only code paths from Linux (needs mingw-w64 for aws-lc-sys's C code)
prek run --all-files                        # every git hook: file checks, fmt, clippy -D warnings (see CONTRIBUTING.md)
cargo deny check -W unmaintained            # licenses, advisories, duplicates, crate sources (deny.toml)
```

- Some tests are `#[ignore]` and need a model server, an image or the network:
  `EMBED_URL=… cargo test -- --ignored server_lists_models_and_embeds`, `READER_URL=… OCR_IMAGE=…`
  (`server_reader_reads_text`), `OCR_IMAGE=…` (`windows_reader_reads_text`), and `models_dev_lists_models`
  (downloads the models.dev list, about 6 MB). `every_copy_arrives_while_another_program_reads` runs alone, on a
  clipboard of its own: `cargo test -- --ignored --exact clipboard::tests::every_copy_arrives_while_another_program_reads`.
- `SAMPLE_HOME=<empty folder> cargo test -- --ignored sample_history` fills a data folder with made-up items over two
  weeks; start the app with `CLIPBOARD_MANAGER_HOME` set to it to check the window or take screenshots. The items take
  their programs from `SAMPLE_PROGRAMS` (`Teams.exe=<path>;Code.exe=<path>`, for programs a test can't find), then from
  four Windows paths and the App Paths registry key.
- When the repo lives on Google Drive (as in Colab), build with `CARGO_TARGET_DIR` pointing outside it.
- `CLIPBOARD_MANAGER_HOME=<dir>` gives a throwaway data folder (config, history) for testing.
- `CLIPBOARD_MANAGER_LOCAL_PORT_OFFSET=<n>` moves the usual ports the app looks for model servers on this PC on
  (Settings, AI & Search and Servers, and the checklist), so a stand-in server can take a real one's place in a test copy.
- `--release` (no LTO) is the shipping build. Don't publish a local build; CI builds, signs and publishes releases.
- The UI can be checked under Xvfb (`xclip` to feed the clipboard, `xdotool` to drive it, `import` to screenshot);
  windows need `xdotool windowfocus` before key presses register.

## Pictures of the UI

- To see or show the app's screens on the maintainer's PC, always use the picture tool in
  `D:\clipboard-manager-picture-tool`; read its `README.md` first. It builds a copy of this project and draws the real
  screens without a window, with made-up items: `uv run picture.py shoot en-popup dark-popup ar-popup`, run in its
  folder. Don't build another tool, and don't photograph the app's window.
- Take the before pictures before changing the code. A missing screen goes into the tool's `pictures.rs`, not into this
  repo. When a code change makes the tool stop, fix its `hooks.patch` or `pictures.rs`.
- At most two agents build at the same time, each with its own `--copy` and `--from`. Don't take pictures while a cargo
  command runs.
- Two skills in `.agents/skills` use the tool; read the `SKILL.md` before UI work: `ux-ui-hillclimb` (improve screens in
  rounds with a council of models) and `visual-first-preview` (show changes as before-and-after pictures).

## Working on Windows

- Needs Rust 1.95 or newer (egui 0.38 requires it; the release job uses the runner's Rust, or the newest stable when
  that is older) on the MSVC toolchain, plus the Visual Studio C++ build tools for the linker.
- The commands above work in PowerShell. Set variables first, for example
  `$env:OCR_IMAGE = "..."; cargo test -- --ignored windows_reader_reads_text`.
- If the released app is installed on the same PC, a dev build can disturb it:
  - Without `CLIPBOARD_MANAGER_HOME`, it opens the installed app's data folder (`%APPDATA%\clipboard-manager\data`).
  - Start at sign-in is one per-user `Run` registry value named "Clipboard Manager". A release build corrects its
    path at start (`autostart::refresh`, which never turns it back on); a dev build leaves it alone. Switching the
    setting in a dev build's Settings still points it at the dev exe; starting the installed app once fixes that.
  - Two apps can't register the same global shortcut. Quit the installed app before testing shortcuts.

A throwaway data folder for a dev build:

```powershell
$env:CLIPBOARD_MANAGER_HOME = "$env:TEMP\clipboard-manager-dev"
cargo run
```

## Architecture

One egui `App` (`src/app.rs`) owns all state; background threads talk to it over `mpsc` channels and wake it with
`ctx.request_repaint()`:

- **Clipboard watcher** (`clipboard.rs`) polls the clipboard and sends `Captured` (text/image/files, or `Skipped` for
  secrets and app-marked sensitive data; the secret rules are in `privacy.rs`).
- **Worker** (`worker.rs`) owns the OCR engine and the embedder; takes `Job`s (OCR, embed, set backend, query vector)
  and returns `Event`s. Embeddings are stored per model key, so switching models re-indexes without losing others.
- **Image loader** (`images.rs`) decodes thumbnails/previews off the UI thread.
- **Background** (`app/background.rs`): saving a copied image as PNG and copying an item back run in order on one
  thread; each import reads its files on its own thread and sends them in batches. Results come back as `Done`
  messages, and `App::finish` saves them through the `Library`.
- **Store** (`store.rs`): redb; items as JSON (new fields need `#[serde(default)]`), images as PNG files beside it. On Windows
  both are encrypted with the history's key (`vault.rs`, sealed with DPAPI); read and write images only through
  `store.images` (`ImageFiles`), never with `image::open` on an item's path.
- **Library** (`library.rs`): the history in memory (items, their lower-cased search text, the current model's vectors)
  kept in step with the store. Every change to the history goes through it; it has no UI code and its own tests.
  Items sit behind `Arc`, so `snapshot()` hands a search the whole history without copying texts or vectors.
- **Search** (`search.rs`): keyword score plus cosine similarity; text and image similarities are each scaled by their
  best match before merging (the "modality gap"), Smart adds a keyword boost, and `order()` applies the Sort by choice.
  It runs on the `Searcher` thread; only the newest search's results are shown. Results are `Hit`s by item id, so
  after removing items `App` also takes them out of `results` (`drop_removed`).

`App::logic` runs every frame **even while the window is hidden** (tray mode), so channel draining, tray commands,
hide/show and update checks live there (`window_logic`, `update_logic`, `handle_events`); `App::ui` only draws.
`App::ui` draws nothing while the app counts the window hidden, so a hidden window that something else shows (another
program, Windows) would stay black: `notice_outside_show` counts such a show as a show, and `WindowCtl::hide` ends a
picture's full screen first, as ending it later shows the window again (winit's `SetWindowPlacement`).
The other files in `src/app/` each hold one job of `App` (an `impl App` block with its types and tests): `window.rs`
(show and hide), `updating.rs`, `hotkeys.rs`, `toasts.rs` (the messages and their time, `Messages`), `results.rs` (the
search shown; `ListState` is a list's search, filters and selection), `selection.rs`, `paste_order.rs` (items pasted one
by one, D120), `text_shapes.rs` (a text in another shape, D119) and `server_lists.rs`.
`src/app/view/` is the main window (`mod.rs` wires `top_bar`, `list`, `grid`, `details`, `chrome`, `keyboard`), `src/app/settings/` the settings (one file per page, `mod.rs` the frame); settings apply live except a server's
settings (Save in its editor, `settings/servers.rs`) and global hotkeys, and a change that would send to a server
outside this PC waits for the user's yes (`PendingSend`). `Config` (`config.rs`) is JSON with `#[serde(default)]`, so
new fields need defaults. It keeps the saved servers with their models; `Config::search_backend` and
`Config::text_reader` put the models in use together with their servers for the worker.

Other modules: `update.rs` (self-update), `tray.rs`, `autostart.rs`, `i18n.rs`, `embed/` (the HTTP server client, the
servers found on this PC and the model programs installed on it), `llama.rs` (the `llama-server` command Settings shows; the
app never starts it, D113), `ocr/` (Windows' reader and the server reader), `catalog.rs` (models.dev lookups
and the prompts well-known models need, for Fill in details), `import.rs` (files/folders as items), `win_v.rs` (Win+V for
the popup: Explorer's turned-off Win shortcuts, and restarting Explorer in a helper process).

## Conventions that aren't obvious from one file

- **No UI text in the code.** Every text is a key in `locales/en/main.ftl` and `locales/ar/main.ftl` (Project
  Fluent): `t!("details-copy")`, `t!("toast-cleared", count = n)`. Errors use `log_error!`, which logs the English text
  and returns the text to show. Keys start with the part of the window; whole sentences, never pieced together; plural
  forms live in the files. Tests check that both languages have the same keys and values, and that code and files
  match. See `docs/TRANSLATING.md`.
- **Right-to-left:** egui shapes Arabic but lays runs out left to right, so text goes through `src/app/bidi.rs`. In
  UI code use the helpers in `view/widgets.rs` — `txt`, `lbl`, `tip`, `row`, `far`, `row_wrapped`, `paint_text`, `flip`,
  `start_anchor` — instead of `ui.label`/`ui.horizontal`/`painter.text`, and mirror hand-placed rects with `flip`.
  Text boxes are `Field` (`view/field.rs`), never `egui::TextEdit`: egui puts the cursor in the wrong place in
  Arabic, so `Field` draws such text, its cursor and its selection itself (D106).
- **Icons** are SVGs in `assets/icons` (Fluent UI System Icons and Material Symbols, chosen by the maintainer), white,
  tinted at runtime via `icons::paint`. Never hand-draw an icon or use emoji/font glyphs; show options from popular
  icon sets and let the maintainer pick. The app icon, chosen by the maintainer, is drawn in `assets/app-icon/app.svg`
  (`app-small.svg` for 16 to 24 px). `cargo run --example app_icon` makes `app.ico` from them, which `build.rs` puts in
  the exe and the installer shows; the window and the tray draw `app-small.svg`. Server types show their brands' own
  logos from `assets/logos` (sources and licenses there), drawn by `icons::paint_logo`: llama.cpp, vLLM and Unsloth
  keep their colours, chosen by the maintainer; the others are white and tinted.
- Panel frames must use opaque fills (nothing is painted beneath a panel; translucent fills show black).
- Commit messages: no `Co-Authored-By` trailers (the prek `commit-msg` hook rejects them).
- A breaking change to settings or stored data ships with a migration in the next version; remove the migration in
  the version after that (D33 in `docs/WORK-PLAN.md`).

## Releases and CI

- GitHub runs no tests or lint (D110): the prek hooks run `cargo fmt` and clippy before each commit and the tests
  before each push, so install them (`CONTRIBUTING.md`). A push that skips them still publishes a release.
- `dependencies.yml` runs cargo-deny (`deny.toml`) when the crates change on `main` and every Monday. An advisory that
  can't affect the app goes in `advisories.ignore` with the reason.
- Every push to `main` that changes code runs `build-windows.yml`, which builds with `BUILD_NUMBER`, signs the release
  line (version, build, size, SHA-256, links) with the Ed25519 `UPDATE_SIGNING_KEY` secret, and publishes release `v<Cargo version>-build.<run>` with the exe,
  `updater.json`, a Scoop manifest and winget manifests (schema 1.12.0). Docs-only pushes don't release.
- Self-update (`update.rs`) reads `releases/latest/download/updater.json`, verifies SHA-256 and the signature against
  `PUBLIC_KEY`, swaps the exe (running one renamed `.old`) and relaunches with `--after-update`. The new version keeps
  `.old` until its window has drawn and stayed open 10 seconds; a `.update-pending` marker counts its starts until
  then, and when two never got there the third puts `.old` back and skips the failed version (`update::check_pending`,
  right after the one-copy check in `main`). Local builds have no `BUILD_NUMBER` and never update.
  `CLIPBOARD_MANAGER_UPDATE_URL` points the check at a test server.
- Bump the version in `Cargo.toml` for a release worth noticing (patch for fixes, minor for features).
- Release notes come from `CHANGELOG.md`: the release job puts the section for the `Cargo.toml` version at the top.
  Add the notes there before a push that makes a release.
