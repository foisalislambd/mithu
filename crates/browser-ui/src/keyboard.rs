//! Frame-based focus order for keyboard users. A control is identified by action
//! and bounds so an asynchronous refresh cannot silently retarget Enter.
use super::*;
#[derive(Default)]
pub struct Focus(Option<(Rect, Action)>);
impl Focus {
    pub fn reset(&mut self) {
        self.0 = None;
    }
    pub fn target(&self, frame: &Frame) -> Option<Action> {
        self.0
            .filter(|key| frame.hits.contains(key))
            .map(|(_, a)| a)
    }
    pub fn advance(&mut self, frame: &Frame, reverse: bool) {
        let mut seen = Vec::new();
        for &(r, a) in &frame.hits {
            if a == Action::Dismiss && r.3 > 60. {
                continue;
            }
            if seen.iter().any(|&(_, act)| act == a) {
                continue;
            }
            seen.push((r, a));
        }
        if seen.is_empty() {
            self.0 = None;
            return;
        }
        let n = seen.len();
        let pos = seen.iter().position(|k| Some(*k) == self.0);
        let i = if reverse {
            pos.map_or(n - 1, |i| (i + n - 1) % n)
        } else {
            pos.map_or(0, |i| (i + 1) % n)
        };
        self.0 = Some(seen[i]);
    }
    pub fn paint(&self, frame: &mut Frame, dark: bool) {
        if let Some((r, _)) = self.0.filter(|k| frame.hits.contains(k)) {
            let (x, y, u, v) = (r.0 + 2., r.1 + 2., r.0 + r.2 - 2., r.1 + r.3 - 2.);
            frame.ops.push(Draw::Path(
                vec![(x, y), (u, y), (u, v), (x, v), (x, y)],
                if dark { 0x8ee9d7 } else { 0x006454 },
                2.,
            ));
        }
    }
}

impl Ui {
    /// Reorder a tab without changing its stable engine ID.
    pub fn move_tab(&mut self, id: Id, to: usize) -> bool {
        let Some(from) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        if to >= self.tabs.len() || from == to {
            return false;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.pick = None;
        true
    }
    pub fn select_all(&mut self) {
        if self.edit.is_some() {
            self.selected = true;
            self.pick = None;
        }
    }
    pub fn move_cursor(&mut self, delta: i32) {
        if let Some(text) = &self.edit {
            if self.selected {
                self.cursor = if delta < 0 { 0 } else { text.len() };
                self.selected = false;
            } else if delta < 0 {
                self.cursor = text[..self.cursor]
                    .char_indices()
                    .next_back()
                    .map_or(0, |(i, _)| i);
            } else if let Some(c) = text[self.cursor..].chars().next() {
                self.cursor += c.len_utf8()
            }
            self.pick = None;
        }
    }
    pub fn delete_forward(&mut self) {
        if self.selected {
            self.backspace();
            return;
        }
        if let Some(text) = &mut self.edit {
            if self.cursor < text.len() {
                text.remove(self.cursor);
                self.pick = None;
                self.offset = 0;
            }
        }
    }
    pub fn cursor(&self) -> Option<usize> {
        self.edit.as_ref().map(|_| self.cursor)
    }
    pub(crate) fn editor_label(&self) -> String {
        let Some(t) = &self.edit else {
            return String::new();
        };
        if self.selected && !t.is_empty() {
            return t.clone();
        }
        format!("{}│{}", &t[..self.cursor], &t[self.cursor..])
    }
}
