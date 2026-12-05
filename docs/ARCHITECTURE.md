# Architecture

The full build's page engine is Servo, embedded from `third_party/servo` (`components/servo`, commit `bad39019b`). Mithu Lite (`app/mithu-lite`) does not link that engine. It hosts one `wry` webview per tab and paints the same frame from `crates/ui`. The custom DOM, CSS, JavaScript, layout, and network crates have been removed; the sections below describe the current tree, not that earlier design.

Mithu is a small browser written in this repository. Chromium is the reference for how the pieces fit together. The checkouts used while writing this live outside the git tree, at `/home/ubuntu/scratch/`, and are not committed:

| Tree | Commit | Working tree |
| --- | --- | --- |
| `chromium/src` (`https://chromium.googlesource.com/chromium/src.git`, `--depth 1`) | `f1bd91298bf03f6f71ade7209b4f22e014889cb4` | 7.1 GB |
| `v8` (`https://chromium.googlesource.com/v8/v8.git`, `--depth 1`) | `85060e1e20544cf6909229fbfcd3d9610953c969` | 258 MB |
| `skia` (`https://skia.googlesource.com/skia.git`, `--depth 1`) | `6c39cf7f6730f7e4de69e04307df7b1cf8ab6900` | 296 MB |

A full Chromium `gclient sync` was not run. Dependencies that Chromium pulls in through `DEPS` (including the copy of V8 and Skia inside `third_party/`) are not populated in the Chromium checkout. V8 and Skia were cloned on their own so those trees are complete. Blink, `net/`, `content/`, and `chrome/browser/ui` are inside `chromium/src` and were present after the shallow clone.

## What we kept

The frame stays Mithu's. The page engine is Servo, through the `servo` crate in `third_party/servo` (`components/servo`). The custom DOM, HTML, CSS, JavaScript, layout, and network crates are gone. The window is `winit`. When the window can create a GL context, Servo paints the page into an offscreen framebuffer and Mithu blits that into the content rectangle, then draws the tab strip and toolbar (tiny-skia, resvg, fontdue) as one textured quad and swaps buffers. `MITHU_SOFTWARE=1`, or a machine where that context cannot be created, keeps the older path: Servo paints with OSMesa and the window copies the pixels into `softbuffer`.

Chromium draws its widgets with the Views toolkit (`chrome/browser/ui/views`) and draws web content with Skia through the compositor (`cc/`). Mithu does not take a widget toolkit for a frame that is a handful of rectangles and glyphs. The page is composited by Servo's WebRender into the window GL surface. The frame stays a CPU image uploaded only when it changes.

The frame's own edges are small: tiny-skia paths for shapes, resvg for the Lucide icons, and `mithu-text` (rustybuzz shaping, fontdue rasterizing) for frame glyphs. Page decoding, TLS, and media are Servo's; the shell only installs the `rustls` aws-lc crypto provider that Servo's TLS stack is built on, and no Mithu crate speaks TLS itself. The `image` crate is used by `app/mithu` only to read the window icon and encode `--screenshot` PNGs.

## Process model

Chromium's browser process owns the window, tabs, navigation, cookies, and the cache (`chrome/browser`, `content/browser`, `net/`). A renderer process owns the document, style, layout, paint, and JavaScript (`content/renderer`, `third_party/blink`, V8). `content/browser/renderer_host/render_frame_host_impl.cc` is the browser side of a frame. `content/renderer/render_frame_impl.cc` is the renderer side.

Mithu's Servo edition keeps Chromium's cut where Servo provides it: Servo runs multiprocess, with one content process per site (registrable domain) capped at four, and blank and internal pages stay in the window process. [PROCESS.md](PROCESS.md) is the detailed comparison, including the Servo patch that applies the policy. The Lite edition is one window process plus the OS webview's own processes. Network, cookies, and the cache live inside the engine in both editions.

`crates/shell/src/process.rs` still holds the `BrowserToRenderer` / `RendererToBrowser` message enums from the in-tree-engine design. The file is not declared as a module and nothing sends those messages; the boundary it describes belonged to the removed engine.

## How a page loads

Same order Chromium uses, with a much smaller implementation at each step:

1. The omnibox text becomes a URL or a search. A hostname without a scheme is HTTPS. Other text goes to the chosen search engine (DuckDuckGo by default).
2. The Servo edition hands the URL to the tab's Servo `WebView`, which fetches, parses, styles, scripts, lays out, and paints it with Servo's own network stack and SpiderMonkey. The Lite edition loads it in the tab's `wry` webview, and the OS engine does the same work.
3. Internal pages (`mithu://settings`, `mithu://newtab`, and the rest) are generated HTML from `crates/ui/src/pages.rs`. The Servo shell loads them into the webview like any page; Lite serves them through `wry`'s custom scheme. `mithu://do?...` URLs are the command channel back into the host (bookmarks, clear data, download actions).
4. The shell composites the page under the browser frame. A window GL context presents that on the GPU; otherwise `softbuffer` presents the software framebuffer.

