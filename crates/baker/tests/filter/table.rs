// Rows of the benchmark, their stored figures and the verdict on a change.
use std::fmt;

pub type Key = (String, usize, String, String);

/// One place in one light group.
#[derive(Clone, Copy)]
pub struct Row {
    pub open: f32,
    pub filtered: f32,
}

/// A row of the released filter with the spread of its error over random numbers.
pub struct Stored {
    pub row: Row,
    pub tolerance: f32,
    pub issue: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Better,
    Same,
    Worse,
}

/// The coarsest step between two values of an RGBE map.
const STEP: f32 = 1. / 128.;

fn rounded(v: f32, scale: f32) -> f32 {
    (v * scale).round() / scale
}

impl Row {
    /// A row with the six decimals that are stored.
    pub fn new([open, filtered]: [f32; 2]) -> Self {
        let [open, filtered] = [open, filtered].map(|v| rounded(v, 1e6));
        Self { open, filtered }
    }

    /// No light arrives here without the filter.
    fn dark(&self) -> bool {
        self.open == 0.
    }

    /// How far the filter moves the light: the natural logarithm of the ratio. For a dark
    /// place it is the light itself.
    pub fn shift(&self) -> f32 {
        if self.dark() {
            self.filtered
        } else {
            (self.filtered / self.open).ln()
        }
    }

    /// The size of the shift. Two dark sides of an edge have no ratio, which is a fault too.
    pub fn error(&self) -> f32 {
        let shift = self.shift().abs();
        if shift.is_nan() {
            f32::INFINITY
        } else {
            shift
        }
    }

    pub fn ratio(&self) -> String {
        if self.dark() {
            "-".into()
        } else {
            format!("{:.3}", self.filtered / self.open)
        }
    }
}

impl Stored {
    /// The figures of the packed atlas, with the range of all shifts as their tolerance. A
    /// shift beyond it is a known fault of `issue`.
    pub fn new(row: Row, shifts: &[f32], issue: Option<&str>) -> Self {
        let high = shifts.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let low = shifts.iter().copied().fold(f32::INFINITY, f32::min);
        let mut stored = Self {
            row,
            tolerance: rounded(high - low, 1e4),
            issue: String::new(),
        };
        stored.issue = stored.fault(issue).into();
        stored
    }

    /// The issue of a known fault, or a dash.
    pub fn fault<'a>(&self, issue: Option<&'a str>) -> &'a str {
        issue
            .filter(|_| self.row.error() > self.limit())
            .unwrap_or("-")
    }

    fn limit(&self) -> f32 {
        if self.row.dark() {
            self.tolerance
        } else {
            self.tolerance.max(STEP)
        }
    }

    pub fn judge(&self, row: &Row) -> Verdict {
        let change = row.error() - self.row.error();
        if change > self.limit() {
            Verdict::Worse
        } else if change < -self.limit() {
            Verdict::Better
        } else {
            Verdict::Same
        }
    }
}

const HEAD: &str = "scene\tatlas\tplace\tgroup\tunfiltered\tfiltered\tratio\ttolerance\tissue";

/// Read the stored rows, tab-separated with one heading.
pub fn parse(text: &str) -> Vec<(Key, Stored)> {
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some(HEAD));
    let row = |line: &str| {
        let cells: Vec<_> = line.split('\t').collect();
        let [scene, atlas, place, group, open, filtered, _, tolerance, issue] = cells[..] else {
            panic!("Expected nine cells: {line}");
        };
        let row = Row::new([open, filtered].map(|v| v.parse().unwrap()));
        let key = (
            scene.into(),
            atlas.parse().unwrap(),
            place.into(),
            group.into(),
        );
        let stored = Stored {
            row,
            tolerance: tolerance.parse().unwrap(),
            issue: issue.into(),
        };
        (key, stored)
    };
    lines.map(row).collect()
}

/// Write rows in the order given.
pub fn write(rows: &[(Key, Stored)]) -> String {
    let mut text = format!("{HEAD}\n");
    for ((scene, atlas, place, group), stored) in rows {
        let row = &stored.row;
        text += &format!(
            "{scene}\t{atlas}\t{place}\t{group}\t{:.6}\t{:.6}\t{}\t{:.4}\t{}\n",
            row.open,
            row.filtered,
            row.ratio(),
            stored.tolerance,
            stored.issue
        );
    }
    text
}

/// One line for reading: the row, the stored ratio and the verdict.
pub fn line(key: &Key, row: &Row, stored: &Stored) -> String {
    let (scene, atlas, place, group) = key;
    let verdict = stored.judge(row);
    format!(
        "{scene:<15}{atlas:>4}  {place:<31}{group:<8}{:>10.4}{:>10.4}{:>8}{:>8}  {verdict:<9}{}",
        row.open,
        row.filtered,
        row.ratio(),
        stored.row.ratio(),
        stored.issue
    )
}

pub fn heading() -> String {
    format!(
        "{:<15}{:>4}  {:<31}{:<8}{:>10}{:>10}{:>8}{:>8}  {:<9}{}",
        "scene", "map", "place", "light", "open", "filtered", "ratio", "stored", "verdict", "known"
    )
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let name = match self {
            Self::Better => "better",
            Self::Same => "same",
            Self::Worse => "WORSE",
        };
        f.pad(name)
    }
}

#[test]
fn a_verdict_follows_the_distance_from_the_open_light() {
    let light = |filtered| Row::new([0.5, filtered]);
    let dark = |filtered| Row::new([0., filtered]);
    let judge = |old, range, new| Stored::new(old, &[0., range], None).judge(&new);
    assert_eq!(judge(light(0.4), 0.05, light(0.4)), Verdict::Same);
    assert_eq!(judge(light(0.4), 0.05, light(0.45)), Verdict::Better);
    assert_eq!(judge(light(0.4), 0.05, light(0.7)), Verdict::Worse);
    assert_eq!(judge(light(0.4), 0.05, light(f32::NAN)), Verdict::Worse);
    assert_eq!(judge(dark(0.), 0., dark(0.)), Verdict::Same);
    assert_eq!(judge(dark(0.), 0., dark(0.0001)), Verdict::Worse);
}
