//! Mithu Mini window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//!
//! The frame is the v0.5 browser chrome (`browser-ui`, painted by
//! [`mithu_ui::v05`]), the same UI the Servo build uses. Each tab
//! is a child [`wry::WebView`] on the OS engine (WebKitGTK on Linux, WebView2
//! on Windows, WKWebView on macOS). This package does not link Servo.
//!
//! wry 0.57 exposes back, forward, and reload. It has no stop method; Stop
//! calls `window.stop()` in the page.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mithu_text::FontBook;
use mithu_ui::chrome::{self, Hit, Popup, Secure, TabPaint};
use mithu_ui::parse_location;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};
use wry::dpi::{PhysicalPosition as WryPos, PhysicalSize as WrySize};
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

fn spawn_window(private: bool) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut command = std::process::Command::new(exe);
    if private {
        command.env("MITHU_PRIVATE", "1");
    }
    let _ = command.spawn();
}

fn app_icon() -> Option<winit::window::Icon> {
    let image = mithu_ui::brand::window_icon(true);
    winit::window::Icon::from_rgba(image.rgba, image.width, image.height).ok()
}

fn main() {
    #[cfg(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    ensure_gl_env();
    mithu_host::init("mithu-mini");
    let config = Config::from_args();
    #[cfg(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    init_gtk();
    let event_loop = match EventLoop::new() {
        Ok(loop_) => loop_,
        Err(error) => {
            mithu_host::report_fatal(&format!("could not create the event loop: {error}"))
        }
    };
    let mut app = App::new(config);
    #[cfg(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    run_with_glib(event_loop, &mut app);
    #[cfg(not(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    )))]
    if let Err(error) = event_loop.run_app(&mut app) {
        mithu_host::report_fatal(&format!("could not run the window: {error}"));
    }
}

/// One blocking wait for both winit and GTK/WebKit.
///
/// Before, the window woke every 16 ms to drain GTK, whether or not anything
/// had happened. Chromium on Linux runs its UI thread on
/// `base::MessagePumpGlib` (`base/message_loop/message_pump_glib.cc`): one
/// `poll()` over the glib sources plus Chromium's own wakeup fd. This does the
/// same: winit's event-loop fd is added to the default glib context, the loop
/// blocks in `g_main_context_iteration`, and winit is pumped whenever its fd
/// is readable or a GTK/WebKit source ran.
#[cfg(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn run_with_glib(mut event_loop: EventLoop<()>, app: &mut App) {
    use std::cell::Cell;
    use std::os::fd::AsRawFd;
    use std::rc::Rc;

    use gtk::glib;
    use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};

    GLIB_OWNS_LOOP.store(true, std::sync::atomic::Ordering::Relaxed);
    let context = glib::MainContext::default();
    let fd = event_loop.as_raw_fd();
    // The watch only wakes `iteration`; winit reads its own fd when pumped.
    // calloop's epoll fd stays readable until that pump, so a paint that
    // posts another expose makes `iteration(true)` return immediately. That
    // is fine when the frame is idle. It is not fine when every wake paints
    // again: Xvfb delivers the expose before the pump returns, the main
    // thread never leaves the redraw loop, and WebKit's sources do not run.
    let _watch = glib::source::unix_fd_add_local(fd, glib::IOCondition::IN, |_, _| {
        glib::ControlFlow::Continue
    });
    loop {
        // Idles queued by the previous dispatch (WebKit starting a load,
        // a custom-scheme response) need to run before and after winit.
        drain_glib(&context);
        if let PumpStatus::Exit(_) = event_loop.pump_app_events(Some(Duration::ZERO), app) {
            return;
        }
        drain_glib(&context);
        let fired = Rc::new(Cell::new(false));
        let timer = app.next_wake().map(|wait| {
            let fired = fired.clone();
            glib::timeout_add_local_once(wait, move || fired.set(true))
        });
        context.iteration(true);
        if let Some(timer) = timer {
            if !fired.get() {
                timer.remove();
            }
        }
    }
}

/// Dispatch sources that are already ready. The winit fd watch stays ready
/// until winit is pumped, so this cannot loop until `pending` is false.
#[cfg(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn drain_glib(context: &gtk::glib::MainContext) {
    for _ in 0..32 {
        if !context.pending() {
            break;
        }
        context.iteration(false);
    }
}

/// GTK and winit share the process-wide Xlib `Display`. On a plain Xvfb,
/// GTK's GL probe leaves `GLXBadWindow` on that connection and winit reports
/// it as a failed `create_window`. `std::env::set_var` is unsafe, so start
/// one child with the variables set and exit with its status.
#[cfg(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn ensure_gl_env() {
    if std::env::var_os("MITHU_GL_READY").is_some() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut command = std::process::Command::new(exe);
    command.args(std::env::args_os().skip(1));
    command.env("MITHU_GL_READY", "1");
    if std::env::var_os("GDK_GL").is_none() {
        // Mini paints with softbuffer, not a GTK GL context.
        command.env("GDK_GL", "disable");
    }
    if !display_has_glx() {
        if std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none() {
            command.env("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
        }
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            command.env("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }
    let code = match command.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            eprintln!("mithu-mini: could not apply the display settings: {error}");
            1
        }
    };
    std::process::exit(code);
}

#[cfg(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn init_gtk() {
    use gtk::prelude::DisplayExtManual;
    if gtk::init().is_err() {
        eprintln!("mithu-mini: GTK failed to start");
        std::process::exit(1);
    }
    if gtk::gdk::Display::default().is_some_and(|display| display.backend().is_wayland()) {
        eprintln!("mithu-mini: the frame shares an X11 window with WebKit. Set GDK_BACKEND=x11.");
        std::process::exit(1);
    }
}

/// `true` when the display advertises GLX, or when we could not ask.
/// A definite "no" is the plain Xvfb case: WebKit must not open a GLX window.
#[cfg(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn display_has_glx() -> bool {
    let Ok(display) = std::env::var("DISPLAY") else {
        return true;
    };
    let Some(number) = x11_display_number(&display) else {
        return true;
    };
    let Ok(mut stream) = std::os::unix::net::UnixStream::connect(format!("/tmp/.X11-unix/X{number}")) else {
        return true;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
    match x11_glx_present(&mut stream, x11_cookie(number).as_deref()) {
        Some(present) => present,
        None => true,
    }
}

fn x11_display_number(display: &str) -> Option<u16> {
    let rest = display.trim().rsplit(':').next()?;
    let number = rest.split(['.', ' ']).next()?.trim();
    if number.is_empty() {
        return None;
    }
    number.parse().ok()
}

fn x11_cookie(display_number: u16) -> Option<Vec<u8>> {
    let path = std::env::var_os("XAUTHORITY").map(PathBuf::from).or_else(|| {
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join(".Xauthority"))
    })?;
    let bytes = std::fs::read(&path).ok()?;
    find_mit_cookie(&bytes, &display_number.to_string())
}

fn find_mit_cookie(bytes: &[u8], number: &str) -> Option<Vec<u8>> {
    let mut index = 0;
    let mut fallback = None;
    while index + 4 <= bytes.len() {
        index += 2; // address family
        let _address = take_counted(bytes, &mut index)?;
        let display_number = take_counted(bytes, &mut index)?;
        let name = take_counted(bytes, &mut index)?;
        let data = take_counted(bytes, &mut index)?;
        if name != b"MIT-MAGIC-COOKIE-1" {
            continue;
        }
        if display_number == number.as_bytes() {
            return Some(data.to_vec());
        }
        if display_number.is_empty() {
            fallback = Some(data.to_vec());
        }
    }
    fallback
}

fn take_counted<'a>(bytes: &'a [u8], index: &mut usize) -> Option<&'a [u8]> {
    if *index + 2 > bytes.len() {
        return None;
    }
    let len = u16::from_be_bytes([bytes[*index], bytes[*index + 1]]) as usize;
    *index += 2;
    let end = index.checked_add(len)?;
    if end > bytes.len() {
        return None;
    }
    let slice = &bytes[*index..end];
    *index = end;
    Some(slice)
}

#[cfg(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn x11_glx_present(stream: &mut std::os::unix::net::UnixStream, cookie: Option<&[u8]>) -> Option<bool> {
    use std::io::{Read, Write};
    let name: &[u8] = if cookie.is_some() { b"MIT-MAGIC-COOKIE-1" } else { b"" };
    let data = cookie.unwrap_or(b"");
    let mut request = Vec::new();
    request.push(b'l');
    request.push(0);
    request.extend_from_slice(&11u16.to_le_bytes());
    request.extend_from_slice(&0u16.to_le_bytes());
    request.extend_from_slice(&(name.len() as u16).to_le_bytes());
    request.extend_from_slice(&(data.len() as u16).to_le_bytes());
    request.extend_from_slice(&0u16.to_le_bytes());
    request.extend_from_slice(name);
    request.extend(std::iter::repeat(0).take((4 - name.len() % 4) % 4));
    request.extend_from_slice(data);
    request.extend(std::iter::repeat(0).take((4 - data.len() % 4) % 4));
    stream.write_all(&request).ok()?;
    let mut prefix = [0u8; 8];
    stream.read_exact(&mut prefix).ok()?;
    if prefix[0] != 1 {
        return None;
    }
    let extra = u16::from_le_bytes([prefix[6], prefix[7]]) as usize * 4;
    let mut skip = vec![0u8; extra];
    stream.read_exact(&mut skip).ok()?;
    let ext = b"GLX";
    let words = 2 + (ext.len() + (4 - ext.len() % 4) % 4) / 4;
    let mut query = Vec::new();
    query.push(98);
    query.push(0);
    query.extend_from_slice(&(words as u16).to_le_bytes());
    query.extend_from_slice(&(ext.len() as u16).to_le_bytes());
    query.extend_from_slice(&0u16.to_le_bytes());
    query.extend_from_slice(ext);
    query.extend(std::iter::repeat(0).take((4 - ext.len() % 4) % 4));
    stream.write_all(&query).ok()?;
    let mut reply = [0u8; 32];
    stream.read_exact(&mut reply).ok()?;
    if reply[0] != 1 {
        return None;
    }
    Some(reply[8] != 0)
}

fn fail_startup(message: &str) -> ! {
    eprintln!("mithu-mini: {message}");
    std::process::exit(1);
}

/// Set while [`run_with_glib`] owns the loop. GTK is then drained by the
/// outer glib iteration; `gtk::events_pending()` would also count winit's fd
/// watch, which stays readable until winit runs, and never return false.
static GLIB_OWNS_LOOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn pump_host() {
    if GLIB_OWNS_LOOP.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    #[cfg(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    while gtk::events_pending() {
        gtk::main_iteration_do(false);
    }
}

struct Config {
    url: Option<String>,
    /// Further positional URLs, each opened in its own tab (Chrome's
    /// command line does the same).
    extra: Vec<String>,
    screenshot: Option<PathBuf>,
    hold: Option<Duration>,
    width: f32,
    height: f32,
}

impl Config {
    fn from_args() -> Self {
        let mut args = std::env::args().skip(1);
        let mut screenshot = None;
        let mut hold = None;
        let mut url = None;
        let mut extra = Vec::new();
        let mut sized = false;
        let mut size = None;
        while let Some(arg) = args.next() {
            if let Some(value) = arg.strip_prefix("--window-size=") {
                size = parse_size(value);
                continue;
            }
            if url.is_some() {
                extra.push(arg);
                continue;
            }
            if arg == "--version" || arg == "-V" {
                println!("mithu-mini {}", env!("MITHU_VERSION"));
                std::process::exit(0);
            }
            if arg == "--screenshot" {
                screenshot = Some(PathBuf::from(
                    args.next().unwrap_or_else(|| "mithu-mini.png".into()),
                ));
                sized = true;
                url = args.next();
                break;
            }
            if arg == "--hold" {
                let seconds = args
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(8);
                hold = Some(Duration::from_secs(seconds));
                sized = true;
                url = args.next();
                break;
            }
            url = Some(arg);
        }
        let (width, height) = size.unwrap_or((if sized { 1280.0 } else { 1200.0 }, 800.0));
        Self {
            url,
            extra,
            screenshot,
            hold,
            width,
            height,
        }
    }
}

struct TabInfo {
    id: u64,
    /// `MITHU_BENCH` printed this tab's first finished load.
    bench_reported: bool,
    /// A load finished at least once (discard eligibility).
    loaded: bool,
    /// When this tab was last the focused tab (discard order).
    last_active: Instant,
    /// Set while discarded: the URL to load when the tab is selected again.
    discarded: Option<String>,
    title: String,
    url: String,
    loading: bool,
    can_back: bool,
    can_forward: bool,
    group: u8,
    group_name: String,
    collapsed: bool,
    /// Pinned tabs render compact in the strip's pinned region and
    /// are kept as a prefix of the tab order.
    pinned: bool,
    /// Page icon in straight RGBA. Internal pages use their own icon.
    favicon: Option<(u32, u32, Vec<u8>)>,
}

struct Model {
    tabs: Vec<TabInfo>,
    active: usize,
    omnibox: String,
    omnibox_focused: bool,
    cursor: usize,
    select_all: bool,
    bookmarks: Vec<(String, String)>,
    bookmarks_open: bool,
    visits: Vec<String>,
    downloads: Vec<String>,
    pointer: (f32, f32),
    pressed: bool,
    link_status: String,
    menu: Option<Popup>,
    menu_name: String,
    submenu: Option<mithu_ui::menus::MenuId>,
    quit: bool,
    tab_search: bool,
    /// Tab-search panel filter text and selection (frame state).
    tab_search_query: String,
    tab_search_sel: Option<usize>,
    /// Tab-strip scroll offset (DIP) while the strip overflows.
    tab_scroll: f32,
    /// The tab the open context menu was summoned on, if any.
    menu_tab: Option<usize>,
    extensions: bool,
    profile: bool,
    page_info: bool,
    downloads_open: bool,
    bookmark_editor: Option<chrome::BookmarkEditor>,
    clear_data: Option<chrome::ClearData>,
    /// Deadline for the transient zoom bubble; `about_to_wait` drops
    /// it (with a generation bump) once it passes.
    zoom_until: Option<Instant>,
    /// Recently closed tabs as (URL, title), most recent last, for
    /// Ctrl+Shift+T and the tab menu's Reopen row. The Servo shell
    /// keeps the same record (URLs only, uncapped); the title rides
    /// along for a future recently-closed list.
    closed_tabs: Vec<(String, String)>,
    /// When the currently open popup began its entrance slide, and
    /// the signature of the open-popup set it was computed from;
    /// `about_to_wait` maintains both (see `popup_signature`).
    popup_since: Option<Instant>,
    popup_sig: u64,
    /// Potential or in-progress tab drag, mirrored into the frame state.
    tab_drag: Option<chrome::TabDrag>,
    /// Find result as (current, total): the total is counted in the page
    /// and reported over IPC; the current index is tracked by the host as
    /// it steps through the matches.
    find_count: (u32, u32),
    /// Element info from the page's last context-menu event, reported by
    /// the initialization script: the clicked link and image URLs.
    context_link: String,
    context_image: String,
    /// A context-menu event waiting for the app loop: the pointer in
    /// webview coordinates (physical pixels) and the reported info.
    context_event: Option<(f32, f32, String, String)>,
    suggestion: Option<usize>,
    find_open: bool,
    find_query: String,
    find_focused: bool,
    next_id: u64,
    pending_tabs: Vec<String>,
    load_started: Option<Instant>,
    load_ms: Option<u128>,
    settled: bool,
    navigate: Option<String>,
    prefs: mithu_ui::pages::Prefs,
    group_editor: bool,
    window_name: String,
    /// Bumped whenever a WebKit callback changes the model, so the frame is
    /// repainted once per change instead of on a timer.
    generation: u64,
}

