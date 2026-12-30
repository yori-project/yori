//! Fields of a node’s look. A later word costs only the field that uses it.
mod boxes;
mod colors;
mod fonts;
mod gradient;
use super::{NodeFields, NoticeOf, Read, Reader, Theirs, Value, Wrong, fields, says};
use crate::language::Message;
use crate::model::blocks::Near;
use crate::model::look::colours::{ColorRef, Colour, named};
use crate::model::look::{ByScheme, Fit, Look, MAX_LAYERS, MAX_VARIANTS, Paint, Picture, Plays};
use crate::model::theme::{Rgba, Scheme, Theme};
use std::collections::HashSet;

const LAYER_OPTIONS: &[&str] = &["opacity", "fit", "plays", "at", "scale", "blur", "angle", "stops", "from", "radius"];

impl<'t> Reader<'t> {
    pub(super) fn node_look(
        &mut self,
        at: Value<'t>,
        node: &str,
        palette: Option<&'static str>,
    ) -> Read<ByScheme<Look>> {
        let mut p = Reading {
            path: format!("{node}.look"),
            root: at,
            reader: self,
            palette,
            scheme: Scheme::Dark,
            reported: HashSet::new(),
            theme: Theme::dark(),
        };
        let dark = p.look(at)?;
        p.scheme = Scheme::Light;
        let light = p.look(at)?;
        p.reader.has_look = true;
        p.reader.images.extend(dark.images().chain(light.images()).cloned());
        if p.reader.images.len() > MAX_VARIANTS {
            return Err(p.invalid(at, says::takes_pictures()));
        }
        Ok(ByScheme { dark, light })
    }
}

struct Reading<'a, 't> {
    path: String,
    root: Value<'t>,
    reader: &'a mut Reader<'t>,
    scheme: Scheme,
    palette: Option<&'static str>,
    // Both passes meet a value outside a light. Report it only once.
    reported: HashSet<usize>,
    theme: Theme,
}

