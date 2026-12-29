//! Stops without positions divide the distance between their neighbours.
use super::{NodeFields, NoticeOf, Paint, Read, Reading, Value, says};
use crate::model::look::colours::Colour;
use crate::model::look::{Gradient, MAX_STOPS, Shape};

impl<'t> Reading<'_, 't> {
    pub(super) fn gradient(&mut self, v: Value, obj: &mut NodeFields<'t>) -> Read<Option<Paint>> {
        let word = self.word(v)?;
        let shape = match word.as_str() {
            "linear" => Shape::Linear(obj.take("angle").map_or(Ok(0.0), |a| {
                a.number().map(|d| (d % 360.0) as f32).ok_or_else(|| self.invalid(a, says::takes_angle()))
            })?),
            "radial" => self.radial(obj)?,
            _ => {
                self.notice(v, NoticeOf::Word(word));
                obj.left.clear();
                return Ok(None);
            }
        };
        let opacity = self.opacity(obj)?;
        let stops = self.stops(obj)?;
        Ok((stops.len() >= 2).then_some(Paint::Gradient(Gradient { shape, stops, opacity })))
    }

    fn stops(&mut self, obj: &mut NodeFields<'t>) -> Read<Vec<(f32, Colour)>> {
        let value = obj.take("stops").ok_or_else(|| obj.missing("stops"))?;
        let stops = value
            .list()
            .filter(|list| (2..=MAX_STOPS).contains(&list.len()))
            .ok_or_else(|| self.invalid(value, says::takes_stops()))?;
        let mut points = Vec::new();
        for stop in stops {
            let mut fields = self.open(stop)?;
            let at = fields.take("at").map(|v| self.number(v, 0.0..=1.0)).transpose()?;
            let value = fields.take("color").ok_or_else(|| fields.missing("color"))?;
            let color = self.colour(value)?;
            self.rest(fields);
            points.push((at, color));
        }
        spread(points).ok_or_else(|| self.invalid(value, says::takes_stops()))
    }
    fn radial(&self, fields: &mut NodeFields) -> Read<Shape> {
        let mut from = [0.5; 2];
        if let Some(v) = fields.take("from") {
            let pair = v.list().filter(|l| l.len() == 2).ok_or_else(|| self.invalid(v, says::takes_pair()))?;
            for (i, n) in pair.into_iter().enumerate() {
                from[i] = self.number(n, 0.0..=1.0)?
            }
        }
        let radius = fields.take("radius").map_or(Ok(1.0), |v| self.number(v, f32::MIN_POSITIVE..=f32::MAX))?;
        Ok(Shape::Radial { from, radius })
    }
}

fn spread(mut points: Vec<(Option<f32>, Option<Colour>)>) -> Option<Vec<(f32, Colour)>> {
    let last = points.len() - 1;
    points[last].0.get_or_insert(1.0);
    let mut start = 0;
    let mut left = *points[0].0.get_or_insert(0.0);
    for end in 1..=last {
        let Some(right) = points[end].0 else { continue };
        if right < left {
            return None;
        }
        for (i, p) in points[start + 1..end].iter_mut().enumerate() {
            p.0 = Some(left + (right - left) * (i + 1) as f32 / (end - start) as f32)
        }
        start = end;
        left = right;
    }
    Some(points.into_iter().filter_map(|(pos, c)| Some((pos?, c?))).collect())
}
