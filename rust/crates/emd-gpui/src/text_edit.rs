use gpui_kit::{
    AnyElement, Hsla, IntoElement, KeyDownEvent, ParentElement, Styled, div, px,
};

/// UTF-8 safe single-line/multi-line text buffer with cursor, selection anchor,
/// arrow-key/Home/End/Ctrl+Arrow navigation, and inline GPUI caret rendering.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextEditBuffer {
    pub text: String,
    pub cursor: usize,
    pub anchor: Option<usize>,
}

impl TextEditBuffer {
    pub fn new(text: String) -> Self {
        let cursor = text.len();
        Self {
            text,
            cursor,
            anchor: None,
        }
    }

    pub fn set_text(&mut self, text: String) {
        self.text = text;
        self.cursor = self.text.len();
        self.anchor = None;
    }

    fn clamp_boundary(&self, idx: usize) -> usize {
        let mut i = idx.min(self.text.len());
        while i > 0 && !self.text.is_char_boundary(i) {
            i -= 1;
        }
        i
    }

    fn prev_char_boundary(&self, idx: usize) -> usize {
        let idx = self.clamp_boundary(idx);
        if idx == 0 {
            return 0;
        }
        let mut i = idx - 1;
        while i > 0 && !self.text.is_char_boundary(i) {
            i -= 1;
        }
        i
    }

    fn next_char_boundary(&self, idx: usize) -> usize {
        let idx = self.clamp_boundary(idx);
        if idx >= self.text.len() {
            return self.text.len();
        }
        let ch_len = self.text[idx..]
            .chars()
            .next()
            .map_or(1, char::len_utf8);
        (idx + ch_len).min(self.text.len())
    }

    fn is_word_char(c: char) -> bool {
        c.is_alphanumeric() || c == '_' || c == '-'
    }

    fn word_left_boundary(&self, idx: usize) -> usize {
        let mut i = self.clamp_boundary(idx);
        // Step backward over whitespace/punctuation first, then backward over word chars.
        while i > 0 {
            let prev = self.prev_char_boundary(i);
            let ch = self.text[prev..i].chars().next().unwrap_or(' ');
            if Self::is_word_char(ch) {
                break;
            }
            i = prev;
        }
        while i > 0 {
            let prev = self.prev_char_boundary(i);
            let ch = self.text[prev..i].chars().next().unwrap_or(' ');
            if !Self::is_word_char(ch) {
                break;
            }
            i = prev;
        }
        i
    }

    fn word_right_boundary(&self, idx: usize) -> usize {
        let mut i = self.clamp_boundary(idx);
        let len = self.text.len();
        // Step forward over current word chars, then over whitespace/punctuation.
        while i < len {
            let next = self.next_char_boundary(i);
            let ch = self.text[i..next].chars().next().unwrap_or(' ');
            if !Self::is_word_char(ch) {
                break;
            }
            i = next;
        }
        while i < len {
            let next = self.next_char_boundary(i);
            let ch = self.text[i..next].chars().next().unwrap_or(' ');
            if Self::is_word_char(ch) {
                break;
            }
            i = next;
        }
        i
    }

    pub fn selection_range(&self) -> Option<(usize, usize)> {
        let a = self.clamp_boundary(self.anchor?);
        let b = self.clamp_boundary(self.cursor);
        if a == b {
            None
        } else {
            Some((a.min(b), a.max(b)))
        }
    }

    pub fn selected_text(&self) -> Option<&str> {
        let (lo, hi) = self.selection_range()?;
        Some(&self.text[lo..hi])
    }

    pub fn byte_to_utf16(&self, byte_idx: usize) -> usize {
        let clamped = self.clamp_boundary(byte_idx);
        self.text[..clamped].encode_utf16().count()
    }

    pub fn utf16_to_byte(&self, utf16_idx: usize) -> usize {
        let mut units = 0usize;
        for (byte_idx, ch) in self.text.char_indices() {
            if units >= utf16_idx {
                return byte_idx;
            }
            units += ch.len_utf16();
        }
        self.text.len()
    }

    pub fn selected_utf16_range(&self) -> std::ops::Range<usize> {
        if let Some((lo, hi)) = self.selection_range() {
            self.byte_to_utf16(lo)..self.byte_to_utf16(hi)
        } else {
            let u = self.byte_to_utf16(self.cursor);
            u..u
        }
    }

    pub fn text_for_utf16_range(
        &self,
        range: std::ops::Range<usize>,
    ) -> (String, std::ops::Range<usize>) {
        let lo_b = self.utf16_to_byte(range.start);
        let hi_b = self.utf16_to_byte(range.end).max(lo_b);
        let adj = self.byte_to_utf16(lo_b)..self.byte_to_utf16(hi_b);
        (self.text[lo_b..hi_b].to_string(), adj)
    }