impl<'t> Reading<'_, 't> {
    fn look(&mut self, value: Value<'t>) -> Read<Look> {
        let mut root = self.open(value)?;
        let mut look = Look {
            fonts: self.faces(&mut root)?,
            theme: self.choice(&mut root)?,
            colors: self.changes(&mut root)?,
            sizes: self.sizes(&mut root)?,
            edges: self.edges(&mut root)?,
            background: self.background(&mut root)?,
            ..Look::default()
        };
        if let Some(v) = root.take("each-pane") {
            self.each_pane(&mut look, v)?;
        }
        self.rest(root);
        Ok(look)
    }

    fn each_pane(&mut self, look: &mut Look, v: Value<'t>) -> Read<()> {
        let mut pane = self.open(v)?;
        look.panes = self.background(&mut pane)?;
        look.pane_edges = self.edges(&mut pane)?;
        if let Some(v) = pane.take("focused") {
            let mut focused = self.open(v)?;
            look.focused = self.background(&mut focused)?;
            look.focused_edges = self.edges(&mut focused)?;
            self.rest(focused);
        }
        look.program = self.program_background(&mut pane)?;
        self.rest(pane);
        Ok(())
    }

    fn program_background(&mut self, pane: &mut NodeFields<'t>) -> Read<Option<f32>> {
        let Some(v) = pane.take("program-background") else { return Ok(None) };
        self.variant(v)?.map(|v| self.number(v, 0.0..=1.0)).transpose()
    }

    fn open(&self, value: Value<'t>) -> Read<NodeFields<'t>> {
        self.reader.open(value, &self.path).map_err(|mut e| {
            if let Some(at) = &mut e.at {
                at.path = self.path(value)
            }
            e
        })
    }
    fn path(&self, v: Value) -> String {
        self.root.path_to(v, self.path.clone())
    }
    fn required(&self, fields: &mut NodeFields<'t>, field: &'static str) -> Read<Value<'t>> {
        fields.take(field).ok_or_else(|| {
            self.reader.at(fields.whole, format!("{}.{field}", self.path(fields.whole)), Wrong::missing(field))
        })
    }
    fn invalid(&self, v: Value, expected: Message) -> super::Mistake {
        let path = self.path(v);
        let wrong = Wrong::value(&path, None, v.written(), expected);
        self.reader.at(v, path, wrong)
    }
    fn notice(&mut self, v: Value, of: NoticeOf) {
        if self.reported.insert(v.written().as_ptr() as usize) {
            self.reader.notice(v, of)
        }
    }
    fn rest(&mut self, fields: NodeFields) {
        for (key, value) in fields.left {
            self.notice(value, NoticeOf::Field(key));
        }
    }
    fn variant(&mut self, v: Value<'t>) -> Read<Option<Value<'t>>> {
        if !v.written().starts_with('{') {
            return Ok(Some(v));
        }
        let mut obj = self.open(v)?;
        let dark = obj.take("dark");
        let light = obj.take("light");
        if dark.is_none() && light.is_none() {
            return Ok(Some(v));
        }
        self.rest(obj);
        Ok(match self.scheme {
            Scheme::Dark => dark,
            Scheme::Light => light,
        })
    }
    fn number(&self, v: Value, range: std::ops::RangeInclusive<f64>) -> Read<f32> {
        v.number().filter(|n| range.contains(n)).map(|n| n as f32).ok_or_else(|| {
            self.invalid(v, says::takes_range(Theirs::number(range.start()), Theirs::number(range.end())))
        })
    }
    fn word(&self, v: Value) -> Read<String> {
        v.word().ok_or_else(|| self.invalid(v, says::takes_text()))
    }
    fn opacity(&self, obj: &mut NodeFields) -> Read<f32> {
        obj.take("opacity").map_or(Ok(1.0), |v| self.number(v, 0.0..=1.0))
    }
    fn background(&mut self, obj: &mut NodeFields<'t>) -> Read<Option<Vec<Paint>>> {
        let Some(v) = obj.take("background") else { return Ok(None) };
        let Some(v) = self.variant(v)? else { return Ok(None) };
        let list = v.list().unwrap_or_else(|| vec![v]);
        if list.len() > MAX_LAYERS {
            return Err(self.invalid(v, says::takes_layers()));
        }
        let mut layers = Vec::new();
        for value in list {
            if let Some(v) = self.variant(value)?
                && let Some(layer) = self.layer(v)?
            {
                layers.push(layer)
            }
        }
        Ok((!layers.is_empty()).then_some(layers))
    }
    fn layer(&mut self, v: Value<'t>) -> Read<Option<Paint>> {
        if v.is_text() {
            return Ok(self.colour(v)?.map(Paint::Color));
        }
        let mut obj = self.open(v)?;
        let paint = self.layer_kind(v, &mut obj)?;
        self.rest(obj);
        Ok(paint)
    }

    fn layer_kind(&mut self, v: Value<'t>, obj: &mut NodeFields<'t>) -> Read<Option<Paint>> {
        let color = obj.take("color");
        let image = obj.take("image");
        let gradient = obj.take("gradient");
        match (color, image, gradient) {
            (Some(c), None, None) => Ok(self.tinted(c, self.opacity(obj)?)?.map(Paint::Color)),
            (None, Some(path), None) => Ok(Some(Paint::Image(self.image(path, obj)?))),
            (None, None, Some(kind)) => self.gradient(kind, obj),
            (None, None, None) => self.unknown_layer(v, obj),
            _ => Err(self.invalid(v, says::takes_layer())),
        }
    }

    fn unknown_layer(&self, v: Value, obj: &mut NodeFields) -> Read<Option<Paint>> {
        if obj.left.iter().all(|(key, _)| LAYER_OPTIONS.contains(&key.as_str())) {
            return Err(self.invalid(v, says::takes_layer()));
        }
        self.opacity(obj)?;
        Ok(None)
    }
    fn colour(&mut self, v: Value<'t>) -> Read<Option<Colour>> {
        let Some(v) = self.variant(v)? else { return Ok(None) };
        if v.is_text() {
            return self.literal(v, 1.0);
        }
        let mut obj = self.open(v)?;
        let value = self.required(&mut obj, "color")?;
        let opacity = self.opacity(&mut obj)?;
        self.rest(obj);
        self.literal(value, opacity)
    }
    fn tinted(&mut self, v: Value<'t>, opacity: f32) -> Read<Option<Colour>> {
        Ok(self.colour(v)?.map(|mut c| {
            c.opacity *= opacity;
            c
        }))
    }
    fn literal(&mut self, v: Value, opacity: f32) -> Read<Option<Colour>> {
        let word = self.word(v)?;
        let value = match word.as_str() {
            "none" => ColorRef::Fixed(Rgba::default()),
            hex if hex.starts_with('#') => {
                ColorRef::Fixed(Rgba::parse(hex).ok_or_else(|| self.invalid(v, says::takes_colour()))?)
            }
            key if named(&mut self.theme, key).is_some() => ColorRef::Named(word),
            _ => {
                self.notice(v, NoticeOf::Colour(word));
                return Ok(None);
            }
        };
        Ok(Some(Colour { value, opacity }))
    }
    fn image(&mut self, v: Value, obj: &mut NodeFields) -> Read<Picture> {
        let path = self.word(v)?;
        if !crate::model::look::path::valid(&path) {
            return Err(self.invalid(v, says::takes_picture_path()));
        }
        let fit = obj.take("fit").map_or(Ok(Fit::Cover), |v| self.fit(v))?;
        let anchor = self.anchor(obj)?;
        let scale = obj.take("scale").map_or(Ok(1.0), |v| self.number(v, 0.01..=100.0))?;
        let blur = obj.take("blur").map_or(Ok(0.), |v| self.number(v, 0.0..=1.0))?;
        Ok(Picture {
            position: v.range_in(self.reader.text).start,
            plays: obj.take("plays").map_or(Ok(Plays::Always), |v| self.plays(v))?,
            source: crate::model::look::Source::new(path, blur),
            fit,
            anchor,
            scale,
            opacity: self.opacity(obj)?,
        })
    }
    fn anchor(&mut self, obj: &mut NodeFields) -> Read<[f32; 2]> {
        let mut anchor = [0.5; 2];
        if let Some(v) = obj.take("at") {
            let fraction = |n| match n {
                Near::Start => 0.0,
                Near::Middle => 0.5,
                Near::End => 1.0,
            };
            if let Some((x, y)) = fields::place(v) {
                anchor = [fraction(x), fraction(y)]
            } else {
                self.notice(v, NoticeOf::Word(self.word(v)?));
            }
        }
        Ok(anchor)
    }

    fn plays(&mut self, v: Value) -> Read<Plays> {
        let word = self.word(v)?;
        Ok(match word.as_str() {
            "always" => Plays::Always,
            "focused" => Plays::Focused,
            "never" => Plays::Never,
            _ => {
                self.notice(v, NoticeOf::Word(word));
                Plays::Always
            }
        })
    }

    fn fit(&mut self, v: Value) -> Read<Fit> {
        let word = self.word(v)?;
        Ok(match word.as_str() {
            "cover" => Fit::Cover,
            "contain" => Fit::Contain,
            "stretch" => Fit::Stretch,
            "center" => Fit::Center,
            "tile" => Fit::Tile,
            _ => {
                self.notice(v, NoticeOf::Word(word));
                Fit::Cover
            }
        })
    }
}
