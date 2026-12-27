//! The app's own icons for snippets' actions, as strokes on a 24-unit grid:
//! the window draws them at any size in one stroke width, and in one colour
//! ([`super::Tint`]).

use super::Glyph;

/// A place on the 24-unit grid, from its top left.
pub type Point = (f32, f32);

/// One stroke of a glyph.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// A line through each point.
    Line(&'static [Point]),
    /// The same, back to the first.
    Closed(&'static [Point]),
    /// A ring about a point.
    Ring(Point, f32),
    /// A box: its corner, its size and its corners' radius.
    Rounded(Point, Point, f32),
}

use Shape::{Closed, Line, Ring, Rounded};

impl Glyph {
    /// Its strokes.
    pub fn shapes(self) -> &'static [Shape] {
        match self {
            Glyph::Bolt => BOLT,
            Glyph::Play => PLAY,
            Glyph::Beaker => BEAKER,
            Glyph::Rocket => ROCKET,
            Glyph::Bug => BUG,
            Glyph::Wrench => WRENCH,
            Glyph::Database => DATABASE,
            Glyph::Server => SERVER,
            Glyph::Git => GIT,
            Glyph::Refresh => REFRESH,
            Glyph::Eye => EYE,
            Glyph::Shield => SHIELD,
            Glyph::Package => PACKAGE,
            Glyph::Flame => FLAME,
            Glyph::Trash => TRASH,
            Glyph::Star => STAR,
        }
    }
}

const BOLT: &[Shape] = &[Closed(&[(13.0, 2.0), (4.5, 13.5), (11.5, 13.5), (10.5, 22.0), (19.5, 10.0), (12.5, 10.0)])];

const PLAY: &[Shape] = &[Closed(&[(7.0, 4.0), (19.5, 12.0), (7.0, 20.0)])];

const BEAKER: &[Shape] = &[
    Line(&[(9.5, 3.0), (9.5, 9.5), (4.0, 19.5), (5.5, 21.0), (18.5, 21.0), (20.0, 19.5), (14.5, 9.5), (14.5, 3.0)]),
    Line(&[(8.0, 3.0), (16.0, 3.0)]),
    Line(&[(7.0, 15.0), (17.0, 15.0)]),
];

const ROCKET: &[Shape] = &[
    Closed(&[(12.0, 2.0), (16.0, 7.0), (16.0, 15.0), (8.0, 15.0), (8.0, 7.0)]),
    Line(&[(8.0, 11.0), (4.5, 15.0), (4.5, 18.0), (8.0, 15.0)]),
    Line(&[(16.0, 11.0), (19.5, 15.0), (19.5, 18.0), (16.0, 15.0)]),
    Ring((12.0, 8.5), 1.8),
    Line(&[(10.0, 18.0), (12.0, 22.0), (14.0, 18.0)]),
];

const BUG: &[Shape] = &[
    Rounded((8.0, 8.0), (8.0, 12.0), 4.0),
    Line(&[(9.5, 8.0), (9.5, 5.5), (14.5, 5.5), (14.5, 8.0)]),
    Line(&[(12.0, 8.0), (12.0, 20.0)]),
    Line(&[(8.0, 11.0), (4.0, 8.5)]),
    Line(&[(8.0, 14.0), (3.5, 14.0)]),
    Line(&[(8.0, 17.0), (4.0, 19.5)]),
    Line(&[(16.0, 11.0), (20.0, 8.5)]),
    Line(&[(16.0, 14.0), (20.5, 14.0)]),
    Line(&[(16.0, 17.0), (20.0, 19.5)]),
];

const WRENCH: &[Shape] = &[Closed(&[
    (15.0, 3.2),
    (12.2, 6.0),
    (12.6, 10.0),
    (3.5, 19.0),
    (5.0, 20.5),
    (14.0, 11.4),
    (18.0, 11.8),
    (20.8, 9.0),
    (17.2, 9.2),
    (14.8, 6.8),
])];

