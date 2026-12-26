// Named rectangles where the light is read.
use super::model::{Point, Quad};

pub const X: usize = 0;
pub const Y: usize = 1;
pub const Z: usize = 2;

/// A strip starts 1 cm from the edge of a part and is 2 cm wide.
const STRIP: [f32; 2] = [0.01, 0.03];

/// A rectangle on a face whose normal is `sign` along `axis`.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub lo: Point,
    pub hi: Point,
    pub axis: usize,
    pub sign: f32,
}

pub enum Kind {
    /// The light on a surface.
    Light(Patch),
    /// The light on a part divided by the light on the surface beside it.
    Step(Patch, Patch),
}

/// A known fault of a place.
#[derive(Clone, Copy)]
pub struct Fault {
    pub issue: &'static str,
    /// The one light group that it shows in, or all.
    pub group: Option<&'static str>,
}

pub struct Place {
    pub name: String,
    pub kind: Kind,
    pub fault: Option<Fault>,
}

impl Place {
    /// The issue of a known fault in a light group.
    pub fn issue(&self, group: &str) -> Option<&'static str> {
        let fault = self.fault?;
        fault
            .group
            .is_none_or(|only| only == group)
            .then_some(fault.issue)
    }

    /// The rectangles that the value is read from.
    pub fn patches(&self) -> Vec<Patch> {
        match self.kind {
            Kind::Light(patch) => vec![patch],
            Kind::Step(part, base) => vec![part, base],
        }
    }
}

impl Patch {
    /// The rectangle as a quad a little in front of its surface.
    pub fn quad(&self, lift: f32) -> Quad {
        let (u, v) = ((self.axis + 1) % 3, (self.axis + 2) % 3);
        let mut quad = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| {
            let mut p = self.lo;
            p[self.axis] += self.sign * lift;
            p[u] = [self.lo, self.hi][i][u];
            p[v] = [self.lo, self.hi][j][v];
            p
        });
        if self.sign < 0. {
            quad.reverse();
        }
        quad
    }
}

/// The side a surface faces: axis and sign of its normal, and its position on that axis.
pub type Side = (usize, f32, f32);

/// A rectangle on `side`, `across` along one axis and `along` the remaining one.
pub fn patch(side: Side, (e, across): (usize, [f32; 2]), along: [f32; 2]) -> Patch {
    let (axis, sign, at) = side;
    let mut lo = [at; 3];
    let mut hi = [at; 3];
    lo[e] = across[0].min(across[1]);
    hi[e] = across[0].max(across[1]);
    lo[3 - axis - e] = along[0];
    hi[3 - axis - e] = along[1];
    Patch { lo, hi, axis, sign }
}

pub fn light(name: &str, patch: Patch) -> Place {
    Place {
        name: name.into(),
        kind: Kind::Light(patch),
        fault: None,
    }
}

/// Strips on both sides of the edge of a part. The edge lies at `at` on axis `e`, and
/// `out` points from the part to the surface beside it, which lies at `base`.
pub fn step(
    name: &str,
    part: Side,
    base: f32,
    (e, at, out): (usize, f32, f32),
    along: [f32; 2],
) -> Place {
    let strip = |side, way: f32| patch(side, (e, STRIP.map(|d| at + way * d)), along);
    Place {
        name: name.into(),
        kind: Kind::Step(strip(part, -out), strip((part.0, part.1, base), out)),
        fault: None,
    }
}
