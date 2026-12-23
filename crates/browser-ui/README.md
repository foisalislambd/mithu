# Mithu | browser-ui 0.5.0

A native Rust UI crate for a modular browser. The myna bird is drawn with Rust paths in src/view/brand.rs. The crate uses std, forbids unsafe code, and has no Cargo dependencies. The optional Linux demos link native libraries via FFI. The shipped PNG files are headless renders from sample data.

## Run locally

Use Rust 1.85 or later in this directory.

```sh
cargo test --offline
cargo build --lib --release --offline
# Linux with Cairo, Pango and GObject
cargo run --features linux-preview --example preview
# Linux with GTK 3 and a graphical session
cargo run --features linux-demo --example window
# Android ARM64 library only
rustup target add aarch64-linux-android
cargo build --lib --release --target aarch64-linux-android
```

Resize the demo below 740 logical pixels to see mobile controls. Try Ctrl+L, type git, press Down then Enter. Use Ctrl+T, Ctrl+W and Ctrl+Shift+T. Open the puzzle button or the three-dot menu. Click the extension name for details and the switch to request an enable change. The demo uses in-memory data. The page area is a placeholder. The demo keeps a temporary back and forward list for each tab. It does not print navigation input. No extensions are installed or executed.

## Changes in 0.5

- Dark mode now puts a soft light circle behind favicons in tabs, suggestions, shortcuts and Continue browsing. The new tab myna has no white ring. The shortcut labels stay the same and the artwork uses original path symbols.
- Settings keeps navigation in the desktop sidebar and removes the duplicate cards. Compact layouts keep links where there is no sidebar. Search settings to find preferences, including the new startup, default browser, language, font size and hardware acceleration controls.
- The menu adds New window (Ctrl+N) and a zoom row. Click the percentage to reset zoom. Web addresses have a tune button with an HTTPS lock or HTTP warning. New tabs keep the search icon.
- Tabs show a spinner while loading and a speaker for playing or muted audio. The speaker and close button have separate hit areas.
- Below 740 logical pixels the browsing toolbar keeps Home, the address and Menu at the top. Back, Forward, New tab, tab count and Menu occupy a 56-pixel bottom bar. Use the supplied surface rectangle for page layout to respect the inset.
- Run the Linux preview command above from the crate root to regenerate the 33 PNGs in `screenshots/`. The 26 original views are joined by HTTP, HTTPS, tab states, dark suggestions, startup, languages and accessibility previews.

### Upgrading a 0.4 host

The `host::Host` trait, existing `Window` calls and `Draw` operations are unchanged. Update complete struct literals with the new fields or use `..Default::default()`. Extend exhaustive matches for new requests and the `Startup`, `Languages` and `Accessibility` screens. Requests travel through `Action::Ask` and `Command::Request`.

- Set the existing `Page.loading` flag while navigating. Drive `Window::animation_tick(elapsed_ms)` with monotonic elapsed milliseconds while loading. It repaints and returns true while a tab is loading. Standalone hosts can call `Ui::animation_tick` and redraw. Send a final page update when loading stops.
- Set `Page.audible` for active audio and `Page.muted` for a muted tab. Apply `Request::SetMuted(id, muted)` to the specified tab, even in the background. Publish the complete snapshot with `Window::update(id, page)`.
- Handle `Request::NewWindow` and `Request::Fullscreen(id)` (F11) in the window manager. The existing `Request::Zoom(id, step)` uses -1 to decrease, 0 to reset and +1 to increase. Return the actual zoom through `Page.zoom_percent: u16`. A zero value displays 100%.
- On `Request::SiteSettings(id)`, open the host permissions bubble for the committed origin. The icon reflects the URL scheme only. Use the engine's verified connection state for certificate information and permission decisions.
- Apply preference requests in the host and republish the confirmed `Profile` using `Window::set_profile`. The demo simulates these changes in memory.

| Profile field | Request | Host behavior |
| --- | --- | --- |
| `restore_session: bool` | `RestoreSession(bool)` | Restore the previous session when true, otherwise open a new tab. |
| `default_browser: bool` | `MakeDefault` | Start the platform default-browser flow and recheck the OS result. |
| `language: String` | `SetLanguage(&'static str)` | Apply the chosen language. Empty selects the system default. |
| `font_size: u8` | `SetFontSize(u8)` | Set web content size in pixels. Zero selects 16 px. |
| `hardware_acceleration: bool` | `HardwareAcceleration(bool)` | Apply the renderer preference. |

## Changes in 0.4

- The desktop toolbar and tab strip remain available on internal screens. Switching tabs preserves the management screen and its committed filter. The address label for internal pages is local UI text. Do not route internal screens through a network loader.
- New tabs use a plain background by default. The landscape is available under Settings. The mobile menu has a shortcut row, and desktop Extensions has separate Details, Remove and enable controls.
- Hosts with exhaustive Action matches should add SubmitTyped. It chooses the literal address input independently of the highlighted local suggestion. Use Ui::system_back for a phone's system Back action. An explicit toolbar Back command targets navigation.
- The GTK example adds drop-to-reorder within the visible desktop tab strip and middle-click close. Arrow keys move focus through controls outside text fields. New desktop tabs opened through the host adapter focus the address field.
- The app is not connected to a browsing engine. The sample list of installed extensions is fictional. Private windows and tabs need a separate isolated session provided by your engine.

