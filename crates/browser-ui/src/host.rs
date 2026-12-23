//! Optional adapter for a platform event loop. Use one instance per window.
use crate::{Action, Command, Draw, Frame, Id, Page, Ui};

pub trait Host {
    fn command(&mut self, cmd: Command);
    /// Paint in order, compositing Draw::Surface at its position in the list.
    fn present(&mut self, ops: &[Draw]);
    /// Coordinates are relative to the content surface.
    fn page_tap(&mut self, tab: Id, x: f32, y: f32);
    fn text_input(&mut self, enabled: bool);
}

pub struct Window<H> {
    ui: Ui,
    focus: crate::Focus,
    host: H,
    frame: Frame,
    width: f32,
    height: f32,
}
impl<H: Host> Window<H> {
    pub fn new(mut host: H, width: f32, height: f32) -> Self {
        let ui = Ui::default();
        host.command(Command::Create(ui.active()));
        host.command(Command::Activate(ui.active()));
        let mut window = Self {
            ui,
            focus: Default::default(),
            host,
            frame: Frame::default(),
            width,
            height,
        };
        window.redraw();
        window
    }
    pub fn set_profile(&mut self, p: crate::Profile) {
        self.focus.reset();
        let was = self.ui.editing().is_some();
        self.ui.set_profile(p);
        if was && self.ui.editing().is_none() {
            self.host.text_input(false)
        }
        self.redraw();
    }
    pub fn ui(&self) -> &Ui {
        &self.ui
    }
    pub fn host(&self) -> &H {
        &self.host
    }
    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width;
        self.height = height;
        self.redraw();
    }
    pub fn redraw(&mut self) {
        self.frame = self.ui.frame(self.width, self.height);
        self.focus.paint(&mut self.frame, self.ui.dark);
        self.host.present(&self.frame.ops);
    }
    pub fn animation_tick(&mut self, elapsed_ms: u64) -> bool {
        let busy = self.ui.animation_tick(elapsed_ms);
        if busy {
            self.redraw()
        }
        busy
    }
    pub fn update(&mut self, id: Id, page: Page) {
        if self.ui.update(id, page) {
            self.redraw()
        }
    }
    pub fn focus_next(&mut self, reverse: bool) {
        self.focus.advance(&self.frame, reverse);
        self.redraw()
    }
    pub fn activate_focus(&mut self) {
        let a = self.focus.target(&self.frame).unwrap_or(Action::Submit);
        self.action(a)
    }
    pub fn move_cursor(&mut self, delta: i32) {
        self.ui.move_cursor(delta);
        self.redraw()
    }
    pub fn action(&mut self, a: Action) {
        self.focus.reset();
        let was = self.ui.editing().is_some();
        for cmd in self.ui.dispatch(a) {
            self.host.command(cmd);
        }
        if a == Action::New && self.width >= 740. {
            self.ui.dispatch(Action::Address);
        }
        let now = self.ui.editing().is_some();
        if was != now {
            self.host.text_input(now)
        }
        self.redraw();
    }
    pub fn tap(&mut self, x: f32, y: f32) {
        if let Some(a) = self.frame.hit(x, y) {
            self.action(a);
            return;
        }
        let content = self.frame.page;
        if self.ui.editing().is_some() {
            self.action(Action::Dismiss)
        }
        if let Some(r) = content.filter(|r| r.contains(x, y)) {
            self.host.page_tap(self.ui.active(), x - r.0, y - r.1)
        }
    }
    pub fn committed_text(&mut self, s: &str) {
        self.ui.insert(s);
        self.redraw()
    }
    pub fn replace_text(&mut self, s: &str) {
        self.ui.replace(s);
        self.redraw()
    }
    pub fn backspace(&mut self) {
        self.ui.backspace();
        self.redraw()
    }
}
