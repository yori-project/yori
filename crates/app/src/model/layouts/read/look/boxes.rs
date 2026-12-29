//! Numbers are checked even when a colour is for a later version.
use super::{NodeFields, Read, Reading, Value, says};
use crate::model::look::{
    boxes::{Border, CORNERS, Edges, MAX_SHADOWS, Shadow},
    colours::Colour,
};
use std::ops::RangeInclusive;

impl<'t> Reading<'_, 't> {
    pub(super) fn edges(&mut self, obj: &mut NodeFields<'t>) -> Read<Edges> {
        let mut edges = Edges::default();
        if let Some(v) = obj.take("border") {
            edges.border = self.border(v)?;
        }
        if let Some(v) = obj.take("corners") {
            edges.corners = Some(self.corners(v)?);
        }
        if let Some(v) = obj.take("shadow") {
            edges.shadow = self.shadows(v)?;
        }
        edges.blur = obj.take("blur-behind").map(|v| self.number(v, 0.0..=200.)).transpose()?;
        Ok(edges)
    }

    fn border(&mut self, v: Value<'t>) -> Read<Option<Border<Colour>>> {
        let mut obj = self.open(v)?;
        let width = self.number(self.required(&mut obj, "width")?, 0.0..=200.)?;
        let color = self.colour(self.required(&mut obj, "color")?)?;
        self.rest(obj);
        Ok(color.map(|color| Border { color, width }))
    }

    fn corners(&mut self, v: Value<'t>) -> Read<[Option<f32>; 4]> {
        let range = 0.0..=10_000.;
        if v.number().is_some() {
            return Ok([Some(self.number(v, range)?); 4]);
        }
        let mut obj = self.open(v)?;
        let mut corners = [None; 4];
        for (name, radius) in CORNERS.into_iter().zip(&mut corners) {
            if let Some(value) = obj.take(name) {
                *radius = Some(self.number(value, range.clone())?);
            }
        }
        self.rest(obj);
        Ok(corners)
    }

    fn shadows(&mut self, v: Value<'t>) -> Read<Option<Vec<Shadow<Colour>>>> {
        if v.is_text() {
            if v.word().as_deref() == Some("none") {
                return Ok(Some(vec![]));
            }
            self.notice(v, super::NoticeOf::Word(self.word(v)?));
            return Ok(None);
        }
        let list = v.list().unwrap_or_else(|| vec![v]);
        if list.len() > MAX_SHADOWS {
            return Err(self.invalid(v, says::takes_shadows()));
        }
        let mut shadows = Vec::new();
        for value in &list {
            shadows.extend(self.shadow(*value)?);
        }
        Ok((list.is_empty() || !shadows.is_empty()).then_some(shadows))
    }

    fn shadow(&mut self, v: Value<'t>) -> Read<Option<Shadow<Colour>>> {
        let mut obj = self.open(v)?;
        let mut metric = |name, range: RangeInclusive<f64>| obj.take(name).map_or(Ok(0.), |x| self.number(x, range));
        let x = metric("x", -1000.0..=1000.)?;
        let y = metric("y", -1000.0..=1000.)?;
        let blur = metric("blur", 0.0..=400.)?;
        let spread = metric("spread", -400.0..=400.)?;
        let color = self.colour(self.required(&mut obj, "color")?)?;
        self.rest(obj);
        Ok(color.map(|color| Shadow { offset: [x, y], blur, spread, color }))
    }

    pub(super) fn sizes(&mut self, root: &mut NodeFields<'t>) -> Read<Vec<(String, f32)>> {
        let Some(v) = root.take("sizes") else { return Ok(Vec::new()) };
        let mut sizes = Vec::new();
        for (name, v) in self.open(v)?.left {
            if crate::model::theme::SIZES.contains(&name.as_str()) {
                let limit = f64::from(crate::model::theme::MAX_SIZE);
                sizes.push((name, self.number(v, 0.0..=limit)?));
            } else {
                self.notice(v, super::NoticeOf::Field(name));
            }
        }
        Ok(sizes)
    }
}