## Changes in 0.3

- The custom icon set in src/view/symbol.rs covers settings, the side rail, privacy controls and the main menu. Symbols reuse the existing path primitives.
- The new tab view uses a landscape header. Users can turn it off or change the theme in Settings. Pass the chosen ui.scenery, ui.dark and ui.bookmarks_bar values to your preferences service.
- Ctrl+F filters Settings, Extensions, History, Bookmarks and Downloads locally. Enter commits a filter, Escape cancels editing and the cross clears the filter. Lists of visits, bookmarks and downloads build draw operations only for the visible page. Text filtering still scans the snapshot. For very large profiles, do the initial query in your storage service.
- Tab and Shift+Tab move the focus ring. Enter activates the focused control. Use Window::focus_next and Window::activate_focus or the standalone Focus type. Reset focus after a pointer action. Use Ui::move_tab to reorder tabs. In the GTK sample try Ctrl+Shift+PageUp and Ctrl+Shift+PageDown.
- For a 0.2 host, update exhaustive Action matches for Filter, ClearFilter and Scenery. Check whether Ui::screen is active before forwarding keys to web content. Use the current Frame only and keep focus and page input isolated during overlays.

## Embed in your browser

Keep the Cargo name browser-ui for compatibility. If your application is next to the extracted crate, add this dependency.

```toml
[dependencies]
browser-ui = { path = "../mithu-ui" }
```

1. Implement browser_ui::host::Host. Use tests/flows.rs for a mock. Create host::Window::new(adapter,width,height) once per window. This sends Create(1) and Activate(1). IDs are scoped to a window. Send Widget input on your UI thread and queue engine callbacks to avoid reentrancy.
2. For every engine update call window.update(tab_id, page) with the complete Page snapshot, using the committed URL from your browser process. Reject stale navigation events in the engine. The UI ignores updates to closed IDs. Empty URLs and about:blank show the new tab page. Resolve navigation text in your own engine, including scheme checks, search provider and URL display policy.
3. Feed window.set_profile(profile) on startup and after changes. Use stable IDs within each collection. Record.detail holds a URL for bookmarks and history, or a status string for downloads. Limit the supplied history to a recent working set. The UI reads titles and metadata as untrusted text. Keep separate private session data and never persist it via the public profile.
4. Paint Draw operations in order. Use logical pixels after platform safe insets. Rect fields give left, top, width, height. Colors use RGB. Draw::Text specifies pixel size, bold, and horizontal centering. Shape, clip and ellipsize text within its bounds. Draw::Path uses absolute points and a stroke width of zero for a filled polygon. Composite Draw::Surface at the supplied position in the draw list. Clip page output there and keep chrome above it. Draw::Landscape draws the optional wallpaper. Cache its rendered image by logical size, pixel density and dark mode in a production renderer. The Linux example implements the reference painting routine.
5. Send window.resize and window.tap in logical units. Forward page taps to the web surface relative to its top left. Use native keyboard, clipboard, accessibility, focus and IME services. Use window.replace_text for full committed field values and committed_text for insertions. Dispatch Action::Pick(1) or Pick(-1) for arrows, Submit for Enter, Dismiss for Escape and Back for platform back on management screens. Translate platform accelerators using window.ui().shortcut before dispatch. For macOS map Command to Ctrl where appropriate. The built-in editor supports cursor movement, insertion, select-all and deletion at Unicode scalar boundaries. Production text selection and grapheme handling belong in the native adapter.
6. Alternatively drive Ui::frame, Frame::hit and Ui::dispatch directly as shown in examples/window.rs. Always hit-test the latest frame. The host owns persistent preferences and native windows. Use one Ui per profile window, including isolated private windows. Set ui.dark, ui.bookmarks_bar and ui.shortcuts as needed.

## Command contract

- Settings, History, Bookmarks and Downloads open built-in screens. Treat their legacy commands as refresh signals. Side navigation can switch without a signal, so supply the profile up front.
- Request::Enable, Pin, Uninstall, ChooseExtension and Launch go to your extension manager. Authenticate and validate packages and permissions in the host. The UI never executes packages. Republish authoritative data via set_profile after a successful change. Display host errors through your native notification layer. Up to three pinned extensions are shown.
- Request::ClearHistory, Forget, RemoveBookmark, OpenDownload, AskDownload, BlockThirdParty and SetProvider require profile services. Clearing history and removing an extension have confirmation screens. Command::Bookmark requires refreshing both Page.bookmarked and Profile.bookmarks.
- Private windows, print, zoom, find, site controls and actual webpage navigation require host implementations. The example leaves unsupported requests to the host. Mobile tab cards use site icons, not page snapshots. Suggestions use open tabs, bookmarks, history and shortcuts locally. Recently closed tabs store up to 20 URLs in memory without restoring the page session.
- Default layout switches at 740 logical pixels and skips rendering below 280 by 160. This crate has no Chrome runtime dependency. It provides a starting point for familiar browsing interactions. Native platform packaging, actual engine integration, device QA and advanced features such as native accessibility integration, extension sandboxing and sync are outside this package.

## Verification

The Linux library and Android ARM64 library were built, the GTK example compiled, and all 31 tests passed. The previews use Cairo and Pango in a headless environment. No physical-device or live desktop session was used.
