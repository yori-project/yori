//! Every text drawn, for tests: its words, where they came from, and
//! where it is, and whether a tooltip has the rest of what was cut. Only harness builds answer it.

use super::hit_rects::rect;
use crate::language::{Origin, Shown};
use crate::model::layout::Rect;
use crate::ui::App;
use crate::ui::scene::Item;
use crate::ui::tooltip;
use serde_json::{Value, json};

impl App {
    /// `state`'s `texts`: what the window drew last, back to front.
    pub(in crate::ui) fn texts_drawn(&mut self) -> Value {
        let scene = self.ui().scene.clone();
        let mut texts = Vec::new();
        for item in &scene.items {
            let Item::Text { x, baseline, face, size, spacing, text, .. } = item else { continue };
            let (ascent, descent) = self.fonts.metrics(*face, *size);
            let width = self.fonts.shape(*face, *size, *spacing, text.text()).width;
            let mut drawn = shown(text);
            let at = Rect::new(*x, baseline - ascent, width, ascent + descent);
            let centre = (at.x + at.w / 2.0, at.y + at.h / 2.0);
            drawn["rect"] = rect(&at);
            drawn["tooltip"] = json!(tooltip::completes(&scene, centre, text.text()));
            texts.push(drawn);
        }
        Value::Array(texts)
    }
}

fn shown(text: &Shown) -> Value {
    let mut out = origin(text.origin(), text.text());
    out["cut"] = json!(text.is_cut());
    out
}

fn origin(origin: &Origin, words: &str) -> Value {
    match origin {
        Origin::Message { name, values } => {
            let values: Vec<Value> = values.iter().map(|(at, from)| self::origin(from, &words[at.clone()])).collect();
            json!({"text": words, "from": "message", "message": name, "values": values})
        }
        Origin::Theirs => json!({"text": words, "from": "theirs"}),
        Origin::AsSent => json!({"text": words, "from": "as_sent"}),
        Origin::Unmoved => json!({"text": words, "from": "unmoved"}),
    }
}