impl Model {
    fn new() -> Self {
        let prefs = mithu_ui::pages::load(&mithu_ui::pages::path());
        mithu_ui::pages::set_edition("Mithu Mini");
        mithu_ui::pages::sync_runtime(&prefs);
        let bookmarks = prefs
            .bookmarks
            .iter()
            .map(|mark| (mark.title.clone(), mark.url.clone()))
            .collect();
        let bookmarks_open = prefs.show_bookmarks;
        Self {
            tabs: Vec::new(),
            active: 0,
            omnibox: "about:newtab".into(),
            omnibox_focused: false,
            cursor: 0,
            select_all: false,
            bookmarks,
            bookmarks_open,
            visits: Vec::new(),
            downloads: Vec::new(),
            pointer: (-1.0, -1.0),
            pressed: false,
            link_status: String::new(),
            menu: None,
            menu_name: "app".into(),
            submenu: None,
            quit: false,
            tab_search: false,
            tab_search_query: String::new(),
            tab_search_sel: None,
            tab_scroll: 0.0,
            menu_tab: None,
            extensions: false,
            profile: false,
            page_info: false,
            downloads_open: false,
            bookmark_editor: None,
            clear_data: None,
            zoom_until: None,
            closed_tabs: Vec::new(),
            popup_since: None,
            popup_sig: 0,
            tab_drag: None,
            find_count: (0, 0),
            context_link: String::new(),
            context_image: String::new(),
            context_event: None,
            suggestion: None,
            find_open: false,
            find_query: String::new(),
            find_focused: false,
            next_id: 1,
            pending_tabs: Vec::new(),
            load_started: None,
            load_ms: None,
            settled: false,
            navigate: None,
            prefs,
            group_editor: false,
            window_name: String::new(),
            generation: 0,
        }
    }

    fn active(&self) -> Option<&TabInfo> {
        self.tabs.get(self.active)
    }

    fn active_mut(&mut self) -> Option<&mut TabInfo> {
        self.tabs.get_mut(self.active)
    }

