//! Right-click menu for text fields (Cut / Copy / Paste / Select all).
//!
//! egui has no built-in context menu for `TextEdit`, and it cannot read the clipboard on demand
//! (paste only arrives as a keyboard event), so the menu reads it with `arboard` directly.

use std::ops::Range;

use eframe::egui::{self, text::CCursor, text::CCursorRange, text::CharIndex, text_edit::TextEditState};

#[derive(Debug, Clone, Default)]
pub struct Labels {
    pub cut: String,
    pub copy: String,
    pub paste: String,
    pub select_all: String,
}

/// Byte range of the char range `chars` in `s`.
fn byte_range(s: &str, chars: &Range<usize>) -> Range<usize> {
    let b = |c: usize| s.char_indices().nth(c).map(|(i, _)| i).unwrap_or(s.len());
    b(chars.start)..b(chars.end)
}

/// Replace the chars in `chars` with `with`; returns the char index right after the insertion.
pub fn replace(text: &mut String, chars: Range<usize>, with: &str) -> usize {
    let n = text.chars().count();
    let chars = chars.start.min(n)..chars.end.min(n).max(chars.start.min(n));
    let bytes = byte_range(text, &chars);
    // single-line fields: keep pasted text on one line
    text.replace_range(bytes, with);
    chars.start + with.chars().count()
}

pub fn single_line(s: &str) -> String {
    s.replace("\r\n", " ").replace(['\n', '\r', '\t'], " ")
}

fn read_clipboard() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

/// Attach the menu to a `TextEdit` response. `multiline` keeps newlines when pasting.
pub fn attach(resp: &egui::Response, text: &mut String, labels: &Labels, multiline: bool) {
    let ctx = resp.ctx.clone();
    let id = resp.id;
    resp.context_menu(|ui| {
        let n = text.chars().count();
        let sel = TextEditState::load(&ctx, id)
            .and_then(|s| s.cursor.char_range())
            .map(|r| {
                let r = r.as_sorted_char_range();
                r.start.0..r.end.0
            })
            .unwrap_or(n..n);
        let selected: String = text.chars().skip(sel.start).take(sel.end - sel.start).collect();
        let mut new_cursor = None;
        if ui.add_enabled(!selected.is_empty(), egui::Button::new(&labels.cut)).clicked() {
            ctx.copy_text(selected.clone());
            new_cursor = Some(replace(text, sel.clone(), ""));
            ui.close();
        }
        if ui.add_enabled(!selected.is_empty(), egui::Button::new(&labels.copy)).clicked() {
            ctx.copy_text(selected.clone());
            ui.close();
        }
        if ui.button(&labels.paste).clicked() {
            if let Some(clip) = read_clipboard() {
                let clip = if multiline { clip } else { single_line(&clip) };
                new_cursor = Some(replace(text, sel.clone(), &clip));
            }
            ui.close();
        }
        if ui.add_enabled(n > 0, egui::Button::new(&labels.select_all)).clicked() {
            let mut st = TextEditState::load(&ctx, id).unwrap_or_default();
            st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(CharIndex(0)), CCursor::new(CharIndex(n)))));
            st.store(&ctx, id);
            ctx.memory_mut(|m| m.request_focus(id));
            ui.close();
        }
        if let Some(pos) = new_cursor {
            let mut st = TextEditState::load(&ctx, id).unwrap_or_default();
            st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(CharIndex(pos)))));
            st.store(&ctx, id);
            ctx.memory_mut(|m| m.request_focus(id));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_handles_unicode_and_ranges() {
        let mut s = "Купить молоко".to_string();
        assert_eq!(replace(&mut s, 7..13, "хлеб"), 11);
        assert_eq!(s, "Купить хлеб");
        let mut s = "牛奶".to_string();
        assert_eq!(replace(&mut s, 2..2, " !1"), 5);
        assert_eq!(s, "牛奶 !1");
        let mut s = "abc".to_string();
        assert_eq!(replace(&mut s, 1..99, ""), 1);
        assert_eq!(s, "a");
        assert_eq!(single_line("a\r\nb\nc\td"), "a b c d");
    }
}
