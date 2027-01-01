//! Longer texts with more than one line.

use crate::glib;
use crate::object::{new, Builder, Object, ObjectExt};
use crate::value::{GString, ToValue, Value};
use crate::widget::Widget;
use crate::wire;
use serde_json::json;
use std::cell::{Cell, RefCell};

crate::class! {
    TextBuffer: Object;
    TextView: Widget;
}

/// A place in a text, in characters.
#[derive(Clone, Copy, Eq, Debug)]
pub struct TextIter(i32, Option<i32>);
impl PartialEq for TextIter {
    fn eq(&self, o: &TextIter) -> bool {
        self.0 == o.0
    }
}
impl TextIter {
    fn at(n: i32) -> TextIter {
        TextIter(n, None)
    }
    /// Only for a place that came from `iter_at_line`.
    pub fn forward_to_line_end(&mut self) -> bool {
        self.0 = self.1.unwrap_or(self.0);
        self.1.is_some()
    }
    pub fn offset(&self) -> i32 {
        self.0
    }
    pub fn forward_char(&mut self) -> bool {
        self.0 += 1;
        true
    }
}
pub struct TextMark;

#[derive(Clone, Debug, PartialEq)]
struct Tagged {
    name: String,
    from: i32,
    to: i32,
}
type Tags = RefCell<Vec<Tagged>>;

impl TextBuffer {
    pub fn new(_: Option<()>) -> TextBuffer {
        let b: TextBuffer = new();
        b.set("text", "".to_value());
        b
    }
    fn whole(&self) -> GString {
        self.words("text")
    }
    pub fn char_count(&self) -> i32 {
        self.whole().chars().count() as i32
    }
    pub fn start_iter(&self) -> TextIter {
        TextIter::at(0)
    }
    pub fn end_iter(&self) -> TextIter {
        TextIter::at(self.char_count())
    }
    pub fn bounds(&self) -> (TextIter, TextIter) {
        (self.start_iter(), self.end_iter())
    }
    pub fn iter_at_offset(&self, n: i32) -> TextIter {
        TextIter::at(if n < 0 { self.char_count() } else { n.min(self.char_count()) })
    }
    pub fn iter_at_mark(&self, _: &TextMark) -> TextIter {
        TextIter::at(self.cursor_position())
    }
    pub fn get_insert(&self) -> TextMark {
        TextMark
    }
    pub fn text(&self, a: &TextIter, b: &TextIter, _: bool) -> GString {
        let (a, b) = (a.0.min(b.0).max(0) as usize, a.0.max(b.0).max(0) as usize);
        self.whole().chars().skip(a).take(b - a).collect::<String>().into()
    }
    fn change(&self, t: &str, cursor: i32) {
        let same = !self.set("text", t.to_value());
        self.set("bound", cursor.to_value());
        let moved = self.set("cursor-position", cursor.to_value());
        if !same {
            self.emit("changed", &[]);
        }
        if moved || !same {
            self.show_cursor();
        }
    }
    pub fn set_text(&self, t: &str) {
        self.change(t, t.chars().count() as i32);
    }
    fn splice(&self, from: i32, to: i32, with: &str) {
        let t = self.whole();
        let byte = |n: i32| t.char_indices().nth(n.max(0) as usize).map_or(t.len(), |c| c.0);
        let out = format!("{}{with}{}", &t[..byte(from)], &t[byte(to)..]);
        self.change(&out, from + with.chars().count() as i32);
    }
    pub fn insert(&self, at: &mut TextIter, t: &str) {
        let c = self.cursor_position();
        let n = t.chars().count() as i32;
        self.splice(at.0, at.0, t);
        at.0 += n;
        self.place_cursor(&TextIter::at(if c >= at.0 - n { c + n } else { c }));
    }
    pub fn insert_at_cursor(&self, t: &str) {
        let (a, b) = self.selection();
        self.splice(a, b, t);
    }
    pub fn delete(&self, a: &mut TextIter, b: &mut TextIter) {
        self.splice(a.0.min(b.0), a.0.max(b.0), "");
        b.0 = a.0.min(b.0);
        a.0 = b.0;
    }
    pub fn cursor_position(&self) -> i32 {
        self.number("cursor-position") as i32
    }
    fn selection(&self) -> (i32, i32) {
        let (a, b) = (self.cursor_position(), self.number("bound") as i32);
        (a.min(b), a.max(b))
    }
    pub fn selection_bounds(&self) -> Option<(TextIter, TextIter)> {
        let (a, b) = self.selection();
        (a != b).then_some((TextIter::at(a), TextIter::at(b)))
    }
    pub fn has_selection(&self) -> bool {
        self.selection_bounds().is_some()
    }
    pub fn place_cursor(&self, i: &TextIter) {
        self.select_range(i, i);
    }
    pub fn select_range(&self, ins: &TextIter, bound: &TextIter) {
        let n = self.char_count();
        self.set("bound", bound.0.clamp(0, n).to_value());
        self.set("cursor-position", ins.0.clamp(0, n).to_value());
        self.show_cursor();
    }
    fn show_cursor(&self) {
        for v in wire::every::<TextView>().into_iter().filter(|v| v.buffer() == *self) {
            wire::call("select", json!({ "id": v.id(), "from": self.number("bound") as i32, "to": self.cursor_position() }));
        }
    }
    /// The person typed or moved in one of the views.
    pub(crate) fn typed(&self, t: Option<&str>, from: i32, to: i32) {
        if let Some(t) = t {
            if self.set("text", t.to_value()) {
                self.set("bound", from.to_value());
                self.put("cursor-position", to.to_value(), true);
                self.emit("changed", &[]);
                return;
            }
        }
        self.set("bound", from.to_value());
        self.set("cursor-position", to.to_value());
    }
    pub fn create_tag(&self, name: Option<&str>, l: &[(&str, &dyn ToValue)]) {
        let look: Vec<Value> = l.iter().flat_map(|(k, v)| [k.to_value(), v.to_value()]).collect();
        let mut all = match self.get("looks") {
            Value::List(l) => (*l).clone(),
            _ => Vec::new(),
        };
        all.push(Value::List(vec![name.unwrap_or("").to_value(), Value::List(look.into())].into()));
        self.set("looks", Value::List(all.into()));
    }
    pub fn remove_all_tags(&self, _: &TextIter, _: &TextIter) {
        self.part::<Tags>("tags", Tags::default).borrow_mut().clear();
        self.show_tags();
    }
    pub fn apply_tag_by_name(&self, n: &str, a: &TextIter, b: &TextIter) {
        self.part::<Tags>("tags", Tags::default).borrow_mut().push(Tagged { name: n.into(), from: a.0, to: b.0 });
        self.show_tags();
    }
    fn show_tags(&self) {
        // Several come at once.
        let old = self.attached::<Cell<bool>>("tags-wait");
        if old.is_some_and(|o| o.replace(true)) {
            return;
        }
        self.part("tags-wait", || Cell::new(true)).set(true);
        let me = self.downgrade();
        glib::idle_add_local_once(move || {
            let Some(b) = me.upgrade() else { return };
            b.part("tags-wait", || Cell::new(false)).set(false);
            let l: Vec<Value> = b.part::<Tags>("tags", Tags::default).borrow().iter().map(|t| Value::List(vec![t.name.to_value(), t.from.to_value(), t.to.to_value()].into())).collect();
            b.set("tagged", Value::List(l.into()));
        });
    }
    /// The place where a line starts; none after the last line.
    pub fn iter_at_line(&self, line: i32) -> Option<TextIter> {
        let t = self.whole();
        let mut at = 0;
        for (i, l) in t.split('\n').enumerate() {
            if i as i32 == line {
                return Some(TextIter(at, Some(at + l.chars().count() as i32)));
            }
            at += l.chars().count() as i32 + 1;
        }
        None
    }
    /// What comes until the end is nothing that a person can undo.
    pub fn begin_irreversible_action(&self) {
        self.set("no-undo", (self.number("no-undo") + 1.0).to_value());
    }
    pub fn end_irreversible_action(&self) {}
    pub fn set_enable_undo(&self, _: bool) {}
    pub fn begin_user_action(&self) {}
    pub fn end_user_action(&self) {}
    pub fn connect_changed(&self, f: impl Fn(&TextBuffer) + 'static) {
        self.on("changed", move |b, _| {
            f(b);
            Value::None
        });
    }
    pub fn connect_cursor_position_notify(&self, f: impl Fn(&TextBuffer) + 'static) {
        self.on_notify("cursor-position", f);
    }
}