    fn tab_mut(&mut self, id: u64) -> Option<&mut TabInfo> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    fn suggestion_list(&self) -> Vec<chrome::Suggestion> {
        mithu_ui::frame::suggestion_list(
            &self.omnibox,
            self.omnibox_focused,
            self.bookmarks
                .iter()
                .map(|(title, url)| (title.as_str(), url.as_str())),
            &self.prefs.history,
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Placement {
    show: bool,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}

struct Tab {
    id: u64,
    webview: WebView,
    /// Last bounds and visibility sent to the webview. Repeating them on
    /// every paint moves the X window again, and under Xvfb that expose
    /// comes back before the pump returns.
    placed: Option<Placement>,
}

/// System memory pressure for tab discarding (see `mithu_ui::memory`).
struct Memory(mithu_ui::memory::Monitor);

struct App {
    config: Config,
    shared: Arc<Mutex<Model>>,
    window: Option<Arc<Window>>,
    surface_context: Option<softbuffer::Context<Arc<Window>>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    web_context: WebContext,
    tabs: Vec<Tab>,
    fonts: FontBook,
    modifiers: ModifiersState,
    started: Instant,
    reported: bool,
    reported_at: Option<Instant>,
    captured: bool,
    rss_mark: Instant,
    scale: f32,
    painted_generation: u64,
    memory: Memory,
    /// Chrome hit target under the pointer at the last paint.
    hover: Hit,
    /// v0.5 chrome state (screens, menu, address editing).
    ui: mithu_ui::browser_ui::Ui,
    ui_frame: mithu_ui::browser_ui::Frame,
    /// Window title last sent to the OS.
    caption: String,
    /// The `mithu://` scheme is registered on the shared web context once.
    mithu_scheme: bool,
}

impl App {
    fn new(config: Config) -> Self {
        let mut model = Model::new();
        if config.url.is_some() {
            model.settled = false;
        }
        Self {
            config,
            shared: Arc::new(Mutex::new(model)),
            window: None,
            surface_context: None,
            surface: None,
            web_context: WebContext::new(Some(profile_dir())),
            tabs: Vec::new(),
            fonts: FontBook::load(),
            modifiers: ModifiersState::default(),
            started: Instant::now(),
            reported: false,
            reported_at: None,
            captured: false,
            rss_mark: Instant::now(),
            scale: 1.0,
            painted_generation: 0,
            memory: Memory(mithu_ui::memory::Monitor::new()),
            hover: Hit::None,
            ui: mithu_ui::browser_ui::Ui::default(),
            ui_frame: mithu_ui::browser_ui::Frame::default(),
            caption: String::new(),
            mithu_scheme: false,
        }
    }

    fn model(&self) -> std::sync::MutexGuard<'_, Model> {
        self.shared
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn open_tab(&mut self, url: &str, show_ntp: bool) {
        let id = {
            let mut model = self.model();
            let id = model.next_id;
            model.next_id += 1;
            model.tabs.push(TabInfo {
                id,
                bench_reported: false,
                loaded: false,
                last_active: Instant::now(),
                discarded: None,
                title: "New Tab".into(),
                url: if show_ntp {
                    "about:newtab".into()
                } else {
                    url.to_string()
                },
                loading: !show_ntp && !url.is_empty(),
                can_back: false,
                can_forward: false,
                group: 0,
                group_name: String::new(),
                collapsed: false,
                pinned: false,
                favicon: None,
            });
            model.active = model.tabs.len() - 1;
            model.omnibox = if show_ntp {
                "about:newtab".into()
            } else {
                url.to_string()
            };
            model.omnibox_focused = false;
            model.menu = None;
            model.tab_search = false;
            id
        };
        let Some(window) = self.window.clone() else {
            return;
        };
        let webview = match self.build_webview(&window, id) {
            Ok(webview) => webview,
            Err(error) => {
                eprintln!("mithu-mini: could not open a webview: {error}");
                return;
            }
        };
        self.tabs.push(Tab {
            id,
            webview,
            placed: None,
        });
        self.apply_bounds();
        if show_ntp {
            self.load_in_active("mithu://newtab");
        } else if !url.is_empty() {
            self.load_in_active(url);
        }
        self.request_redraw();
    }

    fn install_mithu_scheme(&self) -> bool {
        // Linux registers the scheme on the shared WebContext. Asking for
        // it again makes wry fail the webview. Windows and macOS attach
        // the handler to each webview.
        #[cfg(any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        ))]
        {
            return !self.mithu_scheme;
        }
        #[cfg(not(any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        )))]
        {
            true
        }
    }

    fn build_webview(&mut self, window: &Window, id: u64) -> wry::Result<WebView> {
        let install_scheme = self.install_mithu_scheme();
        let shared = self.shared.clone();
        let bounds = self.content_rect();
        let mut builder = WebViewBuilder::new_with_web_context(&mut self.web_context)
            .with_devtools(true)
            .with_bounds(bounds)
            .with_visible(false)
            // A fresh webview paints its default background until the first
            // document commits; on Windows that default is near-black, so a
            // slow or failed internal-page load looked like a black page.
            .with_background_color((255, 255, 255, 255))
            .with_focused(false)
            .with_initialization_script(INIT_SCRIPT)
            .with_ipc_handler({
                let shared = shared.clone();
                move |request| on_ipc(&shared, id, request.body())
            })
            .with_document_title_changed_handler({
                let shared = shared.clone();
                move |title| {
                    let mut model = lock(&shared);
                    if let Some(tab) = model.tab_mut(id) {
                        if !title.trim().is_empty() {
                            tab.title = title;
                            if is_internal_page(&tab.url) {
                                tab.favicon = page_favicon(&tab.url, &tab.title);
                            }
                        }
                    }
                }
            })
            .with_on_page_load_handler({
                let shared = shared.clone();
                move |event, url| on_load(&shared, id, event, &url)
            })
            .with_navigation_handler({
                let shared = shared.clone();
                move |url| {
                    let mut model = lock(&shared);
                    // `mithu://` documents are served by the custom scheme.
                    // `mithu://do` is a settings command, and `about:` pages
                    // are rewritten to the same documents.
                    if is_page_command(&url) || (url.starts_with("about:") && url != "about:blank")
                    {
                        model.navigate = Some(url);
                        return false;
                    }
                    // A raw `mithu://` link inside a page cannot navigate
                    // on Windows: WebView2 only knows the scheme through
                    // wry's `http://mithu.<page>` workaround, which
                    // `load_url` does not apply. Route it through the
                    // frame so it loads the workaround form instead.
                    // Only where the scheme cannot navigate natively:
                    // intercepting it on Linux would cancel our own
                    // load_url and loop through the frame forever.
                    #[cfg(any(target_os = "windows", target_os = "android"))]
                    if url.starts_with("mithu://") {
                        model.navigate = Some(url);
                        return false;
                    }
                    // Our own workaround load: let it through without
                    // replacing the tab's `mithu://` URL.
                    if url.starts_with("http://mithu.") || url.starts_with("https://mithu.") {
                        return true;
                    }
                    if let Some(tab) = model.tab_mut(id) {
                        if url.starts_with("http://") || url.starts_with("https://") {
                            tab.url = url;
                            tab.loading = true;
                            tab.favicon = None;
                        }
                    }
                    true
                }
            })
            .with_new_window_req_handler({
                let shared = shared.clone();
                move |url, _features| {
                    lock(&shared).pending_tabs.push(url);
                    wry::NewWindowResponse::Deny
                }
            })
            .with_download_started_handler({
                let shared = shared.clone();
                move |url, path| {
                    // An unknown `mithu://` URL used to be handed to the download
                    // machinery and never finished. Internal pages are not files.
                    if url.starts_with("mithu:") || url.starts_with("about:") {
                        return false;
                    }
                    let name = suggested_name(&url, path);
                    let prefs = mithu_ui::pages::load(&mithu_ui::pages::path());
                    if prefs.download_dir.is_empty() {
                        *path = unique_download(&name);
                    } else {
                        let dir = PathBuf::from(&prefs.download_dir);
                        let _ = std::fs::create_dir_all(&dir);
                        *path = dir.join(name);
                    }
                    // Record the start so the downloads bubble can
                    // show the transfer. Wry reports no progress
                    // events, so the row stays indeterminate until
                    // the completion handler lands the final size.
                    let shown = path.display().to_string();
                    let mut model = lock(&shared);
                    model.prefs.note_download(&url, &shown, "progressing");
                    mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
                    model.generation += 1;
                    true
                }
            })
            .with_download_completed_handler({
                let shared = shared.clone();
                move |_url, path, success| {
                    let mut model = lock(&shared);
                    if success {
                        if let Some(path) = path {
                            let shown = path.display().to_string();
                            let size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
                            model.downloads.push(shown.clone());
                            model.prefs.note_download(&_url, &shown, "done");
                            model.prefs.note_download_progress(&_url, size, Some(size));
                            mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
                            model.generation += 1;
                        }
                    } else {
                        // A failed download used to leave no trace.
                        model.prefs.note_download(&_url, "", "error");
                        mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
                        model.generation += 1;
                    }
                }
            });
        if install_scheme {
            let shared = shared.clone();
            builder = builder.with_custom_protocol("mithu".into(), move |_id, request| {
                mithu_scheme_response(&shared, request)
            });
            self.mithu_scheme = true;
        }
        builder.build_as_child(window)
    }

    fn content_rect(&self) -> Rect {
        let model = self.model();
        let top = chrome_top(chrome::bookmarks_bar_visible(model.bookmarks_open, !model.bookmarks.is_empty()), self.scale);
        Rect {
            position: WryPos::new(0, top as i32).into(),
            size: WrySize::new(
                self.config.width.max(1.0) as u32,
                (self.config.height - top).max(1.0) as u32,
            )
            .into(),
        }
    }

    fn apply_bounds(&mut self) {
        self.sync_ui();
        let active = self.model().active().map(|tab| tab.id);
        let scale = if self.scale > 0.0 { self.scale } else { 1.0 };
        let page = self.ui_frame.page;
        let (x, y, w, h) = match page {
            Some(r) => (
                (r.0 * scale) as i32,
                (r.1 * scale) as i32,
                (r.2 * scale).max(1.0) as u32,
                (r.3 * scale).max(1.0) as u32,
            ),
            // Internal v0.5 screen: no web surface, hide the webview.
            None => (0, self.config.height as i32, 1, 1),
        };
        let bounds = Rect {
            position: WryPos::new(x, y).into(),
            size: WrySize::new(w, h).into(),
        };
        for tab in &mut self.tabs {
            let show = Some(tab.id) == active;
            let next = Placement { show, x, y, w, h };
            if tab.placed == Some(next) {
                continue;
            }
            if show {
                let _ = tab.webview.set_visible(true);
                let _ = tab.webview.set_bounds(bounds);
            } else {
                let _ = tab.webview.set_visible(false);
            }
            tab.placed = Some(next);
        }
        self.restore_discarded_active();
    }

    /// Reload a discarded tab once it is the focused tab again.
    fn restore_discarded_active(&mut self) {
        let url = {
            let mut model = self.model();
            let Some(tab) = model.active_mut() else {
                return;
            };
            tab.last_active = Instant::now();
            let Some(url) = tab.discarded.take() else {
                return;
            };
            tab.loading = true;
            url
        };
        if let Some(webview) = self.active_webview() {
            let _ = webview.load_url(&url);
        }
    }

    /// Chromium-style tab discarding under memory pressure: replace one
    /// background tab's webview (and with it the WebKit web process that
    /// rendered it) by an empty one, keeping its title and URL in the strip.
    fn relieve_memory_pressure(&mut self) {
        if !self.model().prefs.memory_saver {
            return;
        }
        let now = Instant::now();
        let (candidates, urls) = {
            let mut model = self.model();
            if model.tabs.len() < 2 {
                return;
            }
            let active = model.active;
            if let Some(tab) = model.active_mut() {
                tab.last_active = now;
            }
            let candidates: Vec<mithu_ui::memory::Candidate> = model
                .tabs
                .iter()
                .enumerate()
                .map(|(index, tab)| mithu_ui::memory::Candidate {
                    active: index == active,
                    discarded: tab.discarded.is_some(),
                    loaded: tab.loaded && tab.url.starts_with("http"),
                    last_active: tab.last_active,
                })
                .collect();
            let urls: Vec<(u64, String)> = model
                .tabs
                .iter()
                .map(|tab| (tab.id, tab.url.clone()))
                .collect();
            (candidates, urls)
        };
        let Some(level) = self.memory.0.poll(now) else {
            return;
        };
        let Some(index) = mithu_ui::memory::pick_discard(&candidates, level, now) else {
            return;
        };
        let (id, url) = urls[index].clone();
        let Some(window) = self.window.clone() else {
            return;
        };
        let Ok(fresh) = self.build_webview(&window, id) else {
            return;
        };
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            let old = std::mem::replace(&mut tab.webview, fresh);
            tab.placed = None;
            drop(old);
        }
        if let Some(tab) = self.model().tab_mut(id) {
            tab.discarded = Some(url.clone());
        }
        if mithu_host::bench_enabled() {
            eprintln!("mithu-mini: discarded tab {index} ({url}) under {level:?} memory pressure");
        }
    }

    fn active_webview(&self) -> Option<&WebView> {
        let id = self.model().active().map(|tab| tab.id)?;
        self.tabs
            .iter()
            .find(|tab| tab.id == id)
            .map(|tab| &tab.webview)
    }

    fn load_in_active(&mut self, input: &str) {
        let trimmed = input.trim();
        if is_page_command(trimmed) {
            self.run_page_command(trimmed);
            return;
        }
        let prefs = self.model().prefs.clone();
        {
            let model = self.model();
            let rows = model
                .tabs
                .iter()
                .map(|tab| (tab.title.clone(), tab.url.clone(), tab.group))
                .collect();
            mithu_ui::pages::set_tasks(rows);
        }
        if let Some(document) = mithu_ui::pages::open(trimmed, &prefs, env!("MITHU_VERSION")) {
            {
                let mut model = self.model();
                model.omnibox = document.url.clone();
                model.omnibox_focused = false;
                // Wait for the scheme load to finish. Marking it done here
                // made `--screenshot` capture a blank document, and a
                // `load_html` commit then replaced the omnibox with
                // `about:blank`, which the frame draws as empty.
                model.settled = false;
                model.load_ms = None;
                model.load_started = Some(Instant::now());
                if let Some(tab) = model.active_mut() {
                    tab.url = document.url.clone();
                    tab.title = document.title.clone();
                    tab.loading = true;
                    tab.favicon = page_favicon(&document.url, &document.title);
                }
            }
            self.apply_bounds();
            if let Some(webview) = self.active_webview() {
                if let Err(error) = webview.load_url(&webview_load_url(&document.url)) {
                    eprintln!("mithu-mini: navigation failed: {error}");
                }
            }
            self.request_redraw();
            return;
        }
        let url = parse_location(input);
        let spec = url.to_string();
        {
            let mut model = self.model();
            model.omnibox = spec.clone();
            model.omnibox_focused = false;
            model.settled = false;
            model.load_ms = None;
            model.load_started = Some(Instant::now());
            model.link_status.clear();
            if let Some(tab) = model.active_mut() {
                tab.url = spec.clone();
                tab.loading = true;
                tab.favicon = None;
            }
        }
        self.apply_bounds();
        if let Some(webview) = self.active_webview() {
            if let Err(error) = webview.load_url(&spec) {
                eprintln!("mithu-mini: navigation failed: {error}");
            }
            let _ = webview.focus();
        }
        self.request_redraw();
    }

    fn run_page_command(&mut self, spec: &str) {
        let mut prefs = self.model().prefs.clone();
        let Some(command) = mithu_ui::pages::command(spec, &mut prefs) else {
            return;
        };
        mithu_ui::pages::save(&mithu_ui::pages::path(), &prefs);
        mithu_ui::pages::sync_runtime(&prefs);
        {
            let mut model = self.model();
            model.prefs = prefs.clone();
            model.bookmarks_open = prefs.show_bookmarks;
            model.bookmarks = prefs
                .bookmarks
                .iter()
                .map(|mark| (mark.title.clone(), mark.url.clone()))
                .collect();
        }
        if let Some(path) = command.open_path.as_deref() {
            mithu_ui::frame::reveal_path(path, false);
        }
        if let Some(path) = command.reveal_path.as_deref() {
            mithu_ui::frame::reveal_path(path, true);
        }
        if let Some(webview) = self.active_webview() {
            let _ = webview.zoom(prefs.zoom as f64);
        }
        self.load_in_active(&command.redirect);
    }

    fn sync_history_flags(&self) {
        let Some(webview) = self.active_webview() else {
            return;
        };
        let back = webview.can_go_back().unwrap_or(false);
        let forward = webview.can_go_forward().unwrap_or(false);
        let mut model = self.model();
        if let Some(tab) = model.active_mut() {
            tab.can_back = back;
            tab.can_forward = forward;
        }
    }

    fn go_back(&mut self) {
        if let Some(webview) = self.active_webview() {
            let _ = webview.go_back();
        }
    }

    fn go_forward(&mut self) {
        if let Some(webview) = self.active_webview() {
            let _ = webview.go_forward();
        }
    }

    fn reload_or_stop(&mut self) {
        let loading = self.model().active().is_some_and(|tab| tab.loading);
        let Some(webview) = self.active_webview() else {
            return;
        };
        if loading {
            // wry has go_back, go_forward, and reload, and no stop method.
            let _ = webview.evaluate_script("window.stop()");
            self.model().active_mut().map(|tab| tab.loading = false);
        } else {
            let _ = webview.reload();
        }
    }

    fn toggle_fullscreen(&mut self) {
        if let Some(window) = &self.window {
            let next = if window.fullscreen().is_some() {
                None
            } else {
                Some(winit::window::Fullscreen::Borderless(None))
            };
            window.set_fullscreen(next);
        }
    }

    /// Button-aware click. A primary press dispatches like
    /// [`Self::click`] and additionally begins a potential tab drag when
    /// it lands on a tab. A middle press follows the frame's
    /// middle-button semantics: on a tab it closes the tab through the
    /// usual close path, anywhere else in the frame it is swallowed.
    /// Secondary presses open the context menu and never reach here.
    fn click_button(&mut self, x: f32, y: f32, button: chrome::PointerButton) {
        match button {
            chrome::PointerButton::Middle => {
                let hit = {
                    let model = self.model();
                    chrome::hit_with_button(&self.paint_state(&model), x, y, button)
                };
                if let Hit::CloseTab(index) = hit {
                    self.close_index(index);
                }
            }
            chrome::PointerButton::Secondary => {}
            chrome::PointerButton::Primary => {
                let drag = {
                    let model = self.model();
                    let state = self.paint_state(&model);
                    match chrome::hit(&state, x, y) {
                        Hit::Tab(index) => chrome::TabDrag::begin(&state, index, x),
                        _ => None,
                    }
                };
                self.model().tab_drag = drag;
                self.click(x, y);
            }
        }
        self.request_redraw();
    }

    /// End a tab drag on release: apply the reorder, if any, to the tab
    /// list and keep the active marker on the tab it was on. A press that
    /// became a drag never also fires the tab's close button (a drag only
    /// begins on the tab body, not on its close target).
    fn finish_tab_drag(&mut self) {
        let Some(drag) = self.model().tab_drag.take() else {
            return;
        };
        if !drag.active {
            return;
        }
        let pair = {
            let model = self.model();
            let state = self.paint_state(&model);
            drag.finish(&state)
        };
        let Some((from, to)) = pair else {
            return;
        };
        {
            let mut model = self.model();
            if from >= model.tabs.len() || to >= model.tabs.len() {
                return;
            }
            let tab = model.tabs.remove(from);
            model.tabs.insert(to, tab);
            model.active = if model.active == from {
                to
            } else if from < model.active && model.active <= to {
                model.active - 1
            } else if to <= model.active && model.active < from {
                model.active + 1
            } else {
                model.active
            };
            let url = model.tabs[model.active].url.clone();
            model.omnibox = url;
        }
        self.apply_bounds();
        self.request_redraw();
    }

    fn click(&mut self, x: f32, y: f32) {
        self.sync_ui();
        let scale = if self.scale > 0.0 { self.scale } else { 1.0 };
        if let Some(kind) = mithu_ui::v05::caption_hit(x / scale, y / scale, self.config.width / scale) {
            if let Some(window) = &self.window {
                match kind {
                    "min" => { let _ = window.set_minimized(true); }
                    "max" => window.set_maximized(!window.is_maximized()),
                    _ => std::process::exit(0),
                }
            }
            return;
        }
        if y / scale < 46.0 && self.ui_frame.hit(x / scale, y / scale).is_none() {
            if let Some(window) = &self.window {
                let _ = window.drag_window();
            }
            return;
        }
        if let Some(action) = self.ui_frame.hit(x / scale, y / scale) {
            self.ui_action(action);
            return;
        }
        if self.ui.screen().is_some() {
            return;
        }
        let hit = {
            let model = self.model();
            chrome::hit(&self.paint_state(&model), x, y)
        };
        match hit {
            Hit::Drag => {
                if let Some(window) = &self.window {
                    let _ = window.drag_window();
                }
            }
            Hit::Minimize => {
                if let Some(window) = &self.window {
                    let _ = window.set_minimized(true);
                }
            }
            Hit::Maximize => {
                if let Some(window) = &self.window {
                    window.set_maximized(!window.is_maximized());
                }
            }
            Hit::Close => {
                if let Some(window) = &self.window {
                    let _ = window.set_visible(false);
                }
                std::process::exit(0);
            }
            Hit::Tab(index) => self.select_tab(index),
            Hit::CloseTab(index) => self.close_index(index),
            Hit::NewTab => self.open_tab("about:newtab", true),
            Hit::TabScroll(dir) => {
                let mut model = self.model();
                let state = self.paint_state(&model);
                let page = chrome::max_tab_scroll(&state).min(22.0 * 6.0).max(22.0);
                let next = chrome::clamp_tab_scroll(&state, model.tab_scroll + dir as f32 * page);
                model.tab_scroll = next;
            }
            Hit::TabSearch => {
                let mut model = self.model();
                model.tab_search = !model.tab_search;
                if model.tab_search {
                    model.tab_search_query.clear();
                    model.tab_search_sel = None;
                }
                model.menu = None;
                model.extensions = false;
                model.profile = false;
                model.page_info = false;
            }
            Hit::Back => self.go_back(),
            Hit::Forward => self.go_forward(),
            Hit::Reload => self.reload_or_stop(),
            Hit::Home => self.load_in_active("about:newtab"),
            Hit::Omnibox => self.focus_omnibox(),
            Hit::Star => self.toggle_bookmark(),
            Hit::Extensions => {
                let mut model = self.model();
                model.extensions = !model.extensions;
                model.menu = None;
                model.tab_search = false;
                model.profile = false;
                model.page_info = false;
            }
            Hit::Profile => {
                let mut model = self.model();
                model.profile = !model.profile;
                model.menu = None;
                model.tab_search = false;
                model.extensions = false;
                model.page_info = false;
            }
            Hit::PageInfo => {
                let mut model = self.model();
                model.page_info = !model.page_info;
                model.menu = None;
                model.tab_search = false;
                model.extensions = false;
                model.profile = false;
            }
            Hit::Downloads => {
                let mut model = self.model();
                model.downloads_open = !model.downloads_open;
                model.menu = None;
                model.tab_search = false;
                model.extensions = false;
                model.profile = false;
                model.page_info = false;
            }
            Hit::DownloadOpen(index) => self.run_download_action(index, "open"),
            Hit::DownloadCancel(index) => self.run_download_action(index, "cancel"),
            Hit::DownloadRetry(index) => self.run_download_action(index, "retry"),
            Hit::DownloadRemove(index) => self.run_download_action(index, "remove"),
            Hit::DownloadsAll => {
                self.model().downloads_open = false;
                self.load_in_active("mithu://downloads");
            }
            Hit::BookmarkRemove => self.bookmark_remove(),
            Hit::BookmarkDone => self.bookmark_done(),
            Hit::ClearRange(index) => {
                if let Some(clear) = &mut self.model().clear_data {
                    clear.range = index;
                }
            }
            Hit::ClearToggle(index) => {
                if let Some(clear) = &mut self.model().clear_data {
                    clear.toggle(index);
                }
            }
            Hit::ClearCancel => {
                self.model().clear_data = None;
            }
            Hit::ClearConfirm => {
                let mut model = self.model();
                if let Some(clear) = model.clear_data.take() {
                    if mithu_ui::pages::command(&clear.spec(), &mut model.prefs).is_some() {
                        mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
                        mithu_ui::pages::sync_runtime(&model.prefs);
                        model.bookmarks = model
                            .prefs
                            .bookmarks
                            .iter()
                            .map(|mark| (mark.title.clone(), mark.url.clone()))
                            .collect();
                    }
                }
            }
            Hit::FindPrevious => self.find_previous(),
            Hit::FindNext => self.find_next(),
            Hit::FindClose => self.close_find(),
            Hit::Menu => {
                let mut model = self.model();
                model.submenu = None;
                model.menu_name = "app".into();
                model.menu = if model.menu == Some(Popup::App) {
                    None
                } else {
                    Some(Popup::App)
                };
                model.tab_search = false;
                model.extensions = false;
                model.profile = false;
                model.page_info = false;
            }
            Hit::Bookmark(index) => {
                let url = self.model().bookmarks.get(index).map(|mark| mark.1.clone());
                if let Some(url) = url {
                    self.load_in_active(&url);
                }
            }
            Hit::MenuItem(index) => self.run_menu(index, false),
            Hit::SubmenuItem(index) => self.run_menu(index, true),
            Hit::Zoom(kind) => {
                self.model().menu = None;
                self.model().submenu = None;
                self.zoom_step(kind);
            }
            Hit::Suggestion(index) => {
                let url = self
                    .model()
                    .suggestion_list()
                    .get(index)
                    .map(|row| row.url.clone());
                if let Some(url) = url {
                    self.load_in_active(&url);
                }
            }
            Hit::Content => {
                self.model().omnibox_focused = false;
                self.model().menu = None;
                self.model().page_info = false;
                self.model().downloads_open = false;
                self.model().bookmark_editor = None;
                if let Some(webview) = self.active_webview() {
                    let _ = webview.focus();
                }
            }
            Hit::GroupBar(_) => {
                let mut model = self.model();
                model.group_editor = model.active().is_some_and(|tab| tab.group > 0);
            }
            Hit::GroupCollapse => self.collapse_group(),
            Hit::Ungroup => {
                let mut model = self.model();
                if let Some(tab) = model.active_mut() {
                    tab.group = 0;
                    tab.group_name.clear();
                    tab.collapsed = false;
                }
                model.group_editor = false;
            }
            Hit::CloseGroup => self.close_group(),
            Hit::GroupColor(color) => {
                let mut model = self.model();
                let current = model.active().map(|tab| tab.group).unwrap_or(0);
                if current != 0 {
                    for tab in model.tabs.iter_mut() {
                        if tab.group == current {
                            tab.group = color;
                        }
                    }
                }
            }
            Hit::AllowPermission | Hit::BlockPermission => {}
            Hit::Panel | Hit::None => {}
        }
        self.request_redraw();
    }

    fn select_tab(&mut self, index: usize) {
        {
            let mut model = self.model();
            if index >= model.tabs.len() {
                return;
            }
            model.active = index;
            let visible_offset = chrome::tab_scroll_to_visible(&self.paint_state(&model));
            model.tab_scroll = visible_offset;
            model.tab_search = false;
            model.menu = None;
            model.page_info = false;
            model.context_link.clear();
            model.context_image.clear();
            model.omnibox = model.tabs[index].url.clone();
        }
        self.apply_bounds();
    }

    /// Pin or unpin a tab, moving it across the region boundary:
    /// pinning moves it to the end of the pinned prefix, unpinning
    /// to the start of the unpinned region (Chromium's placement).
    /// The pinned state never changes by dragging, only from here.
    fn toggle_pin_tab(&mut self, index: usize) {
        {
            let mut model = self.model();
            let Some(tab) = model.tabs.get(index) else {
                return;
            };
            let pinning = !tab.pinned;
            let pinned_count = model.tabs.iter().take_while(|tab| tab.pinned).count();
            let target = if pinning {
                pinned_count
            } else {
                pinned_count - 1
            };
            if target == index {
                model.tabs[index].pinned = pinning;
                return;
            }
            let mut tab = model.tabs.remove(index);
            tab.pinned = pinning;
            model.tabs.insert(target, tab);
            model.active = if model.active == index {
                target
            } else if index < model.active && model.active <= target {
                model.active - 1
            } else if target <= model.active && model.active < index {
                model.active + 1
            } else {
                model.active
            };
        }
        self.apply_bounds();
    }

    /// Typing in the tab-search panel's filter field.
    fn tab_search_type(&mut self, text: &str) {
        let mut model = self.model();
        for ch in text.chars() {
            if !ch.is_control() {
                model.tab_search_query.push(ch);
            }
        }
        model.tab_search_sel = None;
    }

    fn tab_search_backspace(&mut self) {
        let mut model = self.model();
        if model.tab_search_query.pop().is_some() {
            model.tab_search_sel = None;
        }
    }

    /// Arrow keys in the tab-search panel: move the selection within
    /// the filtered list.
    fn tab_search_move(&mut self, dir: i32) {
        let mut model = self.model();
        let matches =
            chrome::tab_search_matches(&self.paint_state(&model).tabs, &model.tab_search_query);
        if let Some(next) =
            mithu_ui::frame::tab_search_move(model.tab_search_sel, dir, matches.len())
        {
            model.tab_search_sel = Some(next);
        }
    }

    /// Enter in the tab-search panel: activate the selected match, or
    /// the first match when nothing is selected, closing the panel.
    fn tab_search_submit(&mut self) {
        let target = {
            let model = self.model();
            let matches =
                chrome::tab_search_matches(&self.paint_state(&model).tabs, &model.tab_search_query);
            mithu_ui::frame::tab_search_target(model.tab_search_sel, &matches)
        };
        match target {
            Some(index) => self.select_tab(index),
            None => {
                self.model().tab_search = false;
            }
        }
    }

    fn close_index(&mut self, index: usize) {
        let id = {
            let mut model = self.model();
            if model.tabs.len() <= 1 {
                model.navigate = Some("about:newtab".into());
                return;
            }
            let id = model.tabs[index].id;
            let url = model.tabs[index].url.clone();
            // Record the closure for Reopen (Ctrl+Shift+T / tab menu),
            // like the Servo shell's closed list. The last-tab case
            // above only navigates away and is not recorded, as there.
            if !url.is_empty() {
                let title = model.tabs[index].title.clone();
                model.closed_tabs.push((url.clone(), title));
            }
            if url.starts_with("http") {
                model.visits.push(url);
            }
            model.tabs.remove(index);
            if model.active >= model.tabs.len() {
                model.active = model.tabs.len() - 1;
            } else if index < model.active {
                model.active -= 1;
            }
            if let Some(tab) = model.active() {
                model.omnibox = tab.url.clone();
            }
            id
        };
        self.tabs.retain(|tab| tab.id != id);
        self.apply_bounds();
    }

    /// One zoom step: -1 out, +1 in, 0 reset, 2 fullscreen (the app
    /// menu's zoom row). Shared by the zoom row, the zoom bubble and
    /// the Ctrl++/Ctrl+-/Ctrl+0 keys, so every path raises the
    /// transient bubble the same way.
    fn zoom_step(&mut self, kind: i8) {
        let next = match kind {
            -1 => (self.model().prefs.zoom / 1.1).clamp(0.5, 3.0),
            1 => (self.model().prefs.zoom * 1.1).clamp(0.5, 3.0),
            2 => {
                self.toggle_fullscreen();
                self.model().prefs.zoom
            }
            _ => 1.0,
        };
        // A real change raises the transient zoom bubble; the
        // loop drops it when the deadline passes.
        if next != self.model().prefs.zoom {
            self.model().zoom_until = Some(Instant::now() + Duration::from_secs(2));
        }
        self.model().prefs.zoom = next;
        if let Some(webview) = self.active_webview() {
            let _ = webview.zoom(next as f64);
        }
    }

    /// Reopen the most recently closed tab (Ctrl+Shift+T, the tab
    /// menu's Reopen row): its URL loads in the active tab, the same
    /// behaviour as the Servo shell's reopen_closed_tab.
    fn reopen_closed_tab(&mut self) {
        let Some((url, _title)) = self.model().closed_tabs.pop() else {
            return;
        };
        self.load_in_active(&url);
    }

    fn run_menu(&mut self, index: usize, from_submenu: bool) {
        use mithu_ui::menus::MenuId;
        let id = {
            let model = self.model();
            let rows = if from_submenu {
                model
                    .submenu
                    .map(mithu_ui::menus::children)
                    .unwrap_or_default()
            } else if model.menu_name == "tab" {
                tab_menu_rows(&model)
            } else {
                mithu_ui::menus::rows_named(&model.menu_name)
            };
            rows.get(index).map(|row| row.id)
        };
        let Some(id) = id else {
            return;
        };
        if !from_submenu && !mithu_ui::menus::children(id).is_empty() {
            self.model().submenu = Some(id);
            return;
        }
        {
            let mut model = self.model();
            model.menu = None;
            model.submenu = None;
        }
        match id {
            MenuId::PinTab | MenuId::UnpinTab => {
                let index = {
                    let model = self.model();
                    model.menu_tab.unwrap_or(model.active)
                };
                self.toggle_pin_tab(index);
            }
            MenuId::NewTab => {
                self.open_tab("mithu://newtab", false);
            }
            MenuId::OpenLinkTab => {
                let url = self.model().context_link.clone();
                self.open_tab(
                    if url.is_empty() {
                        "mithu://newtab"
                    } else {
                        &url
                    },
                    false,
                );
            }
            MenuId::OpenImageTab => {
                let url = self.model().context_image.clone();
                self.open_tab(
                    if url.is_empty() {
                        "mithu://newtab"
                    } else {
                        &url
                    },
                    false,
                );
            }
            MenuId::NewWindow | MenuId::OpenLinkWindow => spawn_window(false),
            MenuId::PrivateWindow | MenuId::OpenLinkPrivate => spawn_window(true),
            MenuId::Print => {
                if let Some(webview) = self.active_webview() {
                    let _ = webview.print();
                }
            }
            MenuId::Translate => self.load_in_active("mithu://translate"),
            MenuId::DevTools => self.open_inspector(),
            MenuId::History => self.load_in_active("mithu://history"),
            MenuId::Downloads => self.load_in_active("mithu://downloads"),
            MenuId::Bookmarks | MenuId::BookmarkManager => self.load_in_active("mithu://bookmarks"),
            MenuId::Settings | MenuId::Help => self.load_in_active("mithu://settings"),
            MenuId::About => self.load_in_active("mithu://version"),
            MenuId::Passwords | MenuId::PasswordManager | MenuId::Payments | MenuId::Addresses => {
                self.load_in_active("mithu://settings/autofill");
            }
            MenuId::Extensions | MenuId::ManageExtensions => {
                self.load_in_active("mithu://extensions")
            }
            MenuId::DeleteData => {
                let mut model = self.model();
                model.clear_data = Some(chrome::ClearData::new());
            }
            MenuId::Performance => self.load_in_active("mithu://settings/performance"),
            MenuId::Bookmark => self.toggle_bookmark(),
            MenuId::ShowBookmarksBar => {
                let open = !self.model().bookmarks_open;
                self.model().bookmarks_open = open;
            }
            MenuId::Back => self.go_back(),
            MenuId::Forward => self.go_forward(),
            MenuId::Reload => self.reload_or_stop(),
            MenuId::Find => {
                self.model().find_open = true;
            }
            MenuId::FindNext => {
                if self.model().find_open {
                    self.find_next();
                } else {
                    self.model().find_open = true;
                }
            }
            MenuId::Exit => self.model().quit = true,
            MenuId::CloseTab => {
                let index = self.model().active;
                self.close_index(index);
            }
            MenuId::ReopenClosed => self.reopen_closed_tab(),
            MenuId::SavePage => self.save_active_page(),
            MenuId::SaveLink => {
                let url = self.model().context_link.clone();
                if url.is_empty() {
                    self.save_active_page();
                } else {
                    self.save_page_url(&url);
                }
            }
            MenuId::SaveImage => {
                let url = self.model().context_image.clone();
                if url.is_empty() {
                    self.save_active_page();
                } else {
                    self.save_page_url(&url);
                }
            }
            MenuId::Copy | MenuId::Cut | MenuId::Paste | MenuId::SelectAll => self.edit_command(id),
            MenuId::CopyLink | MenuId::CopyLinkAddress | MenuId::CopyImage => {
                let model = self.model();
                let context = if id == MenuId::CopyImage {
                    model.context_image.clone()
                } else {
                    model.context_link.clone()
                };
                let text = if !context.is_empty() {
                    context
                } else {
                    model
                        .active()
                        .map(|tab| tab.url.clone())
                        .unwrap_or_default()
                };
                drop(model);
                mithu_ui::clipboard::set_text(&text);
            }
            MenuId::PasteAndGo => {
                let text = mithu_ui::clipboard::get_text();
                if !text.trim().is_empty() {
                    self.load_in_active(text.trim());
                }
            }
            MenuId::CreateShortcut => self.create_shortcut(),
            MenuId::NameWindow => {
                let mut model = self.model();
                if model.window_name.is_empty() {
                    model.window_name = model
                        .active()
                        .map(|tab| tab.title.clone())
                        .unwrap_or_default();
                }
            }
            MenuId::SendDevice => {
                let text = self
                    .model()
                    .active()
                    .map(|tab| tab.url.clone())
                    .unwrap_or_default();
                mithu_ui::clipboard::set_text(&text);
                eprintln!("mithu-mini: link copied; no other devices are paired");
            }
            MenuId::TaskManager => self.load_in_active("mithu://tasks"),
            MenuId::NewTabGroup => {
                let mut model = self.model();
                if let Some(tab) = model.active_mut() {
                    tab.group = if tab.group == 0 { 1 } else { tab.group % 8 + 1 };
                    tab.group_name = "Group".into();
                    tab.collapsed = false;
                }
                model.group_editor = true;
            }
            MenuId::CollapseGroup => self.collapse_group(),
            MenuId::CloseGroup => self.close_group(),
            _ => {}
        }
    }

    fn edit_command(&mut self, id: mithu_ui::menus::MenuId) {
        use mithu_ui::menus::MenuId;
        let focused = self.model().omnibox_focused;
        if focused {
            let mut model = self.model();
            match id {
                MenuId::Copy => mithu_ui::clipboard::set_text(if model.select_all {
                    &model.omnibox
                } else {
                    ""
                }),
                MenuId::Cut => {
                    mithu_ui::clipboard::set_text(if model.select_all {
                        &model.omnibox
                    } else {
                        ""
                    });
                    if model.select_all {
                        model.omnibox.clear();
                        model.cursor = 0;
                        model.select_all = false;
                    }
                }
                MenuId::Paste => {
                    let text = mithu_ui::clipboard::get_text();
                    if model.select_all {
                        model.omnibox.clear();
                        model.cursor = 0;
                        model.select_all = false;
                    }
                    model
                        .omnibox
                        .push_str(&text.chars().take(2000).collect::<String>());
                    model.cursor = model.omnibox.chars().count();
                }
                MenuId::SelectAll => model.select_all = true,
                _ => {}
            }
            return;
        }
        let command = match id {
            MenuId::Copy => "copy",
            MenuId::Cut => "cut",
            MenuId::Paste => "paste",
            MenuId::SelectAll => "selectAll",
            _ => return,
        };
        if let Some(webview) = self.active_webview() {
            let _ = webview.evaluate_script(&format!("document.execCommand('{command}')"));
        }
    }

    fn create_shortcut(&mut self) {
        let (url, title) = {
            let model = self.model();
            let tab = model.active();
            (
                tab.map(|tab| tab.url.clone()).unwrap_or_default(),
                tab.map(|tab| tab.title.clone())
                    .unwrap_or_else(|| "Mithu".into()),
            )
        };
        let name = title
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || ch == '-' {
                    ch
                } else {
                    '_'
                }
            })
            .take(40)
            .collect::<String>();
        let path = mithu_ui::pages::downloads_folder().join(format!(
            "{}.url",
            if name.is_empty() { "mithu" } else { &name }
        ));
        let _ = std::fs::write(&path, format!("[InternetShortcut]\r\nURL={url}\r\n"));
    }

