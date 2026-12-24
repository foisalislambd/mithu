<p align="center">
  <img src="assets/brand/mithu-logo.png" alt="Mithu Browser: a cartoon myna perched on a blue globe" width="280">
</p>

<h1 align="center">Mithu</h1>

<p align="center">A small, light browser named after a real bird. Two desktop editions share one frame.</p>

<p align="center">
  <a href="https://github.com/foisalislambd/mithu/releases"><img alt="Release" src="https://img.shields.io/github/v/release/foisalislambd/mithu?label=release"></a>
  <a href="https://github.com/foisalislambd/mithu/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/foisalislambd/mithu/ci.yml?branch=main&amp;label=CI"></a>
  <a href="LICENSE"><img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-blue"></a>
  <a href="https://github.com/foisalislambd/mithu/releases"><img alt="Platforms: Linux, macOS, Windows" src="https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-lightgrey"></a>
  <a href="VERSION.md"><img alt="Version 0.3.14" src="https://img.shields.io/badge/version-0.3.14-2ea44f"></a>
</p>

## Contents

- [The story of Mithu](#the-story-of-mithu)
- [Features](#features)
- [Editions](#editions)
- [Screenshots](#screenshots)
- [Download](#download)
- [Build](#build)
- [Mobile](#mobile)
- [Project structure](#project-structure)
- [Releases](#releases)
- [Roadmap](#roadmap)
- [Engine process](#engine-process)
- [Contributing](#contributing)
- [License](#license)

## The story of Mithu

Mithu was a common myna, a shalik (*Acridotheres tristis*), and one of about six or seven mynas kept by the person who named this browser. He was tame enough to sit on a hand. He had a black head, a yellow beak, a yellow patch around the eye, a brown body, and white patches in the wings.

He was badly hurt by a ceiling fan while it was running. He flew up into the blades and fell. For a few days it was not clear that he would live. The feathers later fell out at the spot where he was hit. The sixth photograph is his head after that injury. He was cared for, and he recovered. He stayed for a long time after that.

Then he flew away on his own, and he was never found again. The other mynas left too, in time. None of the six or seven are still with the family. Of all of them, Mithu is the one this browser is named for.

<p align="center">
  <img src="assets/brand/photos/mithu-1.jpg" alt="Mithu perched in a tree, brown body and a white wing patch" width="180">
  <img src="assets/brand/photos/mithu-2.jpg" alt="Mithu on a metal post, black head, yellow beak, and yellow eye-patch" width="180">
  <img src="assets/brand/photos/mithu-3.jpg" alt="Close view of Mithu's yellow beak and the yellow patch around his eye" width="180">
  <img src="assets/brand/photos/mithu-4.jpg" alt="Mithu sitting on an open hand, white wing patch visible" width="180">
</p>
<p align="center">
  <img src="assets/brand/photos/mithu-5.jpg" alt="Mithu beside a potted tree. The camera date reads December 2022" width="180">
  <img src="assets/brand/photos/mithu-6.jpg" alt="Mithu's head after the ceiling-fan injury, where the feathers had fallen out" width="180">
  <img src="assets/brand/photos/mithu-7.jpg" alt="Mithu on the rim of a planter under a small tree. The camera date reads December 2022" width="180">
</p>

<p align="center"><em>In a tree. On a post. Beak and eye-patch. On a hand.<br>December 2022. His head after the injury, where the feathers fell out. December 2022.</em></p>

Photographs 5, 6, and 7 carry a December 2022 date from the camera. The photographs are already the compressed files in `assets/brand/photos`.

## Features

<table>
  <tr>
    <td width="33%" valign="top"><strong>One frame</strong><br>Tabs, the toolbar, the address bar, bookmarks, and the status bubble are shared by both desktop editions. Tabs can be pinned, dragged to reorder, and scrolled when they overflow; the tab search filters by title or address.</td>
    <td width="33%" valign="top"><strong>Your pages</strong><br>Settings, site settings, history, downloads, bookmarks, extensions, and the new tab live at <code>mithu://</code> and stay on this computer.</td>
    <td width="33%" valign="top"><strong>Own mark</strong><br>A cartoon myna perched on a blue globe. The window does not use another browser's name or logo.</td>
  </tr>
  <tr>
    <td valign="top"><strong>Sharp at any scale</strong><br>The frame snaps to whole pixels at 100%, 125%, 150%, and 200%.</td>
    <td valign="top"><strong>Search you choose</strong><br>The address bar uses DuckDuckGo, Bing, Wikipedia, or a custom engine you add. A hostname opens as HTTPS. Suggestions show page titles and complete the address as you type.</td>
    <td valign="top"><strong>Light or dark</strong><br>Theme, font size, zoom, the home button, and the bookmarks bar are saved and applied.</td>
  </tr>
  <tr>
    <td valign="top"><strong>Bookmark editor</strong><br>The star opens a small editor to name the bookmark or remove it, instead of toggling silently.</td>
    <td valign="top"><strong>Downloads bubble</strong><br>A toolbar button shows each download's size and progress, with open, cancel, retry, and remove.</td>
    <td valign="top"><strong>Delete browsing data</strong><br>A dialog with time ranges and data types, from the menu or the keyboard.</td>
  </tr>
</table>

Keyboard: Enter submits the address bar. Alt+Left and Alt+Right walk history. Ctrl+L focuses the address bar, Ctrl+T opens a tab, Ctrl+W closes one, Ctrl+Shift+T reopens a closed tab, Ctrl+Tab cycles tabs, Ctrl+1 to Ctrl+8 jump to a tab and Ctrl+9 to the last one, Ctrl+R or F5 reloads, Ctrl+F finds in the page and Ctrl+G finds the next match, Ctrl+B toggles the bookmarks bar, Ctrl+D bookmarks the page, Ctrl+Shift+O opens the bookmark manager, Ctrl+H opens history, Ctrl+J opens downloads, Ctrl+S saves the page, Ctrl+Shift+Delete opens Delete browsing data, F11 toggles fullscreen, and Ctrl+Shift+N opens a private window.

## Editions

| | Mithu | Mithu Lite |
| --- | --- | --- |
| Binary | `mithu` | `mithu-lite` |
| Engine | [Servo](https://github.com/servo/servo), linked from `third_party/servo` | The operating-system web view through [`wry`](https://github.com/tauri-apps/wry): WebKitGTK, WKWebView, or WebView2 |
| Disk | about 96 MB | about 5 MB |
| about:blank RAM | 361 MB RSS, one process | UI about 353 MB RSS, plus WebKit's web and network processes |
| Choose it when | You want Servo in-process | You want a small binary and today's sites |
| Build | Compiles Servo. The submodule is required | Does not compile Servo. The submodule still has to be on disk so Cargo can resolve the workspace |

Those sizes are from Linux x86_64 release builds (`opt-level = "z"`, thin LTO, stripped). On that machine, Lite loaded example.com in 846 ms, English Wikipedia in 1.1–1.4 s, GitHub in 2.0–2.1 s, YouTube's logged-out home in 3.5 s, and BBC in 1.2 s. Servo still drops some images, and video sites that need a proprietary codec do not play.

## Screenshots

<p align="center">
  <img src="docs/screenshots/lite-wikipedia.png" alt="Mithu Lite showing the English Wikipedia main page" width="880">
</p>

<p align="center"><em>Mithu Lite on English Wikipedia, 1280×800, Linux.</em></p>

<p align="center">
  <img src="docs/screenshots/mithu-wikipedia.png" alt="Full Mithu, Servo, on English Wikipedia" width="420">
  <img src="docs/screenshots/lite-github.png" alt="Mithu Lite on GitHub" width="420">
</p>
<p align="center">
  <img src="docs/screenshots/page-newtab-home.png" alt="Mithu new tab: bird logo, search box, and shortcut tiles" width="420">
  <img src="docs/screenshots/page-newtab-home-dark.png" alt="Mithu new tab in the dark theme" width="420">
</p>

<p align="center"><em>Same frame on Wikipedia and GitHub. The new tab is Mithu's own page: the bird mark, a search box for the chosen engine, and shortcut tiles.</em></p>

The internal pages use the same layout in light and dark.

<p align="center">
  <img src="docs/screenshots/page-menu.png" alt="Mithu app menu open over the new tab" width="420">
  <img src="docs/screenshots/page-settings.png" alt="Mithu settings, You and profile, light theme" width="420">
</p>
<p align="center">
  <img src="docs/screenshots/page-settings-dark.png" alt="Mithu settings, You and profile, dark theme" width="420">
  <img src="docs/screenshots/page-site-settings.png" alt="Mithu site settings, with Ask first on each permission" width="420">
</p>
<p align="center">
  <img src="docs/screenshots/page-privacy.png" alt="Privacy and security settings, with coming-soon marks on features this build does not enforce" width="420">
  <img src="docs/screenshots/page-history.png" alt="Mithu history page with visits grouped by day" width="420">
</p>
<p align="center">
  <img src="docs/screenshots/page-downloads.png" alt="Mithu download history" width="420">
  <img src="docs/screenshots/toolbar-icons.png" alt="Toolbar with the outline icon set" width="420">
</p>
<p align="center">
  <img src="docs/screenshots/page-bookmarks.png" alt="Mithu bookmarks manager with the Bookmarks bar folder open" width="420">
</p>

<p align="center">
  <img src="docs/screenshots/group-permission.png" alt="A tab group named Work, its color editor, and a camera permission prompt with Block and Allow" width="720">
</p>

<p align="center"><em>App menu, settings, site settings, history, downloads, and bookmarks. The last picture is a tab group named Work, its editor, and a camera prompt.</em></p>

## Download

Published desktop builds are on [GitHub Releases](https://github.com/foisalislambd/mithu/releases). The newest published tag is [v0.3.0](https://github.com/foisalislambd/mithu/releases/tag/v0.3.0), and this tree is that version. Each release includes `SHA256SUMS`. The sums below belong to v0.1.5 only.

| Platform | Mithu | Mithu Lite |
| --- | --- | --- |
| Linux x86_64 | `mithu-linux-x64` | `mithu-lite-linux-x64` |
| macOS | `mithu-macos` | `mithu-lite-macos` |
| Windows x64 | `mithu-windows-x64.zip` | `mithu-lite-windows-x64.exe` |

From the directory that contains the downloaded files and `SHA256SUMS`:

```bash
sha256sum -c SHA256SUMS
```

On Windows, `Get-FileHash` prints the same digest. v0.1.5:

```text
820b04c4ce796237a0f17825b6cb66a2028b3b7a7e6d3f1cb632d70607b57e4a  mithu-linux-x64
9bc119f7c9c10456d78327575da2498a80aea64ecac895b2e86f73953cef3ba8  mithu-lite-linux-x64
972cf7209ef1d712d3fa057788320d8be08a9dfe8851264bf49d80286d176524  mithu-lite-macos
78d0646e68f11be83b561bf3cd3938234d2bf1b6176d20e9b2804770d696edef  mithu-lite-windows-x64.exe
f2abbae5c24adc6575cd4924fde8e08fb78c3aef031a18c64055b8b7b2abd202  mithu-macos
cd928ca784f7eedbbd0b24ed451c90a672ff3d1ebe37a25ec39acf22cf882400  mithu-windows-x64.zip
```

Mark the Linux and macOS files executable (`chmod +x`). On Linux, Lite needs WebKitGTK 4.1 (`libwebkit2gtk-4.1-0`) and `GDK_BACKEND=x11`. Windows Lite needs the WebView2 runtime, which current Windows already includes.

`mithu-windows-x64.zip` holds `mithu.exe`, the Visual C++ runtime DLLs it links (`VCRUNTIME140.dll`, `VCRUNTIME140_1.dll`, `MSVCP140.dll`), ANGLE (`libEGL.dll` and `libGLESv2.dll`), and a short readme. The page is drawn through ANGLE, because raw WGL needs `WGL_NV_DX_interop`. Set `ANGLE_DEFAULT_PLATFORM=warp` for software rendering. Servo's resources are compiled into the executable. Unzip the folder and run `mithu.exe` from that folder.

The release builds of `mithu.exe` and `mithu-lite.exe` are Windows GUI programs, so opening one does not create a terminal. `--version` and `--smoke-test` still print when you start them from a console. A fatal error is appended to `%LOCALAPPDATA%\Mithu\mithu.log` and shown in a message box. The binaries are not code-signed. Windows SmartScreen warns on a new unsigned download because of Mark-of-the-Web, not because a scanner found a payload. If the Windows window closes at once, the reason is in that log.

Phone builds are not in the release. See [Mobile](#mobile).

## Build

Rust stable is pinned in `rust-toolchain.toml`.

**Lite, Linux:** `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`. Run with `GDK_BACKEND=x11`.

**Full Mithu, Linux**, also needs Servo's libraries:

```bash
sudo apt-get install -y build-essential cmake pkg-config python3 gperf \
  libclang-dev libssl-dev libfontconfig1-dev libfreetype-dev \
  libglib2.0-dev libgtk-3-dev libunwind-dev \
  gstreamer1.0-plugins-good libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev
```

macOS needs Xcode Command Line Tools. Windows needs Visual Studio C++. Full Mithu on Windows also needs the toolchain Servo documents after the submodule is present.

```bash
git clone --depth 1 https://github.com/foisalislambd/mithu.git
cd mithu
git submodule update --init --depth 1 third_party/servo

cargo run -p mithu-lite
cargo run -p mithu
tools/package.sh lite
tools/package.sh full
cargo test --workspace
```

`tools/package.sh` runs `tools/version.py sync` first, so the binaries follow `VERSION.md`. On Windows, `tools/package-windows.ps1` does the packaging.

## Mobile

The phone projects are in the tree. The Android `servo` flavor links the real Servo engine; Lite and iOS use the system web view. `tools/install-mobile-assets.sh` writes the shared internal pages (new tab, history, downloads, bookmarks, settings), the logo, and the fonts at build time. Those files are not committed.

The phone frame is designed after the Chromium browser on Android and is shared by both editions:

- `crates/ui::mobile` paints it and hit-tests it, in the same one-state/one-paint architecture as the desktop frame: a 56dp top toolbar (the reference's default is the top bar; there is no bottom toolbar and no tab strip on phones) with a 48dp omnibox pill, a tab-count button, and an overflow (⋮) button; 48dp touch targets throughout; the overflow menu as a sheet with an icon action row (forward, reload, bookmark, page info) over list rows; a two-column grid tab switcher; an omnibox that expands across the bar while editing, with the suggestion dropdown under it; and a progress line at the top of the page. Lite's sheet keeps the essentials (new tab, history, downloads, bookmarks, share, find, settings, help); the full sheet adds private tabs, Add to Home screen, and the Desktop site toggle.
- `crates/mobile::browser` is the shell model both phone hosts drive: tabs and their session history, the omnibox edit buffer and suggestions, menu and switcher state, bookmarks, and download records. It turns frame hits into effects (`Load`, `OpenInternal`, `Share`, …) that the host executes against its web view.
- The Android Lite and iOS shells host system web views under a native toolbar in the same layout (56dp bar, omnibox field, tab-count button, overflow menu with the Lite items), with one web view per tab and downloads handed to the system download manager on Android. The Android `servo` flavor keeps the same chrome but renders pages with Servo itself (the pinned official Servo Android library, `libservoshell.so`, downloaded at build time and checksum-verified); its tabs share Servo's one embedding surface, and find-in-page, zoom, desktop UA, downloads and per-site permission prompts wait on Servo embedding APIs.

| | Android | iOS |
| --- | --- | --- |
| Path | `mobile/android` | `mobile/ios` |
| What builds | A Gradle app, flavors `lite` and `servo` | `MithuLite.swift`, a WKWebView controller, plus `Info.plist` |
| App id | `org.mithu.lite` and `org.mithu.servo` | `org.mithu.lite` |
| Engine today | `servo` flavor: Servo; `lite` flavor: Android WebView | WKWebView |

Android uses compile SDK 37.2 (Servo's library requires it), min SDK 26 for Lite and 29 for the arm64-only Servo flavor. `versionName` and `versionCode` follow `VERSION.md` (0.1.7 is code 1007). CI builds a debug APK, which the Android Gradle Plugin signs with the debug keystore (`gradle assembleDebug` in `mobile/android`). `tools/ios-unsigned.sh` compiles `MithuLite.swift` into an unsigned `MithuLite.app` with the iOS SDK. That is not an App Store archive. Icons for both platforms are in `assets/android`, `assets/android-lite`, and `assets/ios`.

The Rust side is verified headlessly: `cargo test -p mithu-ui -p mithu-mobile` covers the mobile frame's geometry, hit-testing, and the shell model, and `cargo run -p mithu-ui --example mobile_shots -- <dir>` renders the phone frame (toolbar, menu sheets, switcher, focused omnibox; light and dark) to PNGs. Building the APK or the iOS app still needs the Android SDK or Xcode, which are not in this tree's environment; the Kotlin and Swift shells above are written against the platform SDKs and are compiled by CI, not here. A release-signed APK (an upload keystore and `bundleRelease`) and an App Store archive remain release work.

GitHub releases ship desktop Linux, macOS and Windows plus both Android APKs; the release workflow fails if the main APK does not contain `libservoshell.so`.

## Project structure

| Path | What it is |
| --- | --- |
| `crates/ui` | Shared desktop frame, the mobile frame (`mobile` module), `mithu://` pages, menus, and the mark |
| `crates/text` | Noto Sans and Noto Sans Bengali, drawn in the frame |
| `crates/shell` | Servo tabs under that frame |
| `crates/composite` | Draws the frame over Servo's page on the GPU. Allows `unsafe` for the GL calls |
| `crates/mobile` | Phone shell model (tabs, omnibox, menu, switcher) and the shared internal pages for the phone shells |
| `crates/host` | Win32 console attach. Allows `unsafe` for that call |
| `app/mithu` | Full desktop window |
| `app/mithu-lite` | Lite desktop window, one OS web view per tab |
| `mobile/android`, `mobile/ios` | Phone projects |
| `third_party/servo` | Servo submodule for the desktop build. Android links Servo's official AAR instead; Lite never links Servo |
| `VERSION.md` | The only version to edit |
| `assets/brand` | Logo, marks, icons, and the photographs |

Page text uses the Roboto files in `assets/fonts/roboto`. Frame icons are the Lucide outline set in `crates/ui/icons/lucide`, rasterized with resvg at the size they are drawn.

## Releases

The version is the first line of [VERSION.md](VERSION.md). Right now that line is `0.3.14`. That file is the only place to change it.

`python3 tools/version.py sync` copies the line into `[workspace.package] version`, the workspace packages in `Cargo.lock`, the version badge at the top of this file, and, when those projects are in the tree, Android `versionName` / `versionCode` and iOS `CFBundleShortVersionString`, `CFBundleVersion`, `MARKETING_VERSION`, and `CURRENT_PROJECT_VERSION`. The numeric code is `major * 1000000 + minor * 1000 + patch` (0.1.7 is 1007). `python3 tools/version.py check` prints any files that still differ and exits 0. `python3 tools/version.py set 0.1.7` writes `VERSION.md` and syncs.

Pushing `main` publishes a GitHub Release only when that version is strictly greater than the newest `v*` tag. Each build runs `sync` before compiling.

## Roadmap

1. Broader Servo page fidelity, including images and sites that need a media codec.
2. Saving a file a site starts, in the Servo edition. Save page already writes into the downloads folder.
3. Lite on Wayland.
4. Servo on iOS, and the Android Servo embedding gaps (find, zoom, downloads, permissions).
5. Code signing for the desktop downloads.

[docs/ROADMAP.md](docs/ROADMAP.md) is the older note from the in-tree engine. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) describes the Servo shell.

## Engine process

Alongside this browser, the same project builds its own engines in Rust, one repository per engine. The goal is a similar system built from our own code: each engine matches the behaviour of the upstream it replaces, so sites and apps keep working the same way, while the code, the licence (Apache-2.0), and the decisions stay ours.

| Engine | Replaces / ports | Progress |
|---|---|--:|
| [reed](https://github.com/foisalislambd/reed) | Blink (HTML, CSS, layout, paint) | 75.6% |
| [Lintel](https://github.com/foisalislambd/Lintel) | V8 (JavaScript, WebAssembly) | 57.4% |
| [gable](https://github.com/foisalislambd/gable) | Skia, cc, viz (2D graphics, compositor) | 75.5% |
| [dormer](https://github.com/foisalislambd/dormer) | ANGLE, Dawn, Tint (GPU) | 44.5% |
| [tercel](https://github.com/foisalislambd/tercel) | Chromium net (network) | 100.0% |
| [transom](https://github.com/foisalislambd/transom) | Chromium media, WebRTC | 99.7% |
| [eave](https://github.com/foisalislambd/eave) | Chromium storage | 98.8% |
| [purlin](https://github.com/foisalislambd/purlin) | Chromium content, sandbox | 92.8% |
| [mullion](https://github.com/foisalislambd/mullion) | Flutter (UI framework) | 100.0% |
| [frieze](https://github.com/foisalislambd/frieze) | HarfBuzz (text shaping) | 100.0% |
| [canon](https://github.com/foisalislambd/canon) | ICU (internationalisation) | 99.6% |
| [plinth](https://github.com/foisalislambd/plinth) | LevelDB (key-value store) | 100.0% |
| [lantern](https://github.com/foisalislambd/lantern) | media containers (the FFmpeg format layer, from public specs) | 100.0% |
| [bastion](https://github.com/foisalislambd/bastion) | BoringSSL (TLS, crypto) | 100.0% |
| [wainscot](https://github.com/foisalislambd/wainscot) | PDFium (PDF) | 100.0% |

Progress as of 2026-12-22, from each repository's `PROGRESS.md` on `main`. A headline can round to 100.0% while partial rows remain; an engine is only called complete when every row is `done`. Lantern's 100% covers its own list of 63 spec-defined units, not all of FFmpeg. Transom, canon, eave, and purlin are code-complete for their scope and work there has stopped; their remaining gap is platform or hardware verification that cannot run on our machines, and their headlines stay honest below 100%.

### How the porting works

- **File by file, not line by line.** Each upstream source file is one row in the engine's `FEATURES.tsv`. We read what that file does — its behaviour, constants, and error cases — and write our own Rust implementation that does the same job. It is not a translation of the upstream code.
- **Licence-clean.** Only Apache-2.0-compatible sources are read. Rows whose upstream is LGPL/GPL/AGPL/MPL are not opened; those parts are written from public specifications and observed behaviour instead.
- **Bangla support stays, documentation is English.** Bengali text shaping, fonts, locales, and test fixtures are part of the work; project documentation is written in English only.

### Partial and done

Every row is `todo`, `partial`, or `done`, and the headline is computed from those rows, never written by hand:

- `partial` needs real Rust code of at least 10% of the upstream file's lines, plus real passing tests for that row. Its credit is capped at half: `min(0.5, rust_lines / upstream_lines)` of the row.
- `done` needs at least 15% of the upstream lines, passing tests, and no stub, re-export, or "simplified / not ported" admission in the code. A `done` row earns full credit.
- When one Rust file covers several rows, its lines are split evenly across those rows, so the same code is never counted twice.

This cap is deliberate, and it has a visible effect: adding more `partial` code stops raising the headline once the cap is reached. The only way up from there is converting large `partial` rows to `done` — finishing them properly and wiring them into the live pipeline. That conversion is the current focus for reed, gable, Lintel, and dormer.

### Live wiring (v3.1) and the gate

Since the v3.1 rules, code only counts when it is live:

- A new module must be called from non-test production code. A file that only a bare `mod` declaration mentions earns no credit, and references from other unwired files do not count.
- `#![allow(dead_code)]` is rejected in added or modified production files.
- Work extends the existing port files instead of adding parallel side files, and duplicated topics are merged into one wired implementation.
- Tests are never weakened, deleted, renamed, or `#[ignore]`d to pass, and golden files are never edited to match wrong output.

Every change goes through the same gate before it lands:

1. Rebase on fresh `main` and read the repository's `AGENTS.md` first; where it is stricter, it wins.
2. Run the full suite: `python3 tools/check.py --pr origin/main`.
3. Paste the exact result line into the pull request, for example `GATE-OK tests: 45172 passed, 0 failed | headline 57.4%`. Counts are never hand-written.
4. Squash-merge only after that line passes on the rebased branch, then delete the branch.

### Conformance, measured honestly

Headline percentages measure ported scope, not correctness, so the browser engines are also measured against the public suites:

- **Lintel, Test262: 85.37%** (89,272 of 104,565 tests, full run on 2026-12-22; strict 86.18%, sloppy 84.60%, intl402 36.45%).
- **reed, WPT reftest: 38.1%** (11,062 of 29,035, full run on 2026-12-22), crashtest 100%. This uses reed's own reftest method (fixed 800x600 raster, no fuzzy matching, viewport, animation, or JavaScript), so it is not directly comparable to a browser's pixel-compare score.

Both numbers were almost flat across many recent waves even as test counts grew, because `partial` models were growing faster than live behaviour. That is exactly what the `done`-conversion focus above is meant to fix, and the suites are re-run when a large gain is expected rather than on a routine schedule. Estimates are labelled as estimates; only full runs are reported as results.

### GPU: wgpu today, dormer tomorrow

gable currently renders through [wgpu](https://github.com/gfx-rs/wgpu) behind our own `GpuBackend` trait, with no wgpu types in the interface. That is temporary: dormer, our own ANGLE/Dawn/Tint port, is being built to take that place behind the same trait, so the code above it does not change when our engine replaces the borrowed one.

## Contributing

Issues and pull requests go to [github.com/foisalislambd/mithu](https://github.com/foisalislambd/mithu). Read [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). Report a security problem through [SECURITY.md](SECURITY.md).

The interface stays in English. Workspace crates forbid `unsafe` code, except `crates/host` (the Win32 console attach) and `crates/composite` (the GL calls). Do not weaken TLS hostname checks.

## License

Licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE). Upstream notices in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

The "Mithu" name and logo are not licensed under Apache-2.0 (or any other software license). You may not use them to endorse or promote a derived product without permission.

`third_party/servo` is [Servo](https://github.com/servo/servo) and stays under MPL-2.0; it is not relicensed. The Lintel, Reed, Tercel, Gable, Purlin, Transom, Eave, and Wainscot engines are also Apache-2.0.