impl TextView {
    pub fn builder() -> Builder<TextView> {
        Builder(new())
    }
    #[allow(clippy::new_without_default)]
    pub fn new() -> TextView {
        new()
    }
    pub fn buffer(&self) -> TextBuffer {
        if let Some(b) = self.attached::<TextBuffer>("buffer") {
            return (*b).clone();
        }
        let b = TextBuffer::new(None);
        self.set_buffer(Some(&b));
        b
    }
    pub fn set_buffer(&self, b: Option<&TextBuffer>) {
        let Some(b) = b else { return };
        self.attach("buffer", b.clone());
        for (name, own) in [("text", "text"), ("no-undo", "no-undo"), ("looks", "looks"), ("tagged", "tagged")] {
            self.set(own, b.get(name));
            let me = self.downgrade();
            b.on_notify(name, move |b| {
                if let Some(v) = me.upgrade() {
                    v.set(own, b.get(name));
                }
            });
        }
    }
    /// A selection scrolls to itself already, so only the front has work here.
    pub fn scroll_to_iter(&self, i: &mut TextIter, _: f64, _: bool, _: f64, _: f64) {
        wire::call("scroll-to", json!({ "id": self.id(), "at": i.0 }));
    }
    pub fn set_editable(&self, v: bool) {
        self.set("editable", v.to_value());
    }
    pub fn set_wrap_mode(&self, v: crate::controls::WrapMode) {
        self.set("wrap-mode", v.to_value());
    }
    /// The font of all of the text, with its size in pixels.
    pub fn set_look(&self, family: &str, px: f64, bold: bool, italic: bool) {
        for (n, v) in [("font", family.to_value()), ("font-size", px.to_value()), ("bold", bold.to_value()), ("italic", italic.to_value())] {
            self.set(n, v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_changes_at_its_places() {
        let b = TextBuffer::new(None);
        b.set_text("aé c");
        assert_eq!((b.char_count(), b.cursor_position()), (4, 4));
        let mut i = b.iter_at_offset(1);
        b.insert(&mut i, "xy");
        assert_eq!((&*b.whole(), i.offset(), b.cursor_position()), ("axyé c", 3, 6));
        let (mut a, mut z) = (b.iter_at_offset(3), b.iter_at_offset(5));
        b.delete(&mut a, &mut z);
        assert_eq!((&*b.whole(), a, z), ("axyc", z, z));
        b.select_range(&TextIter::at(0), &TextIter::at(2));
        b.insert_at_cursor("é");
        assert_eq!((&*b.whole(), b.cursor_position()), ("éyc", 1));
    }
}