    fn collapse_group(&mut self) {
        let mut model = self.model();
        let color = model.active().map(|tab| tab.group).unwrap_or(0);
        if color == 0 {
            return;
        }
        let head = model.tabs.iter().position(|tab| tab.group == color);
        let hide = model
            .tabs
            .iter()
            .enumerate()
            .any(|(index, tab)| tab.group == color && Some(index) != head && !tab.collapsed);
        for (index, tab) in model.tabs.iter_mut().enumerate() {
            if tab.group == color && Some(index) != head {
                tab.collapsed = hide;
            }
        }
    }

    fn close_group(&mut self) {
        let empty = {
            let mut model = self.model();
            let color = model.active().map(|tab| tab.group).unwrap_or(0);
            if color == 0 {
                return;
            }
            model.tabs.retain(|tab| tab.group != color);
            model.group_editor = false;
            if model.tabs.is_empty() {
                true
            } else {
                if model.active >= model.tabs.len() {
                    model.active = model.tabs.len() - 1;
                }
                false
            }
        };
        if empty {
            self.open_tab("mithu://newtab", true);
        }
    }

    fn save_active_page(&mut self) {
        let url = self
            .model()
            .active()
            .map(|tab| tab.url.clone())
            .unwrap_or_default();
        self.save_page_url(&url);
    }

    fn save_page_url(&mut self, url: &str) {
        let dir = {
            let model = self.model();
            if model.prefs.download_dir.is_empty() {
                mithu_ui::pages::downloads_folder()
            } else {
                std::path::PathBuf::from(&model.prefs.download_dir)
            }
        };
        {
            let mut model = self.model();
            model.prefs.note_download(url, "", "progressing");
            mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
        }
        let progress = std::cell::Cell::new((0u64, None));
        let fetched = mithu_ui::pages::save_remote_reporting(url, &dir, &mut |received, total| {
            progress.set((received, total));
        });
        match fetched {
            Ok(path) => {
                let shown = path.display().to_string();
                let (received, total) = progress.get();
                let mut model = self.model();
                model.prefs.note_download(url, &shown, "done");
                model.prefs.note_download_progress(url, received, total);
                model.downloads.push(shown);
                mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
            }
            Err(error) => {
                let mut model = self.model();
                model.prefs.note_download(url, "", "error");
                mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
                eprintln!("mithu-mini: save failed: {error}");
            }
        }
        self.request_redraw();
    }