## Chromium component map

| Chromium | Mithu | What exists now |
| --- | --- | --- |
| `chrome/browser/ui/views/frame/browser_view.cc` and `layout/browser_view_layout.cc` | `crates/ui` frame, host state in `crates/shell` / `app/mithu-lite` | `chrome::paint` rasterizes the whole frame (tab strip, toolbar, omnibox, bookmarks bar, menus, bubbles, find bar, status bubble) into a pixel buffer from a `chrome::State`; `chrome::hit` hit-tests the same geometry. Each host owns the state and feeds it. `browser_view_tabbed_layout_impl.cc` stacks toolbar then bookmark bar; Mithu does the same. |
| `chrome/browser/ui/views/toolbar/toolbar_view.cc` | toolbar in `crates/ui/src/chrome.rs` | Back, forward, reload/stop, home, extensions, downloads, profile, app menu. Icons are Lucide SVGs rasterized with resvg. |
| `chrome/browser/ui/views/location_bar/location_bar_view.cc` | omnibox in `crates/ui/src/chrome.rs` | Text entry with a painted selection and inline autocomplete, suggestions with titles and per-kind icons fed by the hosts from bookmarks and history, the security chip opening the page-info bubble, and the star opening the bookmark editor. |
| `chrome/browser/ui/views/bookmarks/bookmark_bar_view.cc` | bookmarks bar in `crates/ui/src/chrome.rs` | A chip per bookmark under the toolbar. Ctrl+B toggles the bar. |
| `chrome/browser/ui/color/chrome_color_id.h` | `Palette` in `crates/ui/src/chrome.rs` | GM3 tokens, light and dark: frame `#D3E3FD` / `#1F2020`, toolbar `#FFFFFF` / `#3C3C3C`, omnibox `#EDF2FA` / `#282828`, primary `#0B57D0` / `#A8C7FA`. Internal pages carry CSS variables for the same roles in `crates/ui/src/pages.rs`. |
| `chrome/browser/ui` new tab | `mithu://newtab` | A generated HTML page: the mark, a search pill for the chosen engine, and shortcut tiles. It is the only new-tab surface; every entry path in both editions loads it. Not Google's new tab page. |
| `content/browser` navigation | `Browser` in `crates/shell`, `Model` in `app/mithu-lite` | Per-tab history, back, forward, reload. Tabs are runtime-only: neither edition persists the tab list, so a restart does not restore it. |
| `net/url_request`, `net/http/http_cache.h`, `net/spdy`, `net/cookies/cookie_store.h`, `net/socket/ssl_client_socket.h` | the engine's network stack | No Mithu network stack. Servo's net (cookies, cache, TLS) in the full edition, the OS webview's in Lite. The one exception is a download a page starts in the Servo edition, which the shell fetches itself through `crates/ui/src/pages.rs` (ureq) so it can record progress. |
| `third_party/blink/renderer/core/html`, `core/dom`, `core/css`, `core/layout` | Servo | Tokenizer, tree builder, DOM, Stylo cascade, and layout are Servo's. |
| `cc/` compositor | Servo WebRender, `crates/composite` | The page is blitted from an offscreen framebuffer into the window. The browser frame is a CPU image drawn over it as one textured quad. |
| `v8/src` | SpiderMonkey, through Servo (`js_jit`) | DOM bindings, events, timers, `fetch`, modules. Lintel, the Rust port of V8, is the planned replacement (see [ENGINES.md](ENGINES.md)). |
| `chrome/browser/ui/views` widget tree | `winit` in both apps | One native window. Input is applied on the window thread. `softbuffer` is the fallback when there is no GL context. |

## Footprint

The design choices that keep the binary and the memory down:

- One window process owns the frame and the shell; Servo's content processes are capped at four (see [PROCESS.md](PROCESS.md)), and Lite adds only the OS webview's own processes. No network service process and no GPU process of Mithu's own.
- The browser frame is a CPU image, uploaded only when it changes. The page is Servo's WebRender, presented on the window GL context when one exists.
- No in-tree page engine: HTML, CSS, layout, network, and JavaScript are Servo's (SpiderMonkey), or the OS webview's in Lite. That is why Lite is about 5 MB and the Servo edition is not.
- Internal pages are generated HTML with no framework and no build step.

## Window

`app/mithu` creates the `winit` window, attaches Servo's window GL context when it can, and presents from that context. `Browser::render` still fills a CPU buffer for `--screenshot`, `--smoke-test`, and the `softbuffer` fallback. `cargo run -p mithu -- --screenshot out.png https://example.com/` renders without opening a window.
