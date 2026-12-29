use super::{NodeFields, Read, Reading, Value, says};
use crate::model::look::fonts::{Faces, Font, Role, Shipped, Source};

const MAX_FILES: usize = 16;
const MAX_FAMILIES: usize = 8;

impl<'t> Reading<'_, 't> {
    pub(super) fn faces(&mut self, root: &mut NodeFields<'t>) -> Read<Faces> {
        Ok(Faces {
            terminal: self.font(root, Role::Terminal)?,
            ui: self.font(root, Role::Ui)?,
            heading: self.font(root, Role::Heading)?,
        })
    }

    fn font(&mut self, root: &mut NodeFields<'t>, role: Role) -> Read<Font> {
        let Some(v) = root.take(role.name()) else { return Ok(Font::default()) };
        let mut obj = self.open(v)?;
        let source = self.font_source(&mut obj)?;
        let (lo, hi) = role.sizes();
        let size = obj.take("size").map(|v| self.number(v, lo as f64..=hi as f64)).transpose()?;
        let line_height = obj.take("line-height").map(|v| self.number(v, 0.5..=5.)).transpose()?;
        let weight = obj.take("weight").map(|v| self.font_weight(v)).transpose()?;
        let cell_width = obj.take("cell-width").map(|v| self.cell_width(v, role)).transpose()?;
        self.rest(obj);
        Ok(Font { source, size, weight, line_height, cell_width })
    }

    fn font_weight(&self, v: Value) -> Read<u16> {
        let n = self.number(v, 100.0..=900.0)?;
        if v.number() != Some(n as u16 as f64) {
            return Err(self.invalid(v, says::font_weight()));
        }
        Ok(n as u16)
    }

    fn cell_width(&self, v: Value, role: Role) -> Read<f32> {
        if role != Role::Terminal {
            return Err(self.invalid(v, says::terminal_width()));
        }
        self.number(v, 0.25..=5.)
    }

    fn font_source(&mut self, obj: &mut NodeFields<'t>) -> Read<Option<Source>> {
        let family = obj.take("family");
        let file = obj.take("file");
        let styles = ["bold", "italic", "bold-italic"].map(|k| obj.take(k));
        if (file.is_some() && family.is_some()) || (file.is_none() && styles.iter().any(Option::is_some)) {
            return Err(self.invalid(obj.whole, says::font_source()));
        }
        match file {
            Some(v) => self.font_files(v, styles).map(Some),
            None => family.map(|v| self.font_family(v)).transpose(),
        }
    }

    fn font_family(&mut self, v: Value) -> Read<Source> {
        let family = self.word(v)?;
        if Shipped::named(&family).is_none() {
            self.reader.families.insert(family.to_lowercase());
        }
        if self.reader.families.len() > MAX_FAMILIES {
            return Err(self.invalid(v, says::font_limits()));
        }
        Ok(Source::Family(family))
    }

    fn font_files(&mut self, v: Value, styles: [Option<Value>; 3]) -> Read<Source> {
        let regular = self.font_path(v)?;
        let [bold, italic, both] = styles.map(|v| v.map(|v| self.font_path(v)).transpose());
        Ok(Source::File { regular, styles: [bold?, italic?, both?] })
    }

    fn font_path(&mut self, v: Value) -> Read<String> {
        let path = self.word(v)?;
        if !crate::model::look::path::valid(&path) {
            return Err(self.invalid(v, says::takes_picture_path()));
        }
        self.reader.font_files.insert(path.clone());
        if self.reader.font_files.len() > MAX_FILES {
            return Err(self.invalid(v, says::font_limits()));
        }
        Ok(path)
    }
}