    fn focus_omnibox(&mut self) {
        {
            let mut model = self.model();
            if let Some(tab) = model.active() {
                model.omnibox = tab.url.clone();
            }
            model.cursor = model.omnibox.chars().count();
            model.select_all = true;
            model.omnibox_focused = true;
            model.find_focused = false;
            model.suggestion = None;
        }
        if let Some(webview) = self.active_webview() {
            let _ = webview.focus_parent();
        }
    }

    /// The star's Chromium flow, mirroring the Servo shell: an
    /// unbookmarked page is bookmarked and the editor bubble opens on
    /// it; a bookmarked page opens the editor instead of silently
    /// unbookmarking; the star closes this page's open editor.
    fn toggle_bookmark(&mut self) {
        let mut model = self.model();
        let Some(url) = model.active().map(|tab| tab.url.clone()) else {
            return;
        };
        if !url.starts_with("http") {
            return;
        }
        if model
            .bookmark_editor
            .as_ref()
            .is_some_and(|editor| editor.url == url)
        {
            model.bookmark_editor = None;
            return;
        }
        let title = model
            .active()
            .map(|tab| tab.title.clone())
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| url.clone());
        let existing = mithu_ui::frame::bookmark_existing(&model.prefs, &url);
        let fresh = existing.is_none();
        if fresh {
            model.bookmarks.push((title.clone(), url.clone()));
            persist_bookmarks(&mut model);
        }
        let (name, folder) = existing.unwrap_or((title, "Bookmarks bar".into()));
        model.bookmark_editor = Some(chrome::BookmarkEditor::new(&url, &name, &folder, fresh));
        model.omnibox_focused = false;
        model.find_focused = false;
        drop(model);
        if fresh {
            // First bookmark: the bar appears, content shifts down.
            self.apply_bounds();
        }
    }

    /// The bookmark editor's Done: store the edited name and close.
    fn bookmark_done(&mut self) {
        let mut model = self.model();
        let Some(editor) = model.bookmark_editor.take() else {
            return;
        };
        if let Some(mark) = model.bookmarks.iter_mut().find(|mark| mark.1 == editor.url) {
            mark.0 = editor.applied_title();
        }
        persist_bookmarks(&mut model);
    }

    /// The bookmark editor's Remove: delete the bookmark and close.
    fn bookmark_remove(&mut self) {
        let mut model = self.model();
        let Some(editor) = model.bookmark_editor.take() else {
            return;
        };
        model.bookmarks.retain(|mark| mark.1 != editor.url);
        persist_bookmarks(&mut model);
        drop(model);
        // Last bookmark gone: the bar hides, content shifts up.
        self.apply_bounds();
    }

    /// Run one downloads-bubble action through the shared command
    /// layer on the model's prefs, without following the command's
    /// redirect navigation (the bubble stays on the current page).
    fn run_download_action(&mut self, index: usize, action: &str) {
        let mut model = self.model();
        let Some(item) = model.prefs.downloads.get(index) else {
            return;
        };
        let key = mithu_ui::pages::query_escape(&item.url);
        let spec =
            format!("mithu://do?op=download&key={key}&value={action}&back=mithu://downloads");
        if let Some(command) = mithu_ui::pages::command(&spec, &mut model.prefs) {
            mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
            mithu_ui::pages::sync_runtime(&model.prefs);
            model.generation += 1;
            if action == "open" {
                if let Some(path) = command.open_path.as_deref() {
                    mithu_ui::frame::reveal_path(path, false);
                }
                if let Some(path) = command.reveal_path.as_deref() {
                    mithu_ui::frame::reveal_path(path, true);
                }
            }
        }
    }

    fn insert_char(&mut self, ch: char) {
        let mut model = self.model();
        if !model.omnibox_focused && !model.find_focused {
            return;
        }
        if model.find_focused {
            model.find_query.push(ch);
            model.find_count = (0, 0);
            return;
        }
        let (mut cursor, mut select_all) = (model.cursor, model.select_all);
        mithu_ui::frame::insert_char(&mut model.omnibox, &mut cursor, &mut select_all, ch);
        model.cursor = cursor;
        model.select_all = select_all;
        model.suggestion = None;
    }

    fn backspace(&mut self) {
        let mut model = self.model();
        if model.find_focused {
            model.find_query.pop();
            model.find_count = (0, 0);
            return;
        }
        if !model.omnibox_focused {
            return;
        }
        // An edit makes the typed input the pending action again.
        model.suggestion = None;
        let (mut cursor, mut select_all) = (model.cursor, model.select_all);
        mithu_ui::frame::backspace(&mut model.omnibox, &mut cursor, &mut select_all);
        model.cursor = cursor;
        model.select_all = select_all;
    }

    /// Step the page find in the active webview and refresh the match
    /// count. The total is counted in the page — a capped scan of the
    /// visible text, so it tracks `window.find`'s own view of the page
    /// closely but is not the engine's internal count — and reported
    /// back over the IPC channel; the current index is tracked here as
    /// the user steps through the matches.
    fn find_step(&mut self, backwards: bool) {
        let query = self.model().find_query.clone();
        if query.is_empty() {
            return;
        }
        if let Some(webview) = self.active_webview() {
            let script = format!("window.find({}, false, {})", js_string(&query), backwards);
            let _ = webview.evaluate_script(&script);
            let count = format!(
                "(function () {{ var q = {}; if (!q) return; \
                 var text = (document.body && document.body.innerText || '').toLowerCase(); \
                 var needle = q.toLowerCase(); var n = 0; var i = 0; \
                 while ((i = text.indexOf(needle, i)) >= 0) {{ n += 1; i += needle.length; if (n >= 10000) break; }} \
                 try {{ window.ipc.postMessage(JSON.stringify({{ kind: 'findcount', total: String(n) }})); }} catch (e) {{}} \
                 }})()",
                js_string(&query)
            );
            let _ = webview.evaluate_script(&count);
        }
        let mut model = self.model();
        let (current, total) = model.find_count;
        let current = if backwards {
            if current <= 1 {
                total.max(1)
            } else {
                current - 1
            }
        } else if current == 0 || (total > 0 && current >= total) {
            1
        } else {
            current + 1
        };
        model.find_count = (current, total);
    }

    fn find_next(&mut self) {
        self.find_step(false);
    }

    fn find_previous(&mut self) {
        self.find_step(true);
    }

    fn close_find(&mut self) {
        let mut model = self.model();
        model.find_open = false;
        model.find_focused = false;
        model.find_count = (0, 0);
    }

    fn submit(&mut self) {
        let (find, _query, text) = {
            let model = self.model();
            if model.find_focused {
                (true, model.find_query.clone(), String::new())
            } else {
                // Enter submits the explicit selection when there is
                // one, and the typed input (with any inline completion
                // accepted) otherwise — never the first row by default.
                let rows = model.suggestion_list();
                let completion = if model.suggestion.is_none()
                    && model.cursor == model.omnibox.chars().count()
                {
                    chrome::completion_suffix(&model.omnibox, &rows)
                } else {
                    None
                };
                let text = chrome::submit_text(
                    &model.omnibox,
                    &rows,
                    model.suggestion,
                    completion.as_deref(),
                );
                (false, String::new(), text)
            }
        };
        if find {
            self.find_next();
            return;
        }
        self.model().suggestion = None;
        self.ui.dispatch(mithu_ui::browser_ui::Action::Dismiss);
        self.load_in_active(&text);
    }

    fn open_inspector(&mut self) {
        if self.try_devtools() {
            return;
        }
        self.load_in_active("mithu://inspect");
    }

    fn try_devtools(&mut self) -> bool {
        #[cfg(any(debug_assertions, feature = "devtools"))]
        {
            if let Some(webview) = self.active_webview() {
                webview.open_devtools();
                return true;
            }
        }
        #[cfg(not(any(debug_assertions, feature = "devtools")))]
        {
            let _ = self.active_webview();
        }
        false
    }

    fn shortcut(&mut self, key: &str) {
        match key {
            "new" => self.open_tab("about:newtab", true),
            "print" => {
                if let Some(webview) = self.active_webview() {
                    let _ = webview.print();
                }
            }
            "devtools" => self.open_inspector(),
            "close" => {
                let index = self.model().active;
                self.close_index(index);
            }
            "reopen" => self.reopen_closed_tab(),
            "bookmark" => self.toggle_bookmark(),
            "zoomin" => self.zoom_step(1),
            "zoomout" => self.zoom_step(-1),
            "zoomreset" => self.zoom_step(0),
            "location" => self.focus_omnibox(),
            "reload" => self.reload_or_stop(),
            "back" => self.go_back(),
            "forward" => self.go_forward(),
            "find" => {
                let mut model = self.model();
                model.find_open = true;
                model.find_focused = true;
                model.omnibox_focused = false;
            }
            "bookmarks" => {
                let mut model = self.model();
                model.bookmarks_open = !model.bookmarks_open;
            }
            "history" => self.load_in_active("about:history"),
            "downloads" => self.load_in_active("about:downloads"),
            "settings" => self.load_in_active("about:settings"),
            "next" => {
                let index = {
                    let model = self.model();
                    if model.tabs.is_empty() {
                        return;
                    }
                    (model.active + 1) % model.tabs.len()
                };
                self.select_tab(index);
            }
            "prev" => {
                let index = {
                    let model = self.model();
                    if model.tabs.is_empty() {
                        return;
                    }
                    if model.active == 0 {
                        model.tabs.len() - 1
                    } else {
                        model.active - 1
                    }
                };
                self.select_tab(index);
            }
            _ => {}
        }
    }

    fn paint_state<'a>(&'a self, model: &'a Model) -> chrome::State<'a> {
        let tabs = model
            .tabs
            .iter()
            .map(|tab| TabPaint {
                title: if tab.title.is_empty() {
                    "New Tab".into()
                } else {
                    tab.title.clone()
                },
                url: tab.url.clone(),
                favicon: tab.favicon.clone(),
                group: tab.group,
                group_name: tab.group_name.clone(),
                collapsed: tab.collapsed,
                pinned: tab.pinned,
            })
            .collect();
        let location = model.active().map(|tab| tab.url.as_str()).unwrap_or("");
        let secure = if location.starts_with("https://") {
            Secure::Https
        } else if location.starts_with("http://") {
            Secure::Http
        } else {
            Secure::Internal
        };
        let suggestions = model.suggestion_list();
        // While a row is explicitly selected the field previews its URL
        // (the typed input stays in `model.omnibox` underneath and comes
        // back when the selection clears); otherwise the field shows the
        // typed input plus any inline completion.
        let (omnibox, cursor, completion) = if model.omnibox_focused {
            match model.suggestion.and_then(|index| suggestions.get(index)) {
                Some(row) => (row.url.clone(), row.url.chars().count(), String::new()),
                None => {
                    let completion = if model.cursor == model.omnibox.chars().count() {
                        chrome::completion_suffix(&model.omnibox, &suggestions).unwrap_or_default()
                    } else {
                        String::new()
                    };
                    (model.omnibox.clone(), model.cursor, completion)
                }
            }
        } else {
            (model.omnibox.clone(), model.cursor, String::new())
        };
        chrome::State {
            width: self.config.width,
            height: self.config.height,
            tabs,
            active: model.active,
            omnibox,
            omnibox_focused: model.omnibox_focused,
            cursor,
            secure,
            bookmarked: model
                .bookmarks
                .iter()
                .any(|mark| mithu_ui::frame::same_url(&mark.1, location)),
            bookmarks: model.bookmarks.clone(),
            bookmarks_open: model.bookmarks_open,
            can_back: model.active().is_some_and(|tab| tab.can_back),
            can_forward: model.active().is_some_and(|tab| tab.can_forward),
            loading: model.active().is_some_and(|tab| tab.loading),
            progress: if model.active().is_some_and(|tab| tab.loading) {
                0.45
            } else {
                0.0
            },
            link_status: model.link_status.clone(),
            pointer: model.pointer,
            pressed: model.pressed,
            menu: model.menu,
            menu_labels: menu_labels(model),
            submenu_at: model.submenu.and_then(|id| {
                mithu_ui::menus::rows_named(&model.menu_name)
                    .iter()
                    .position(|row| row.id == id)
            }),
            submenu_labels: model
                .submenu
                .map(|id| {
                    mithu_ui::menus::labels(
                        &mithu_ui::menus::children(id),
                        (model.prefs.zoom * 100.0).round() as u32,
                    )
                })
                .unwrap_or_default(),
            tab_search: model.tab_search,
            tab_search_query: model.tab_search_query.clone(),
            tab_search_sel: model.tab_search_sel,
            tab_scroll: model.tab_scroll,
            maximized: self
                .window
                .as_ref()
                .is_some_and(|window| window.is_maximized()),
            extensions: model.extensions,
            profile: model.profile,
            downloads: model
                .prefs
                .downloads
                .iter()
                .map(chrome::DownloadRow::from)
                .collect(),
            downloads_open: model.downloads_open,
            bookmark_editor: model.bookmark_editor.clone(),
            zoom_bubble: if model.zoom_until.is_some_and(|until| Instant::now() < until) {
                Some(model.prefs.zoom)
            } else {
                None
            },
            clear_data: model.clear_data,
            popup_progress: chrome::popup_progress(model.popup_since, Instant::now()),
            page_info: model.page_info,
            tab_drag: model.tab_drag,
            find_count: model.find_count,
            suggestions,
            suggestion: model.suggestion,
            completion,
            find_open: model.find_open,
            find_focused: model.find_focused,
            find_query: model.find_query.clone(),
            fonts: &self.fonts,
            scale: self.scale,
            dark: model.prefs.dark(),
            show_home: model.prefs.show_home,
            group_editor: model.group_editor,
            permission_prompt: "",
        }
    }


    /// Publish real tabs/profile into the v0.5 chrome and rebuild its frame.
    fn sync_ui(&mut self) {
        let (tabs, active, profile, dark, bookmarks_bar, shortcuts) = {
            let model = self.model();
            let tabs = model
                .tabs
                .iter()
                .map(|tab| mithu_ui::browser_ui::Tab {
                    id: tab.id,
                    page: mithu_ui::browser_ui::Page {
                        title: tab.title.clone(),
                        url: if tab.url == "about:newtab" { String::new() } else { tab.url.clone() },
                        loading: tab.loading,
                        audible: false,
                        muted: false,
                        zoom_percent: (model.prefs.zoom * 100.0).round() as u16,
                        can_back: tab.can_back,
                        can_forward: tab.can_forward,
                        bookmarked: model.bookmarks.iter().any(|m| mithu_ui::frame::same_url(&m.1, &tab.url)),
                    },
                })
                .collect::<Vec<_>>();
            let active = model.active().map(|t| t.id).unwrap_or(1);
            let shortcuts = model
                .prefs
                .shortcuts
                .iter()
                .map(|s| (s.title.clone(), s.url.clone()))
                .collect::<Vec<_>>();
            (
                tabs,
                active,
                mithu_ui::v05::profile_from_prefs(&model.prefs),
                model.prefs.dark(),
                model.bookmarks_open,
                shortcuts,
            )
        };
        self.ui.sync_tabs(tabs, active);
        {
            let (focused, omnibox) = {
                let model = self.model();
                (model.omnibox_focused, model.omnibox.clone())
            };
            if focused {
                if self.ui.editing().is_none() {
                    self.ui.dispatch(mithu_ui::browser_ui::Action::Address);
                }
                if self.ui.editing() != Some(omnibox.as_str()) {
                    self.ui.replace(&omnibox);
                }
            }
        }
        self.ui.set_profile(profile);
        self.ui.dark = dark;
        self.ui.bookmarks_bar = bookmarks_bar;
        if !shortcuts.is_empty() {
            self.ui.shortcuts = shortcuts;
        }
        let scale = if self.scale > 0.0 { self.scale } else { 1.0 };
        self.ui_frame = self.ui.frame(self.config.width / scale, self.config.height / scale);
    }

    /// Run one v0.5 chrome action against the real tabs/profile.
    fn ui_action(&mut self, action: mithu_ui::browser_ui::Action) {
        use mithu_ui::browser_ui::{Action, Command, Request};
        self.sync_ui();
        for cmd in self.ui.dispatch(action) {
            match cmd {
                Command::Create(_) => self.open_tab("about:newtab", true),
                Command::Close(id) => {
                    let index = self.model().tabs.iter().position(|t| t.id == id);
                    if let Some(i) = index {
                        self.close_index(i);
                    }
                }
                Command::Activate(id) => {
                    let index = self.model().tabs.iter().position(|t| t.id == id);
                    if let Some(i) = index {
                        self.select_tab(i);
                    }
                }
                Command::Navigate(_, url) => self.load_in_active(&url),
                Command::Back(_) => self.go_back(),
                Command::Forward(_) => self.go_forward(),
                Command::Reload(_) => self.reload_or_stop(),
                Command::Stop(_) => self.reload_or_stop(),
                Command::Bookmark(_, _) => self.toggle_bookmark(),
                Command::History | Command::Bookmarks | Command::Downloads | Command::Settings => {}
                Command::Request(req) => self.ui_request(req),
            }
        }
        // Address editing lives in the v0.5 UI; mirror it for shortcuts.
        let editing = self.ui.editing().map(|s| s.to_string());
        {
            let mut model = self.model();
            model.omnibox_focused = editing.is_some();
            if let Some(text) = editing {
                model.omnibox = text;
            }
        }
        self.sync_ui();
        self.apply_bounds();
        self.request_redraw();
    }

    fn ui_request(&mut self, req: mithu_ui::browser_ui::Request) {
        use mithu_ui::browser_ui::Request;
        match req {
            Request::NewWindow => spawn_window(false),
            Request::NewPrivateWindow => spawn_window(true),
            Request::Fullscreen(_) => {
                if let Some(window) = &self.window {
                    let full = window.fullscreen().is_some();
                    window.set_fullscreen(if full { None } else { Some(winit::window::Fullscreen::Borderless(None)) });
                }
            }
            Request::Zoom(_, step) => self.zoom_step(step),
            Request::Find(_) => {
                let mut model = self.model();
                model.find_open = true;
                model.find_focused = true;
            }
            Request::Print(_) => {
                if let Some(webview) = self.active_webview() {
                    let _ = webview.print();
                }
            }
            Request::SiteSettings(_) | Request::SiteControls(_) => {
                self.model().page_info = true;
            }
            Request::ClearHistory => {
                let mut model = self.model();
                model.prefs.history.clear();
                mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
            }
            Request::RemoveBookmark(id) => {
                let mut model = self.model();
                if let Some(b) = model.prefs.bookmarks.get((id - 1) as usize).cloned() {
                    model.prefs.bookmarks.retain(|m| m.url != b.url);
                    model.bookmarks.retain(|m| m.1 != b.url);
                    mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
                }
            }
            Request::Forget(id) => {
                // History records are published newest-first.
                let mut model = self.model();
                let len = model.prefs.history.len();
                if (id as usize) <= len {
                    model.prefs.history.remove(len - id as usize);
                    mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
                }
            }
            Request::OpenDownload(_) => self.load_in_active("mithu://downloads"),
            Request::SetProvider(name) => {
                let mut model = self.model();
                model.prefs.search = name.to_ascii_lowercase();
                mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
                mithu_ui::pages::sync_runtime(&model.prefs);
            }
            Request::AskDownload(on) => {
                let mut model = self.model();
                model.prefs.ask_where = on;
                mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
            }
            Request::RestoreSession(on) => {
                let mut model = self.model();
                model.prefs.startup = if on { "restore".into() } else { "newtab".into() };
                mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
            }
            Request::SetFontSize(px) => {
                let mut model = self.model();
                model.prefs.font_px = px as u32;
                mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
            }
            Request::HardwareAcceleration(on) => {
                let mut model = self.model();
                model.prefs.hardware = on;
                mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
            }
            Request::SetLanguage(lang) => {
                let mut model = self.model();
                model.prefs.languages = lang.to_string();
                mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
            }
            Request::MakeDefault => {
                let mut model = self.model();
                model.prefs.prompt_default = true;
                mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
            }
            // Extensions are not installed by this build; the screen
            // shows the real (empty) list and requests are no-ops.
            Request::Enable(_, _) | Request::Pin(_, _) | Request::Uninstall(_)
            | Request::Launch(_) | Request::ChooseExtension
            | Request::BlockThirdParty(_) | Request::SetMuted(_, _) => {}
        }
    }

    fn redraw(&mut self) {
        self.sync_history_flags();
        let Some(window) = self.window.clone() else {
            return;
        };
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);
        self.config.width = width as f32;
        self.config.height = height as f32;
        self.scale = window.scale_factor() as f32;
        let Some(width) = std::num::NonZeroU32::new(width) else {
            return;
        };
        let Some(height) = std::num::NonZeroU32::new(height) else {
            return;
        };
        if surface.resize(width, height).is_err() {
            return;
        }
        let px_w = width.get();
        let px_h = height.get();
        self.sync_ui();
        let (pixels, hover, generation) = {
            let mut pixels = vec![0x00ff_ffff; (px_w as usize) * (px_h as usize)];
            mithu_ui::v05::paint(&mut pixels, px_w, px_h, &self.fonts, &self.ui_frame, self.scale);
            mithu_ui::v05::paint_caption(&mut pixels, px_w, px_h, self.ui.dark, self.scale);
            let model = self.model();
            (pixels, Hit::None, model.generation)
        };
        self.hover = hover;
        self.painted_generation = generation;
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        let Ok(mut buffer) = surface.buffer_mut() else {
            return;
        };
        let count = buffer.len().min(pixels.len());
        buffer[..count].copy_from_slice(&pixels[..count]);
        let _ = buffer.present();
        self.apply_bounds();
        if let Some(window) = &self.window {
            let page = self
                .model()
                .active()
                .map(|tab| tab.title.clone())
                .unwrap_or_default();
            let named = self.model().window_name.clone();
            let title = if named.is_empty() {
                page
            } else {
                format!("{named} — {page}")
            };
            let private = if std::env::var_os("MITHU_PRIVATE").is_some() {
                "Private — "
            } else {
                ""
            };
            let caption = if title.is_empty() || title == "New Tab" {
                format!("{private}Mithu Mini {}", env!("MITHU_VERSION"))
            } else {
                format!("{private}{title} — Mithu Mini {}", env!("MITHU_VERSION"))
            };
            if caption != self.caption {
                window.set_title(&caption);
                self.caption = caption;
            }
        }
    }

    fn request_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn poll_shared(&mut self) {
        let (pending, action, context) = {
            let mut model = self.model();
            let pending = std::mem::take(&mut model.pending_tabs);
            let action = model.navigate.take();
            let context = model.context_event.take();
            (pending, action, context)
        };
        for url in pending {
            self.open_tab(&url, false);
        }
        if let Some(action) = action {
            if let Some(key) = action.strip_prefix("key:") {
                let key = key.to_string();
                self.shortcut(&key);
            } else {
                self.load_in_active(&action);
            }
        }
        if let Some((x, y, link, image)) = context {
            self.open_context_menu(x, y, link, image);
        }
    }

    /// Open the frame's context menu for a right-click inside the page.
    /// The initialization script reports the clicked element; the menu
    /// kind follows the frame's targeting priority: link first, then
    /// image, then the page itself. `x`/`y` are the pointer in webview
    /// coordinates (physical pixels); the frame position adds the chrome
    /// height the webview sits under.
    fn open_context_menu(&mut self, x: f32, y: f32, link: String, image: String) {
        let top = chrome_top(chrome::bookmarks_bar_visible(self.model().bookmarks_open, !self.model().bookmarks.is_empty()), self.scale);
        {
            let mut model = self.model();
            model.context_link = link.clone();
            model.context_image = image.clone();
            model.menu_name = if !link.is_empty() {
                "link".into()
            } else if !image.is_empty() {
                "image".into()
            } else {
                "page".into()
            };
            model.pointer = (x, y + top);
            model.menu = Some(Popup::Context);
            model.submenu = None;
        }
        self.request_redraw();
    }

    fn measuring(&self) -> bool {
        (!self.reported && self.config.hold.is_some()) || self.config.screenshot.is_some()
    }

    /// How long the loop may sleep with no input. On Linux the GTK/WebKit
    /// sources and winit's own fd wake [`run_with_glib`], so only the
    /// screenshot/hold timers need a deadline. Elsewhere WebKit callbacks are
    /// not tied to winit's loop here, so keep the 16 ms tick.
    fn next_wake(&self) -> Option<Duration> {
        if self.measuring() || self.config.hold.is_some() {
            return Some(Duration::from_millis(16));
        }
        // With two or more tabs, wake for the 5 s memory-pressure sample.
        let sample = (self.tabs.len() >= 2).then(|| self.memory.0.due_in(Instant::now()));
        // The zoom bubble's dismissal deadline is a wake too.
        let zoom_due = self
            .model()
            .zoom_until
            .map(|until| until.saturating_duration_since(Instant::now()));
        let sample = match (sample, zoom_due) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        // A running popup entrance needs frames, not just a deadline.
        let popup_due = chrome::popup_animating(self.model().popup_since, Instant::now())
            .then(|| Duration::from_millis(16));
        let sample = match (sample, popup_due) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        if cfg!(any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        )) {
            sample
        } else {
            Some(Duration::from_millis(16))
        }
    }

    fn maybe_finish(&mut self, event_loop: &ActiveEventLoop) {
        let measuring = self.config.screenshot.is_some() || self.config.hold.is_some();
        if !measuring {
            return;
        }
        let (settled, load_ms) = {
            let model = self.model();
            (model.settled, model.load_ms)
        };
        let timed_out = self.started.elapsed() > Duration::from_secs(45);
        if !self.reported && (settled || timed_out) {
            match load_ms {
                Some(ms) => println!("load_ms {ms}"),
                None if timed_out => println!("load_ms timeout"),
                None => return,
            }
            let page = self
                .model()
                .active()
                .map(|tab| tab.url.clone())
                .unwrap_or_default();
            println!("page_url {page}");
            println!("rss_kb {}", rss_kb());
            self.reported = true;
            self.reported_at = Some(Instant::now());
            self.rss_mark = Instant::now();
        }
        if !self.reported {
            return;
        }
        if let Some(path) = self.config.screenshot.clone() {
            if self.captured {
                return;
            }
            let quiet = self
                .reported_at
                .is_some_and(|start| start.elapsed() > Duration::from_millis(900));
            if !quiet && !timed_out {
                return;
            }
            self.captured = true;
            if capture_root(&path) {
                println!("screenshot {}", path.display());
            } else {
                eprintln!("mithu-mini: root capture failed");
            }
            event_loop.exit();
            return;
        }
        if let Some(hold) = self.config.hold {
            if self.rss_mark.elapsed() >= Duration::from_secs(1) {
                println!("rss_kb {}", rss_kb());
                self.rss_mark = Instant::now();
            }
            let dwell = self
                .reported_at
                .map(|start| start.elapsed())
                .unwrap_or_default();
            if dwell >= hold {
                println!("rss_kb {}", rss_kb());
                event_loop.exit();
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(format!("Mithu Mini {}", env!("MITHU_VERSION")))
            .with_window_icon(app_icon())
            .with_decorations(false)
            .with_inner_size(winit::dpi::LogicalSize::new(
                self.config.width,
                self.config.height,
            ))
            .with_position(PhysicalPosition::new(0, 0));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => fail_startup(&format!("could not open a window: {error}")),
        };
        let context = match softbuffer::Context::new(window.clone()) {
            Ok(context) => context,
            Err(error) => fail_startup(&format!("could not create a framebuffer: {error}")),
        };
        let surface = match softbuffer::Surface::new(&context, window.clone()) {
            Ok(surface) => surface,
            Err(error) => fail_startup(&format!("could not create a surface: {error}")),
        };
        let size = window.inner_size();
        self.config.width = size.width.max(1) as f32;
        self.config.height = size.height.max(1) as f32;
        self.surface_context = Some(context);
        self.surface = Some(surface);
        self.window = Some(window);
        self.started = Instant::now();
        if let Some(url) = self.config.url.clone() {
            for extra in self.config.extra.clone() {
                self.open_tab(&extra, false);
            }
            self.open_tab(&url, false);
        } else {
            let startup = {
                let prefs = self.model().prefs.clone();
                match prefs.startup.as_str() {
                    "continue" => prefs.history.last().map(|visit| visit.url.clone()),
                    "pages" => prefs.startup_pages.first().cloned(),
                    _ => None,
                }
            };
            if let Some(url) = startup {
                self.open_tab(&url, false);
            } else {
                self.open_tab("about:newtab", true);
                let mut model = self.model();
                model.settled = true;
                model.load_ms = Some(0);
            }
        }
        self.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.config.width = size.width.max(1) as f32;
                self.config.height = size.height.max(1) as f32;
                self.apply_bounds();
                self.request_redraw();
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::CursorMoved { position, .. } => {
                // Repaint only when the hovered control changes, as a Views
                // widget schedules paint on mouse enter/exit rather than on
                // every motion event. Open popups track the pointer, so they
                // still repaint on each move.
                let point = (position.x as f32, position.y as f32);
                let (hit, tracking) = {
                    let mut model = self.model();
                    model.pointer = point;
                    // A tab press owns the pointer until release: moves
                    // feed the drag instead of the hover tracking.
                    if let Some(drag) = &mut model.tab_drag {
                        drag.move_to(point.0);
                    }
                    let tracking = model.tab_drag.is_some()
                        || model.pressed
                        || model.menu.is_some()
                        || model.tab_search
                        || model.extensions
                        || model.profile
                        || model.page_info
                        || model.downloads_open
                        || model.bookmark_editor.is_some()
                        || model.clear_data.is_some()
                        || model.group_editor;
                    (
                        chrome::hit(&self.paint_state(&model), point.0, point.1),
                        tracking,
                    )
                };
                if tracking || hit != self.hover {
                    self.request_redraw();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let (x, y) = self.model().pointer;
                if button == MouseButton::Right && state == ElementState::Pressed {
                    let scale = if self.scale >= 1.0 { self.scale } else { 1.0 };
                    let tab_h = (41.0 * scale).round();
                    let tool_h = (48.0 * scale).round();
                    let name = if y < tab_h {
                        "tab"
                    } else if y < tab_h + tool_h {
                        "omnibox"
                    } else {
                        "page"
                    };
                    let menu_tab = if name == "tab" {
                        let model = self.model();
                        match chrome::hit(&self.paint_state(&model), x, y) {
                            chrome::Hit::Tab(index) | chrome::Hit::CloseTab(index) => Some(index),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    let mut model = self.model();
                    model.menu_tab = menu_tab;
                    model.menu_name = name.into();
                    model.menu = Some(Popup::Context);
                    model.submenu = None;
                } else if button == MouseButton::Middle && state == ElementState::Pressed {
                    self.click_button(x, y, chrome::PointerButton::Middle);
                } else if button == MouseButton::Left && state == ElementState::Pressed {
                    self.model().pressed = true;
                    self.click_button(x, y, chrome::PointerButton::Primary);
                    if self.model().quit {
                        event_loop.exit();
                    }
                } else if button == MouseButton::Left && state == ElementState::Released {
                    self.finish_tab_drag();
                    self.model().pressed = false;
                    self.request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // Over the tab strip the wheel scrolls the strip
                // (three tab steps per notch) when it overflows; page
                // wheels belong to the webview child window.
                let (_, y) = self.model().pointer;
                let scale = if self.scale >= 1.0 { self.scale } else { 1.0 };
                if y < (40.0 * scale).round() {
                    let mut model = self.model();
                    let state = self.paint_state(&model);
                    if chrome::max_tab_scroll(&state) > 0.0 {
                        let delta_px = match delta {
                            MouseScrollDelta::LineDelta(_, units) => -units * 66.0 * scale,
                            MouseScrollDelta::PixelDelta(position) => position.y as f32,
                        };
                        let next =
                            chrome::clamp_tab_scroll(&state, model.tab_scroll + delta_px / scale);
                        model.tab_scroll = next;
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }
                let ctrl = self.modifiers.control_key();
                let alt = self.modifiers.alt_key();
                let shift = self.modifiers.shift_key();
                let focused = self.model().omnibox_focused;
                match event.logical_key {
                    Key::Named(NamedKey::Enter) if self.model().bookmark_editor.is_some() => {
                        self.bookmark_done()
                    }
                    Key::Named(NamedKey::Enter) if self.model().tab_search => {
                        self.tab_search_submit()
                    }
                    Key::Named(NamedKey::Enter) if focused || self.model().find_focused => {
                        self.submit()
                    }
                    Key::Named(NamedKey::Escape) => {
                        let mut model = self.model();
                        if model.clear_data.is_some() {
                            model.clear_data = None;
                        } else if model.bookmark_editor.is_some() {
                            model.bookmark_editor = None;
                        } else if model.page_info {
                            model.page_info = false;
                        } else {
                            model.menu = None;
                            model.omnibox_focused = false;
                            model.find_open = false;
                            model.find_focused = false;
                            model.find_count = (0, 0);
                            model.tab_search = false;
                            model.tab_search_query.clear();
                            model.tab_search_sel = None;
                        }
                    }
                    Key::Named(NamedKey::Backspace) if self.model().bookmark_editor.is_some() => {
                        if let Some(editor) = &mut self.model().bookmark_editor {
                            editor.backspace();
                        }
                    }
                    Key::Named(NamedKey::Backspace) if self.model().tab_search => {
                        self.tab_search_backspace()
                    }
                    Key::Named(NamedKey::Backspace) if focused || self.model().find_focused => {
                        self.backspace()
                    }
                    Key::Named(NamedKey::ArrowLeft) if self.model().bookmark_editor.is_some() => {
                        if let Some(editor) = &mut self.model().bookmark_editor {
                            editor.move_cursor(-1);
                        }
                    }
                    Key::Named(NamedKey::ArrowRight) if self.model().bookmark_editor.is_some() => {
                        if let Some(editor) = &mut self.model().bookmark_editor {
                            editor.move_cursor(1);
                        }
                    }
                    Key::Named(NamedKey::ArrowLeft) if alt => self.go_back(),
                    Key::Named(NamedKey::ArrowRight) if alt => self.go_forward(),
                    Key::Named(NamedKey::ArrowLeft) if focused => {
                        let mut model = self.model();
                        model.select_all = false;
                        // A previewed selection is restored to the typed
                        // input before the caret moves in it.
                        if model.suggestion.take().is_some() {
                            model.cursor = model.omnibox.chars().count();
                        } else {
                            model.cursor = model.cursor.saturating_sub(1);
                        }
                    }
                    Key::Named(NamedKey::ArrowRight) if focused => {
                        let mut model = self.model();
                        model.select_all = false;
                        if model.suggestion.take().is_some() {
                            model.cursor = model.omnibox.chars().count();
                        } else if model.cursor == model.omnibox.chars().count() {
                            // Right at the end accepts the inline completion.
                            let rows = model.suggestion_list();
                            if let Some(suffix) = chrome::completion_suffix(&model.omnibox, &rows) {
                                model.omnibox.push_str(&suffix);
                                model.cursor = model.omnibox.chars().count();
                            }
                        } else {
                            model.cursor += 1;
                        }
                    }
                    Key::Named(NamedKey::ArrowDown) if self.model().tab_search => {
                        self.tab_search_move(1)
                    }
                    Key::Named(NamedKey::ArrowUp) if self.model().tab_search => {
                        self.tab_search_move(-1)
                    }
                    Key::Named(NamedKey::ArrowDown) if focused => {
                        let mut model = self.model();
                        let count = model.suggestion_list().len();
                        model.suggestion = chrome::cycle_selection(model.suggestion, count, 1);
                    }
                    Key::Named(NamedKey::ArrowUp) if focused => {
                        let mut model = self.model();
                        let count = model.suggestion_list().len();
                        model.suggestion = chrome::cycle_selection(model.suggestion, count, -1);
                    }
                    Key::Named(NamedKey::End) if focused => {
                        // Restore any preview, go to the end of the input,
                        // and accept the inline completion offered there.
                        let mut model = self.model();
                        model.select_all = false;
                        model.cursor = model.omnibox.chars().count();
                        if model.suggestion.take().is_none() {
                            let rows = model.suggestion_list();
                            if let Some(suffix) = chrome::completion_suffix(&model.omnibox, &rows) {
                                model.omnibox.push_str(&suffix);
                                model.cursor = model.omnibox.chars().count();
                            }
                        }
                    }
                    Key::Named(NamedKey::F5) => self.reload_or_stop(),
                    Key::Named(NamedKey::F11) => self.toggle_fullscreen(),
                    Key::Named(NamedKey::Delete) if ctrl && shift => {
                        let mut model = self.model();
                        model.clear_data = Some(chrome::ClearData::new());
                        model.menu = None;
                        model.submenu = None;
                    }
                    Key::Named(NamedKey::Tab) if ctrl && shift => self.shortcut("prev"),
                    Key::Named(NamedKey::Tab) if ctrl => self.shortcut("next"),
                    Key::Character(text)
                        if ctrl
                            && !shift
                            && matches!(
                                text.as_str(),
                                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
                            ) =>
                    {
                        let digit = text.parse::<usize>().unwrap_or(1);
                        let count = self.model().tabs.len();
                        if count > 0 {
                            let index = if digit == 9 { count - 1 } else { digit - 1 };
                            self.select_tab(index);
                        }
                    }
                    Key::Character(text) if ctrl && shift && text.eq_ignore_ascii_case("n") => {
                        spawn_window(true)
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("n") => {
                        spawn_window(false)
                    }
                    Key::Character(text) if ctrl && shift && text.eq_ignore_ascii_case("o") => {
                        self.load_in_active("mithu://bookmarks")
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("s") => {
                        self.save_active_page()
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("g") => {
                        if self.model().find_open {
                            self.find_next();
                        } else {
                            self.shortcut("find");
                        }
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("p") => {
                        self.shortcut("print")
                    }
                    Key::Character(text) if ctrl && shift && text.eq_ignore_ascii_case("i") => {
                        self.shortcut("devtools")
                    }
                    Key::Character(text) if ctrl && shift && text.eq_ignore_ascii_case("t") => {
                        self.reopen_closed_tab()
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("t") => {
                        self.shortcut("new")
                    }
                    Key::Character(text) if ctrl && (text == "+" || text == "=") => {
                        self.zoom_step(1)
                    }
                    Key::Character(text) if ctrl && (text == "-" || text == "_") => {
                        self.zoom_step(-1)
                    }
                    Key::Character(text) if ctrl && text == "0" => self.zoom_step(0),
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("w") => {
                        self.shortcut("close")
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("l") => {
                        self.shortcut("location")
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("r") => {
                        self.shortcut("reload")
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("f") => {
                        self.shortcut("find")
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("d") => {
                        self.toggle_bookmark()
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("b") => {
                        self.shortcut("bookmarks")
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("h") => {
                        self.shortcut("history")
                    }
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("j") => {
                        self.shortcut("downloads")
                    }
                    Key::Character(text) if ctrl && text == "," => self.shortcut("settings"),
                    Key::Character(text) if ctrl && text.eq_ignore_ascii_case("a") && focused => {
                        self.model().select_all = true;
                    }
                    Key::Character(text)
                        if self.model().bookmark_editor.is_some() && !ctrl && !alt =>
                    {
                        let mut model = self.model();
                        if let Some(editor) = &mut model.bookmark_editor {
                            for ch in text.chars() {
                                editor.insert(ch);
                            }
                        }
                    }
                    Key::Character(text) if self.model().tab_search && !ctrl && !alt => {
                        self.tab_search_type(&text);
                    }
                    Key::Character(text)
                        if (focused || self.model().find_focused) && !ctrl && !alt =>
                    {
                        for ch in text.chars() {
                            self.insert_char(ch);
                        }
                    }
                    Key::Named(NamedKey::Space) if self.model().bookmark_editor.is_some() => {
                        if let Some(editor) = &mut self.model().bookmark_editor {
                            editor.insert(' ');
                        }
                    }
                    Key::Named(NamedKey::Space) if focused => self.insert_char(' '),
                    _ => {
                        let _ = shift;
                    }
                }
                self.request_redraw();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        pump_host();
        self.poll_shared();
        self.relieve_memory_pressure();
        self.maybe_finish(event_loop);
        // Drop the zoom bubble once its deadline passes; the bump
        // makes the dirty check below repaint without it.
        {
            let mut model = self.model();
            if model
                .zoom_until
                .is_some_and(|until| Instant::now() >= until)
            {
                model.zoom_until = None;
                model.generation += 1;
            }
        }
        // Track popup entrances for the frame's slide animation: a
        // change in the open-popup set starts the newest entrance,
        // and while an entrance runs the generation bump keeps the
        // dirty check below repainting it.
        {
            let mut model = self.model();
            let sig = popup_signature(&model);
            model.popup_since = mithu_ui::frame::popup_transition(
                sig,
                model.popup_sig,
                model.popup_since,
                Instant::now(),
            );
            model.popup_sig = sig;
            if chrome::popup_animating(model.popup_since, Instant::now()) {
                model.generation += 1;
            }
        }
        // Repaint when something changed the model (a WebKit callback,
        // the popup-entrance tracking above) and otherwise sleep: a
        // loading tab alone does not need a 60 Hz repaint.
        // A loading page used to request a redraw on every wake. On Xvfb the
        // present/resize comes back as an expose before `pump_app_events`
        // returns, so the glib poll never blocks and WebKit does not finish
        // the load. The frame has no time-based animation; paint when the
        // model changes. The screenshot timer still wakes through `next_wake`.
        let dirty = self.model().generation != self.painted_generation;
        if dirty {
            self.request_redraw();
        }
        event_loop.set_control_flow(match self.next_wake() {
            Some(wait) => ControlFlow::WaitUntil(Instant::now() + wait),
            None => ControlFlow::Wait,
        });
    }
}

fn on_load(shared: &Mutex<Model>, id: u64, event: PageLoadEvent, url: &str) {
    // Windows reports internal pages in wry's workaround form
    // (`http://mithu.newtab/`); the tab and omnibox keep `mithu://newtab`.
    let normalized = normalize_mithu(url);
    let url = normalized.as_str();
    let mut model = lock(shared);
    let is_active = model.active().is_some_and(|tab| tab.id == id);
    let focused = model.omnibox_focused;
    let current = model
        .tab_mut(id)
        .map(|tab| tab.url.clone())
        .unwrap_or_default();
    let accept = accepts_view_url(&current, url);
    let track = counts_as_navigation(url);
    {
        let Some(tab) = model.tab_mut(id) else {
            return;
        };
        match event {
            PageLoadEvent::Started => {
                if accept && track {
                    tab.url = url.to_string();
                    tab.loading = true;
                    if !is_internal_page(url) {
                        tab.favicon = None;
                    }
                }
            }
            PageLoadEvent::Finished if accept => {
                if track {
                    tab.url = url.to_string();
                    if is_internal_page(url) {
                        tab.favicon = page_favicon(url, &tab.title);
                    }
                }
                tab.loading = false;
                tab.loaded = true;
                if track && !tab.bench_reported && mithu_host::bench_enabled() {
                    tab.bench_reported = true;
                    mithu_host::bench_report_loaded(url);
                }
            }
            PageLoadEvent::Finished => {}
        }
    }
    if !accept || !track {
        return;
    }
    if is_active && !focused {
        model.omnibox = url.to_string();
    }
    if matches!(event, PageLoadEvent::Started) && model.load_started.is_none() {
        model.load_started = Some(Instant::now());
    }
    if matches!(event, PageLoadEvent::Finished) {
        if url.starts_with("http") && !model.visits.iter().any(|visit| visit == url) {
            model.visits.push(url.to_string());
            let title = model
                .tab_mut(id)
                .map(|tab| tab.title.clone())
                .unwrap_or_default();
            model.prefs.remember(url, &title);
            mithu_ui::pages::save(&mithu_ui::pages::path(), &model.prefs);
        }
        if is_active && model.load_ms.is_none() {
            let started = model.load_started.unwrap_or_else(Instant::now);
            model.load_ms = Some(started.elapsed().as_millis());
            model.settled = true;
        }
    }
}

/// Settings actions are `mithu://do` or `mithu://do?...`. A prefix check
/// would also swallow `mithu://downloads`.
fn is_page_command(url: &str) -> bool {
    let Some(rest) = url.trim().strip_prefix("mithu://do") else {
        return false;
    };
    rest.is_empty() || rest.starts_with('?') || rest.starts_with('/')
}

/// `mithu://` and `about:` documents. `about:blank` is the empty webview.
fn is_internal_page(url: &str) -> bool {
    let url = url.trim();
    url.starts_with("mithu://") || (url.starts_with("about:") && !url.starts_with("about:blank"))
}

/// `load_html` reports `about:blank`. That must not replace a `mithu://` URL.
fn is_placeholder(url: &str) -> bool {
    let url = url.trim();
    url.is_empty()
        || url == "about:blank"
        || url.starts_with("about:blank")
        || url.starts_with("data:")
        || url.starts_with("blob:")
        || url.starts_with("file:")
}

fn counts_as_navigation(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mithu://")
}

/// Keep the internal URL when the view reports the blank document it used
/// to load those pages with.
fn accepts_view_url(current: &str, incoming: &str) -> bool {
    !(is_internal_page(current) && is_placeholder(incoming))
}

fn page_favicon(url: &str, title: &str) -> Option<(u32, u32, Vec<u8>)> {
    if !is_internal_page(url) {
        return None;
    }
    mithu_ui::pages::favicon_rgba(title)
}

fn mithu_scheme_response(
    shared: &Mutex<Model>,
    request: wry::http::Request<Vec<u8>>,
) -> wry::http::Response<Cow<'static, [u8]>> {
    let uri = request.uri().to_string();
    let (prefs, tasks) = {
        let model = shared.lock().unwrap_or_else(|poison| poison.into_inner());
        let tasks = model
            .tabs
            .iter()
            .map(|tab| (tab.title.clone(), tab.url.clone(), tab.group))
            .collect();
        (model.prefs.clone(), tasks)
    };
    mithu_ui::pages::set_tasks(tasks);
    let spec = normalize_mithu(&uri);
    if let Some(document) = mithu_ui::pages::open(&spec, &prefs, env!("MITHU_VERSION")) {
        return html_response(document.html);
    }
    wry::http::Response::builder()
        .status(404)
        .header(wry::http::header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Cow::Borrowed(&b"not found"[..]))
        .unwrap_or_else(|_| empty_response())
}

fn html_response(html: String) -> wry::http::Response<Cow<'static, [u8]>> {
    wry::http::Response::builder()
        .status(200)
        .header(wry::http::header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(Cow::Owned(html.into_bytes()))
        .unwrap_or_else(|_| empty_response())
}

fn empty_response() -> wry::http::Response<Cow<'static, [u8]>> {
    wry::http::Response::new(Cow::Owned(Vec::new()))
}

/// The URL to hand the webview for an internal document.
///
/// wry applies its custom-protocol workaround (`mithu://newtab` becomes
/// `http://mithu.newtab/`) only for the builder's initial URL, not for
/// `WebView::load_url`, which on Windows calls WebView2 `Navigate`
/// directly. `Navigate("mithu://newtab")` fails there because WebView2
/// has no such scheme, leaving a blank near-black page. Load the
/// workaround form ourselves on Windows; the scheme handler's filter
/// matches `http://mithu.*` and [`normalize_mithu`] maps it back.
/// Linux/macOS webviews know the scheme natively.
fn webview_load_url(url: &str) -> String {
    #[cfg(any(target_os = "windows", target_os = "android"))]
    {
        mithu_workaround_url(url)
    }
    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        url.to_string()
    }
}

fn mithu_workaround_url(url: &str) -> String {
    let Some(rest) = url.strip_prefix("mithu://") else {
        return url.to_string();
    };
    if rest.is_empty() {
        return "http://mithu.newtab/".to_string();
    }
    // `mithu://settings/autofill` -> `http://mithu.settings/autofill`;
    // a bare page needs a path so the host parses as `mithu.<page>`.
    let (host, tail) = match rest.find(['/', '?', '#']) {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, "/"),
    };
    format!("http://mithu.{host}{tail}")
}

/// WebKit and WebView2 sometimes rewrite `mithu://downloads` before the
/// handler sees it. Map those forms back to the document URL.
fn normalize_mithu(uri: &str) -> String {
    let (path, suffix) = match uri.find(['?', '#']) {
        Some(at) => (&uri[..at], &uri[at..]),
        None => (uri, ""),
    };
    if let Some(rest) = path
        .strip_prefix("http://mithu.")
        .or_else(|| path.strip_prefix("https://mithu."))
    {
        return format!("mithu://{}{suffix}", rest.trim_end_matches('/'));
    }
    if let Some(rest) = path.strip_prefix("mithu://") {
        let rest = rest.trim_end_matches('/');
        let rest = if rest.is_empty() { "newtab" } else { rest };
        return format!("mithu://{rest}{suffix}");
    }
    uri.to_string()
}

/// A signature of the model's open-popup set, for entrance
/// tracking: any change means a different popup (or none) is now
/// the one that most recently opened.
fn popup_signature(model: &Model) -> u64 {
    mithu_ui::frame::PopupSet {
        menu: model.menu.is_some(),
        tab_search: model.tab_search,
        extensions: model.extensions,
        profile: model.profile,
        downloads: model.downloads_open,
        page_info: model.page_info,
        bookmark_editor: model.bookmark_editor.is_some(),
        group_editor: model.group_editor,
        permission: false,
        suggestions: model.omnibox_focused && !model.suggestion_list().is_empty(),
    }
    .signature()
}

fn on_ipc(shared: &Mutex<Model>, id: u64, body: &str) {
    let Some(kind) = json_field(body, "kind") else {
        return;
    };
    let mut model = lock(shared);
    if model.active().is_some_and(|tab| tab.id != id) && kind != "key" {
        return;
    }
    match kind.as_str() {
        "status" => {
            model.link_status = json_field(body, "status").unwrap_or_default();
        }
        "key" => {
            if let Some(key) = json_field(body, "key") {
                model.navigate = Some(format!("key:{key}"));
            }
        }
        "findcount" => {
            if model.find_open {
                let total = json_field(body, "total")
                    .and_then(|text| text.parse::<u32>().ok())
                    .unwrap_or(0);
                model.find_count = if total == 0 {
                    (0, 0)
                } else {
                    (model.find_count.0.min(total), total)
                };
            }
        }
        "context" => {
            let link = json_field(body, "link").unwrap_or_default();
            let image = json_field(body, "image").unwrap_or_default();
            let x = json_field(body, "x")
                .and_then(|value| value.parse::<f32>().ok())
                .unwrap_or(0.0);
            let y = json_field(body, "y")
                .and_then(|value| value.parse::<f32>().ok())
                .unwrap_or(0.0);
            model.context_event = Some((x, y, link, image));
        }
        _ => {}
    }
}

/// Lock the model from a WebKit callback. Every callback locks to change
/// something, so this also marks the frame dirty.
/// Write the bookmark mirror back to prefs and save. The mirror
/// predates folders: an entry already stored keeps its folder, a new
/// one lands on the bar. (Star toggles used to mutate only the mirror,
/// so they vanished at the next prefs sync.)
fn persist_bookmarks(model: &mut Model) {
    let mirror = model.bookmarks.clone();
    mithu_ui::frame::persist_bookmarks(&mut model.prefs, &mirror);
}

fn lock(shared: &Mutex<Model>) -> std::sync::MutexGuard<'_, Model> {
    let mut model = shared.lock().unwrap_or_else(|poison| poison.into_inner());
    model.generation = model.generation.wrapping_add(1);
    model
}

/// The tab context menu for the tab it was summoned on: the Pin
/// row reads Pin or Unpin after that tab's current state.
fn tab_menu_rows(model: &Model) -> Vec<mithu_ui::menus::Row> {
    let pinned = model
        .menu_tab
        .and_then(|index| model.tabs.get(index))
        .is_some_and(|tab| tab.pinned);
    mithu_ui::menus::tab_menu_for(pinned)
}

fn menu_labels(model: &Model) -> Vec<String> {
    if model.menu.is_none() {
        return Vec::new();
    }
    let zoom = (model.prefs.zoom * 100.0).round() as u32;
    let rows = if model.menu_name == "tab" {
        tab_menu_rows(model)
    } else {
        mithu_ui::menus::rows_named(&model.menu_name)
    };
    mithu_ui::menus::labels(&rows, zoom)
}

fn parse_size(value: &str) -> Option<(f32, f32)> {
    let (w, h) = value.split_once([',', 'x'])?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn chrome_top(bookmarks: bool, scale: f32) -> f32 {
    chrome::chrome_height(bookmarks, scale)
}

fn json_field(body: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{key}\":\"");
    let start = body.find(&pattern)? + pattern.len();
    let rest = &body[start..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else if ch == '"' {
            break;
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn js_string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn profile_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
        })
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("mithu-mini");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn downloads_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = home.join("Downloads");
    if std::fs::create_dir_all(&dir).is_ok() {
        dir
    } else {
        std::env::temp_dir()
    }
}

fn suggested_name(url: &str, path: &Path) -> String {
    if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
        if !name.is_empty() && name != "download" {
            return sanitize(name);
        }
    }
    let trimmed = url.split('?').next().unwrap_or(url);
    let name = trimmed.rsplit('/').next().filter(|name| !name.is_empty());
    sanitize(name.unwrap_or("download"))
}

fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | ' ') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        "download".into()
    } else {
        cleaned.to_string()
    }
}

fn unique_download(name: &str) -> PathBuf {
    let dir = downloads_dir();
    let direct = dir.join(name);
    if !direct.exists() {
        return direct;
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("download");
    let ext = path.extension().and_then(|ext| ext.to_str());
    for index in 1..1000 {
        let candidate = match ext {
            Some(ext) => dir.join(format!("{stem}-{index}.{ext}")),
            None => dir.join(format!("{stem}-{index}")),
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(name)
}

fn rss_kb() -> u64 {
    let Ok(text) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest
                .split_whitespace()
                .next()
                .unwrap_or("0")
                .parse()
                .unwrap_or(0);
        }
    }
    0
}

fn capture_root(path: &Path) -> bool {
    std::process::Command::new("import")
        .args(["-window", "root", &path.display().to_string()])
        .status()
        .is_ok_and(|status| status.success())
}

const INIT_SCRIPT: &str = r#"(function () {
  function send(payload) {
    try { window.ipc.postMessage(JSON.stringify(payload)); } catch (e) {}
  }
  document.addEventListener("mouseover", function (event) {
    var node = event.target && event.target.closest ? event.target.closest("a[href]") : null;
    send({ kind: "status", status: node ? node.href : "" });
  }, true);
  document.addEventListener("mouseout", function (event) {
    var node = event.target && event.target.closest ? event.target.closest("a[href]") : null;
    if (node) send({ kind: "status", status: "" });
  }, true);
  document.addEventListener("contextmenu", function (event) {
    var target = event.target;
    var linkNode = target && target.closest ? target.closest("a[href]") : null;
    var imageNode = target && target.closest ? target.closest("img") : null;
    var selection = "";
    try { selection = String(window.getSelection() || ""); } catch (e) {}
    send({
      kind: "context",
      link: linkNode ? linkNode.href : "",
      image: imageNode ? (imageNode.currentSrc || imageNode.src || "") : "",
      selection: selection,
      x: String(event.clientX * (window.devicePixelRatio || 1)),
      y: String(event.clientY * (window.devicePixelRatio || 1))
    });
    // The frame paints Mithu's own menu for the reported target; keep
    // the webview's native menu from appearing over it.
    event.preventDefault();
  }, true);
  window.addEventListener("keydown", function (event) {
    if (!event.ctrlKey && !event.metaKey) return;
    var key = event.key.toLowerCase();
    var name = null;
    if (key === "t" && event.shiftKey) name = "reopen";
    else if (key === "t") name = "new";
    else if (key === "w") name = "close";
    else if (key === "l") name = "location";
    else if (key === "r") name = "reload";
    else if (key === "f") name = "find";
    else if (key === "d") name = "bookmark";
    else if (key === "b") name = "bookmarks";
    else if (key === "h") name = "history";
    else if (key === "j") name = "downloads";
    else if (key === "=" || key === "+") name = "zoomin";
    else if (key === "-") name = "zoomout";
    else if (key === "0") name = "zoomreset";
    else if (event.key === ",") name = "settings";
    else if (key === "tab" && event.shiftKey) name = "prev";
    else if (key === "tab") name = "next";
    if (!name) return;
    event.preventDefault();
    send({ kind: "key", key: name });
  }, true);
})();"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_name_prefers_the_url_leaf() {
        assert_eq!(
            suggested_name("https://example.com/files/a b.txt?x=1", Path::new("")),
            "a b.txt"
        );
        assert_eq!(
            suggested_name("https://example.com/", Path::new("report.pdf")),
            "report.pdf"
        );
    }

    #[test]
    fn embedded_version_is_version_md() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../VERSION.md");
        let text = std::fs::read_to_string(path).expect("VERSION.md");
        let want = text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with('#'))
            .expect("version line");
        assert_eq!(env!("MITHU_VERSION"), want);
    }

    #[test]
    fn x11_display_number_and_cookie() {
        assert_eq!(x11_display_number(":1"), Some(1));
        assert_eq!(x11_display_number("localhost:95.0"), Some(95));
        assert!(x11_display_number("no-colon").is_none());
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&256u16.to_be_bytes());
        bytes.extend_from_slice(&1u16.to_be_bytes());
        bytes.push(b'h');
        bytes.extend_from_slice(&1u16.to_be_bytes());
        bytes.push(b'1');
        let name = b"MIT-MAGIC-COOKIE-1";
        bytes.extend_from_slice(&(name.len() as u16).to_be_bytes());
        bytes.extend_from_slice(name);
        bytes.extend_from_slice(&4u16.to_be_bytes());
        bytes.extend_from_slice(&[9, 8, 7, 6]);
        assert_eq!(find_mit_cookie(&bytes, "1").as_deref(), Some(&[9, 8, 7, 6][..]));
        assert!(find_mit_cookie(&bytes, "2").is_none());
    }

    #[test]
    fn internal_url_survives_a_blank_commit() {
        assert!(is_page_command("mithu://do?op=set"));
        assert!(is_page_command("mithu://do"));
        assert!(!is_page_command("mithu://downloads"));
        assert!(!is_page_command("mithu://downloads?q=a"));
        assert!(!accepts_view_url("mithu://downloads", "about:blank"));
        assert!(accepts_view_url("mithu://downloads", "mithu://downloads"));
        assert!(accepts_view_url(
            "https://example.com/",
            "https://example.com/"
        ));
        assert_eq!(normalize_mithu("mithu://downloads/"), "mithu://downloads");
        assert_eq!(
            normalize_mithu("mithu://downloads?q=a"),
            "mithu://downloads?q=a"
        );
        assert_eq!(
            normalize_mithu("http://mithu.downloads/"),
            "mithu://downloads"
        );
        // Windows loads internal pages in wry's workaround form; the
        // handler and the tab URL map it back to `mithu://`.
        assert_eq!(mithu_workaround_url("mithu://newtab"), "http://mithu.newtab/");
        assert_eq!(
            mithu_workaround_url("mithu://settings/autofill"),
            "http://mithu.settings/autofill"
        );
        assert_eq!(
            mithu_workaround_url("mithu://downloads?q=a"),
            "http://mithu.downloads?q=a"
        );
        assert_eq!(
            mithu_workaround_url("https://example.com/"),
            "https://example.com/"
        );
        assert_eq!(
            normalize_mithu(&mithu_workaround_url("mithu://newtab")),
            "mithu://newtab"
        );
        assert_eq!(
            normalize_mithu(&mithu_workaround_url("mithu://settings/autofill")),
            "mithu://settings/autofill"
        );
        let icon = page_favicon("mithu://downloads", "Downloads").expect("downloads icon");
        let history = page_favicon("mithu://history", "History").expect("history icon");
        assert_ne!(icon.2, history.2);
        assert!(page_favicon("mithu://newtab", "New Tab").is_none());
    }

    #[test]
    fn ipc_status_field_unescapes() {
        let body = r#"{"kind":"status","status":"https://example.com/a"}"#;
        assert_eq!(json_field(body, "kind").as_deref(), Some("status"));
        assert_eq!(
            json_field(body, "status").as_deref(),
            Some("https://example.com/a")
        );
    }
}
