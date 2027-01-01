//! Wheel fractions belong to one target at one scale.
use super::scene::Target;
use crate::model::blocks::NodeId;
type Cell = (f32, f32);
type Destination = Option<(Option<NodeId>, Target)>;
#[derive(Default)]
pub(super) struct Wheel {
    last: Option<(Destination, f64, Cell)>,
    pixels: f32,
    rows: f32,
}
impl Wheel {
    pub(super) fn convert(
        &mut self,
        delta: winit::event::MouseScrollDelta,
        scale: f64,
        cell: Cell,
        target: Destination,
    ) -> (isize, isize) {
        let current = (target, scale, cell);
        if self.last.as_ref() != Some(&current) {
            self.last = Some(current);
            self.pixels = 0.;
            self.rows = 0.;
        }
        match delta {
            winit::event::MouseScrollDelta::LineDelta(x, y) => {
                // Fractions of a notch add up, never each rounded.
                self.rows -= y * 3.0;
                let rows = self.rows.trunc();
                self.rows -= rows;
                ((-x * 4.0).round() as isize, rows as isize)
            }
            winit::event::MouseScrollDelta::PixelDelta(p) => {
                let logical = p.to_logical::<f64>(scale);
                self.pixels -= logical.y as f32;
                let rows = (self.pixels / cell.1).trunc();
                self.pixels -= rows * cell.1;
                ((-logical.x as f32 / cell.0.max(1.0)).round() as isize, rows as isize)
            }
        }
    }
}
#[test]
fn residual_distance_stays_with_its_target() {
    use winit::{dpi::PhysicalPosition, event::MouseScrollDelta::PixelDelta};
    let pixels = |y: f64| PixelDelta(PhysicalPosition::new(0., -y));
    let mut wheel = Wheel::default();
    let target = Some((None, Target::Jump));
    assert_eq!(wheel.convert(pixels(29.), 1., (12., 30.), None).1, 0);
    assert_eq!(wheel.convert(pixels(1.), 1., (6., 10.), target).1, 0);
    assert_eq!(wheel.convert(pixels(9.), 1., (6., 10.), None).1, 0);
    assert_eq!(wheel.convert(pixels(1.), 1., (6., 10.), None).1, 1);
}