const DATABASE: &[Shape] = &[
    Closed(&[(4.0, 6.0), (7.0, 4.0), (12.0, 3.2), (17.0, 4.0), (20.0, 6.0), (17.0, 8.0), (12.0, 8.8), (7.0, 8.0)]),
    Line(&[(4.0, 6.0), (4.0, 18.0), (7.0, 20.0), (12.0, 20.8), (17.0, 20.0), (20.0, 18.0), (20.0, 6.0)]),
    Line(&[(4.0, 12.0), (7.0, 14.0), (12.0, 14.8), (17.0, 14.0), (20.0, 12.0)]),
];

const SERVER: &[Shape] = &[
    Rounded((3.0, 4.0), (18.0, 7.0), 1.5),
    Rounded((3.0, 13.0), (18.0, 7.0), 1.5),
    Line(&[(6.5, 7.5), (9.0, 7.5)]),
    Line(&[(6.5, 16.5), (9.0, 16.5)]),
];

const GIT: &[Shape] = &[
    Ring((6.0, 5.0), 2.2),
    Ring((6.0, 19.0), 2.2),
    Ring((18.0, 8.0), 2.2),
    Line(&[(6.0, 7.2), (6.0, 16.8)]),
    Line(&[(18.0, 10.2), (17.0, 13.0), (13.0, 14.5), (8.0, 15.0), (6.0, 16.8)]),
];

const REFRESH: &[Shape] = &[
    Line(&[
        (18.9, 16.0),
        (16.0, 18.9),
        (12.0, 20.0),
        (8.0, 18.9),
        (5.1, 16.0),
        (4.0, 12.0),
        (5.1, 8.0),
        (8.0, 5.1),
        (12.0, 4.0),
        (16.0, 5.1),
        (18.9, 8.0),
    ]),
    Line(&[(19.5, 3.5), (18.9, 8.0), (14.4, 8.0)]),
];

const EYE: &[Shape] = &[
    Closed(&[(2.0, 12.0), (7.0, 7.0), (17.0, 7.0), (22.0, 12.0), (17.0, 17.0), (7.0, 17.0)]),
    Ring((12.0, 12.0), 2.5),
];

const SHIELD: &[Shape] = &[Closed(&[
    (12.0, 2.5),
    (20.0, 5.5),
    (20.0, 12.0),
    (17.5, 17.5),
    (12.0, 21.5),
    (6.5, 17.5),
    (4.0, 12.0),
    (4.0, 5.5),
])];

const PACKAGE: &[Shape] = &[
    Closed(&[(12.0, 2.5), (20.5, 7.0), (20.5, 17.0), (12.0, 21.5), (3.5, 17.0), (3.5, 7.0)]),
    Line(&[(3.5, 7.0), (12.0, 11.5), (20.5, 7.0)]),
    Line(&[(12.0, 11.5), (12.0, 21.5)]),
];

const FLAME: &[Shape] = &[
    Closed(&[
        (12.0, 2.5),
        (13.0, 7.0),
        (17.0, 10.5),
        (18.5, 15.0),
        (16.5, 19.5),
        (12.0, 21.5),
        (7.5, 19.5),
        (5.5, 15.0),
        (7.0, 11.0),
        (9.5, 12.5),
        (10.0, 7.0),
    ]),
    Line(&[(10.0, 18.0), (12.0, 14.5), (14.0, 18.0)]),
];

const TRASH: &[Shape] = &[
    Line(&[(4.0, 6.5), (20.0, 6.5)]),
    Line(&[(9.0, 6.5), (9.0, 3.5), (15.0, 3.5), (15.0, 6.5)]),
    Line(&[(6.0, 6.5), (7.0, 21.0), (17.0, 21.0), (18.0, 6.5)]),
    Line(&[(10.0, 10.5), (10.0, 17.0)]),
    Line(&[(14.0, 10.5), (14.0, 17.0)]),
];

const STAR: &[Shape] = &[Closed(&[
    (12.0, 2.5),
    (14.4, 8.8),
    (21.0, 9.1),
    (15.8, 13.2),
    (17.6, 19.7),
    (12.0, 16.0),
    (6.4, 19.7),
    (8.2, 13.2),
    (3.0, 9.1),
    (9.6, 8.8),
])];