    pub fn replace_utf16_range(
        &mut self,
        range: Option<std::ops::Range<usize>>,
        new_text: &str,
    ) {
        let (lo, hi) = if let Some(r) = range {
            let a = self.utf16_to_byte(r.start);
            let b = self.utf16_to_byte(r.end).max(a);
            (a, b)
        } else if let Some((a, b)) = self.selection_range() {
            (a, b)
        } else {
            let c = self.clamp_boundary(self.cursor);
            (c, c)
        };
        self.text.replace_range(lo..hi, new_text);
        self.cursor = lo + new_text.len();
        self.anchor = None;
    }

    fn set_cursor(&mut self, next: usize, shift: bool) {
        let cur = self.clamp_boundary(self.cursor);
        let next = self.clamp_boundary(next);
        if shift {
            if self.anchor.is_none() {
                self.anchor = Some(cur);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = next;
    }

    pub fn move_left(&mut self, shift: bool) {
        if !shift && let Some((lo, _)) = self.selection_range() {
            self.anchor = None;
            self.cursor = lo;
            return;
        }
        let next = self.prev_char_boundary(self.cursor);
        self.set_cursor(next, shift);
    }

    pub fn move_right(&mut self, shift: bool) {
        if !shift && let Some((_, hi)) = self.selection_range() {
            self.anchor = None;
            self.cursor = hi;
            return;
        }
        let next = self.next_char_boundary(self.cursor);
        self.set_cursor(next, shift);
    }

    pub fn move_word_left(&mut self, shift: bool) {
        let next = self.word_left_boundary(self.cursor);
        self.set_cursor(next, shift);
    }

    pub fn move_word_right(&mut self, shift: bool) {
        let next = self.word_right_boundary(self.cursor);
        self.set_cursor(next, shift);
    }

    pub fn move_home(&mut self, shift: bool) {
        self.set_cursor(0, shift);
    }

    pub fn move_end(&mut self, shift: bool) {
        let len = self.text.len();
        self.set_cursor(len, shift);
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.cursor = self.text.len();
    }

    pub fn delete_selection(&mut self) -> bool {
        let Some((lo, hi)) = self.selection_range() else {
            self.anchor = None;
            return false;
        };
        self.text.replace_range(lo..hi, "");
        self.cursor = lo;
        self.anchor = None;
        true
    }

    pub fn insert_str(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        self.delete_selection();
        let at = self.clamp_boundary(self.cursor);
        self.text.insert_str(at, s);
        self.cursor = at + s.len();
        self.anchor = None;
    }

    pub fn backspace(&mut self, word: bool) {
        if self.delete_selection() {
            return;
        }
        let cur = self.clamp_boundary(self.cursor);
        if cur == 0 {
            return;
        }
        let start = if word {
            self.word_left_boundary(cur)
        } else {
            self.prev_char_boundary(cur)
        };
        if start < cur {
            self.text.replace_range(start..cur, "");
            self.cursor = start;
        }
    }

    pub fn delete_forward(&mut self, word: bool) {
        if self.delete_selection() {
            return;
        }
        let cur = self.clamp_boundary(self.cursor);
        if cur >= self.text.len() {
            return;
        }
        let end = if word {
            self.word_right_boundary(cur)
        } else {
            self.next_char_boundary(cur)
        };
        if end > cur {
            self.text.replace_range(cur..end, "");
            self.cursor = cur;
        }
    }

    /// Handles navigation, selection, clipboard, and character input keys.
    /// Returns `true` if the buffer was modified or cursor/selection moved.
    pub fn handle_key_event(
        &mut self,
        ev: &KeyDownEvent,
        clipboard_read: impl FnOnce() -> Option<String>,
        clipboard_write: impl FnOnce(String),
        allow_newline: bool,
    ) -> bool {
        let key = ev.keystroke.key.as_str();
        let cmd = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
        let word = ev.keystroke.modifiers.control || ev.keystroke.modifiers.alt;
        let shift = ev.keystroke.modifiers.shift;

        match key {
            "left" => {
                if word {
                    self.move_word_left(shift);
                } else {
                    self.move_left(shift);
                }
                true
            }
            "right" => {
                if word {
                    self.move_word_right(shift);
                } else {
                    self.move_right(shift);
                }
                true
            }
            "home" => {
                self.move_home(shift);
                true
            }
            "end" => {
                self.move_end(shift);
                true
            }
            "a" if cmd => {
                self.select_all();
                true
            }
            "c" if cmd => {
                if let Some(sel) = self.selected_text() {
                    clipboard_write(sel.to_string());
                } else if !self.text.is_empty() {
                    clipboard_write(self.text.clone());
                }
                false
            }
            "x" if cmd => {
                if let Some(sel) = self.selected_text() {
                    let s = sel.to_string();
                    clipboard_write(s);
                    self.delete_selection();
                    true
                } else {
                    false
                }
            }
            "v" if cmd => {
                if let Some(txt) = clipboard_read() {
                    let cleaned = if allow_newline {
                        txt
                    } else {
                        txt.replace(['\r', '\n'], " ")
                    };
                    self.insert_str(&cleaned);
                    true
                } else {
                    false
                }
            }
            "backspace" => {
                self.backspace(word);
                true
            }
            "delete" => {
                self.delete_forward(word);
                true
            }
            "enter" if allow_newline && shift => {
                self.insert_str("\n");
                true
            }
            "space" if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt => {
                self.insert_str(" ");
                true
            }
            _ => {
                if !ev.keystroke.modifiers.control
                    && !ev.keystroke.modifiers.alt
                    && let Some(ch) = &ev.keystroke.key_char
                    && !ch.is_empty()
                    && ch.chars().all(|c| !c.is_control())
                {
                    self.insert_str(ch);
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Renders the single-line text with optional selection highlight and a vertical caret.
    pub fn render_inline(
        &self,
        font_size: f32,
        text_color: Hsla,
        caret_color: Hsla,
        sel_bg: Hsla,
    ) -> AnyElement {
        let caret_h = (font_size * 1.15).max(11.0);
        let cur = self.clamp_boundary(self.cursor);
        let mk_caret = || div().w(px(1.5)).h(px(caret_h)).bg(caret_color).flex_shrink_0();

        let mut row = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .text_size(px(font_size))
            .text_color(text_color);

        if let Some((lo, hi)) = self.selection_range() {
            let pre = &self.text[..lo];
            let mid = &self.text[lo..hi];
            let post = &self.text[hi..];
            if !pre.is_empty() {
                row = row.child(pre.to_string());
            }
            if cur == lo {
                row = row.child(mk_caret());
            }
            row = row.child(
                div()
                    .bg(sel_bg)
                    .rounded(px(2.0))
                    .child(mid.to_string()),
            );
            if cur >= hi {
                row = row.child(mk_caret());
            }
            if !post.is_empty() {
                row = row.child(post.to_string());
            }
        } else {
            let pre = &self.text[..cur];
            let post = &self.text[cur..];
            if !pre.is_empty() {
                row = row.child(pre.to_string());
            }
            row = row.child(mk_caret());
            if !post.is_empty() {
                row = row.child(post.to_string());
            }
        }
        row.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_and_arrow_keys_edit_anywhere_in_string() {
        let mut buf = TextEditBuffer::new("Processor".to_string());
        assert_eq!(buf.cursor, "Processor".len());

        // User moves to start of "Processor" and types "Payment " -> "Payment Processor"
        buf.move_home(false);
        assert_eq!(buf.cursor, 0);
        buf.insert_str("Payment ");
        assert_eq!(buf.text, "Payment Processor");
        assert_eq!(buf.cursor, "Payment ".len());

        // Move right one char and insert/delete forward
        buf.move_right(false);
        assert_eq!(&buf.text[..buf.cursor], "Payment P");
        buf.delete_forward(false);
        assert_eq!(buf.text, "Payment Pocessor");
        buf.insert_str("r");
        assert_eq!(buf.text, "Payment Processor");
    }

    #[test]
    fn word_navigation_and_selection_edits_safely() {
        let mut buf = TextEditBuffer::new("Add Payment Method".to_string());
        buf.move_word_left(false);
        assert_eq!(&buf.text[..buf.cursor], "Add Payment ");
        buf.move_word_left(true);
        assert_eq!(buf.selected_text(), Some("Payment "));
        buf.insert_str("Card ");
        assert_eq!(buf.text, "Add Card Method");

        buf.select_all();
        assert_eq!(buf.selected_text(), Some("Add Card Method"));
        buf.backspace(false);
        assert_eq!(buf.text, "");
        assert_eq!(buf.cursor, 0);
    }

    #[test]
    fn handles_multibyte_utf8_cursor_and_backspace() {
        let mut buf = TextEditBuffer::new("a→b".to_string());
        buf.move_left(false);
        buf.move_left(false);
        assert_eq!(&buf.text[..buf.cursor], "a");
        buf.delete_forward(false);
        assert_eq!(buf.text, "ab");
        buf.insert_str("—");
        assert_eq!(buf.text, "a—b");
        buf.backspace(false);
        assert_eq!(buf.text, "ab");
    }

    #[test]
    fn utf16_roundtrip_and_ime_range_replace_work_with_emoji() {
        let mut buf = TextEditBuffer::new("Hi 😀!".to_string());
        // 'H'(1) 'i'(1) ' '(1) '😀'(2 UTF-16 units) '!'(1) => total 6 UTF-16 units
        assert_eq!(buf.byte_to_utf16(buf.text.len()), 6);
        let (sub, adj) = buf.text_for_utf16_range(3..5);
        assert_eq!(sub, "😀");
        assert_eq!(adj, 3..5);

        buf.replace_utf16_range(Some(3..5), "🚀");
        assert_eq!(buf.text, "Hi 🚀!");
        assert_eq!(buf.selected_utf16_range(), 5..5);

        buf.replace_utf16_range(None, " world");
        assert_eq!(buf.text, "Hi 🚀 world!");
    }
}
