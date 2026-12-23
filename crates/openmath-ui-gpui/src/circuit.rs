//! Basic school-physics circuit diagrams (Vietnamese textbook / IEC symbols).
//!
//! A circuit is a list of vector primitives in grid units. The same geometry is painted in
//! the dialog preview (GPUI paths) and exported as SVG for pasting into Word, so what the
//! teacher sees is exactly what lands in the document.

use gpui_kit::{
    AnyElement, App, FontStyle, Hsla, IntoElement as _, PathBuilder, Pixels, Point, SharedString,
    Styled as _, TextAlign, TextRun, Window, canvas, point, px,
};

use crate::design::MATH_FONT;
use crate::figures::{Figure, Subject};

/// One drawing primitive, in grid units (y grows downward).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Prim {
    Line([f32; 2], [f32; 2]),
    /// Stroked polyline (inductor coils, AC wave, arrows).
    Poly(Vec<[f32; 2]>),
    /// Axis-aligned rectangle given by its corners.
    Rect([f32; 2], [f32; 2]),
    /// Stroked circle: centre, radius.
    Circle([f32; 2], f32),
    /// Filled junction dot: centre, radius.
    Dot([f32; 2], f32),
    /// Label centred on a point; `italic` for quantities (R₁, U), upright for meters (A, V).
    Text {
        at: [f32; 2],
        text: String,
        size: f32,
        italic: bool,
    },
}

/// Circuit element placed on a straight wire segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Part {
    Resistor,
    Rheostat,
    Lamp,
    Ammeter,
    Voltmeter,
    Battery,
    AcSource,
    Switch,
    Capacitor,
    Inductor,
    Diode,
    Led,
    Fuse,
    Motor,
    Galvanometer,
    /// Wire crossing another wire without connecting: a small hop.
    WireHop,
    /// Spring between two points (mechanics).
    Spring,
    /// Force vector from `a` to `b`, labelled with an arrow over its name.
    Force,
    /// Light ray from `a` to `b` with a direction mark halfway.
    Ray,
    /// Thin converging lens spanning `a`→`b`.
    Lens,
    /// Thin diverging lens spanning `a`→`b`.
    DivergingLens,
    /// Plane mirror along `a`→`b`, hatched on its back.
    Mirror,
}

impl Part {
    /// Palette order.
    pub(crate) const ALL: [Self; 22] = [
        Self::Resistor,
        Self::Rheostat,
        Self::Lamp,
        Self::Battery,
        Self::AcSource,
        Self::Switch,
        Self::Ammeter,
        Self::Voltmeter,
        Self::Capacitor,
        Self::Inductor,
        Self::Diode,
        Self::Led,
        Self::Fuse,
        Self::Motor,
        Self::Galvanometer,
        Self::WireHop,
        Self::Spring,
        Self::Force,
        Self::Ray,
        Self::Lens,
        Self::DivergingLens,
        Self::Mirror,
    ];

    /// The dialog tabs whose palette offers this part.
    #[must_use]
    pub(crate) const fn subjects(self) -> &'static [Subject] {
        match self {
            Self::Spring => &[Subject::Mechanics],
            Self::Force => &[Subject::Mechanics, Subject::Waves, Subject::Fields],
            Self::Ray | Self::Lens | Self::DivergingLens | Self::Mirror => &[Subject::Optics],
            _ => &[Subject::Circuit],
        }
    }

    /// Label a freshly dropped part starts with, as Vietnamese textbooks name it.
    #[must_use]
    pub(crate) const fn default_label(self) -> &'static str {
        match self {
            Self::Resistor => "R",
            Self::Rheostat => "R_b",
            Self::Lamp => "Đ",
            Self::Battery => "E",
            Self::AcSource => "u",
            Self::Switch => "K",
            Self::Capacitor => "C",
            Self::Inductor | Self::Lens | Self::DivergingLens => "L",
            Self::Diode => "D",
            Self::Spring => "k",
            Self::Force => "F",
            Self::Ammeter
            | Self::Voltmeter
            | Self::Led
            | Self::Fuse
            | Self::Motor
            | Self::Galvanometer
            | Self::WireHop
            | Self::Ray
            | Self::Mirror => "",
        }
    }

    pub(crate) fn name(self, m: &'static openmath_i18n::Messages) -> &'static str {
        let d = &m.dialogs;
        match self {
            Self::Resistor => d.circuit_part_resistor.as_str(),
            Self::Rheostat => d.circuit_part_rheostat.as_str(),
            Self::Lamp => d.circuit_part_lamp.as_str(),
            Self::Battery => d.circuit_part_battery.as_str(),
            Self::AcSource => d.circuit_part_ac.as_str(),
            Self::Switch => d.circuit_part_switch.as_str(),
            Self::Ammeter => d.circuit_part_ammeter.as_str(),
            Self::Voltmeter => d.circuit_part_voltmeter.as_str(),
            Self::Capacitor => d.circuit_part_capacitor.as_str(),
            Self::Inductor => d.circuit_part_inductor.as_str(),
            Self::Diode => d.circuit_part_diode.as_str(),
            Self::Led => d.circuit_part_led.as_str(),
            Self::Fuse => d.circuit_part_fuse.as_str(),
            Self::Motor => d.circuit_part_motor.as_str(),
            Self::Galvanometer => d.circuit_part_galvanometer.as_str(),
            Self::WireHop => d.circuit_part_hop.as_str(),
            Self::Spring => d.part_spring.as_str(),
            Self::Force => d.part_force.as_str(),
            Self::Ray => d.part_ray.as_str(),
            Self::Lens => d.part_lens.as_str(),
            Self::DivergingLens => d.part_diverging_lens.as_str(),
            Self::Mirror => d.part_mirror.as_str(),
        }
    }
}

/// One editable piece of a diagram, in grid units.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Item {
    /// A part drawn in the middle of segment `a`→`b`, wired to both ends. `side` (+1 / -1)
    /// says which side of the wire its label sits on.
    Part {
        part: Part,
        a: [f32; 2],
        b: [f32; 2],
        label: String,
        side: f32,
    },
    Wire {
        a: [f32; 2],
        b: [f32; 2],
    },
    /// Junction dot where branches meet.
    Dot {
        at: [f32; 2],
    },
    /// A ready-made figure (pendulum, lens, wave): moved and deleted as one block, with
    /// editable labels and angle.
    Figure {
        fig: Figure,
    },
    /// Free text: a point name (A, B, M, N) or any label, italic like textbook figures.
    Text {
        at: [f32; 2],
        text: String,
    },
}

/// Bounding box of `prims` without padding.
fn prims_box(prims: &[Prim]) -> ([f32; 2], [f32; 2]) {
    let (lo, hi) = Circuit {
        prims: prims.to_vec(),
    }
    .bounds();
    ([lo[0] + 0.3, lo[1] + 0.3], [hi[0] - 0.3, hi[1] - 0.3])
}

impl Item {
    #[must_use]
    pub(crate) fn prims(&self) -> Vec<Prim> {
        let mut b = Builder::new();
        match self {
            Self::Part {
                part,
                a,
                b: end,
                label,
                side,
            } => b.part(*part, *a, *end, label, *side),
            Self::Wire { a, b: end } => b.wire(*a, *end),
            Self::Dot { at } => b.dot(*at),
            Self::Figure { fig } => b.prims.extend(fig.prims()),
            Self::Text { at, text } => b.prims.push(Prim::Text {
                at: *at,
                text: text.clone(),
                size: LABEL_SIZE,
                italic: true,
            }),
        }
        b.prims
    }

    /// Centre of the item, the point it is dragged by.
    #[must_use]
    pub(crate) fn mid(&self) -> [f32; 2] {
        match self {
            Self::Part { a, b, .. } | Self::Wire { a, b } => {
                [f32::midpoint(a[0], b[0]), f32::midpoint(a[1], b[1])]
            }
            Self::Dot { at } | Self::Text { at, .. } => *at,
            Self::Figure { fig } => {
                let (lo, hi) = prims_box(&fig.prims());
                [f32::midpoint(lo[0], hi[0]), f32::midpoint(lo[1], hi[1])]
            }
        }
    }

    pub(crate) fn translate(&mut self, d: [f32; 2]) {
        let shift = |p: &mut [f32; 2]| {
            p[0] += d[0];
            p[1] += d[1];
        };
        match self {
            Self::Part { a, b, .. } | Self::Wire { a, b } => {
                shift(a);
                shift(b);
            }
            Self::Dot { at } | Self::Text { at, .. } => shift(at),
            Self::Figure { fig } => shift(&mut fig.offset),
        }
    }

    /// Connection points: where a wire or another part can attach.
    #[must_use]
    pub(crate) fn terminals(&self) -> Vec<[f32; 2]> {
        match self {
            Self::Part { a, b, .. } | Self::Wire { a, b } => vec![*a, *b],
            Self::Dot { at } => vec![*at],
            Self::Figure { .. } | Self::Text { .. } => Vec::new(),
        }
    }

    /// Distance from `p` to the item, for picking it under the pointer.
    fn distance(&self, p: [f32; 2]) -> f32 {
        match self {
            Self::Part { a, b, .. } | Self::Wire { a, b } => segment_distance(p, *a, *b),
            Self::Dot { at } | Self::Text { at, .. } => {
                ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2)).sqrt()
            }
            // Anywhere inside the figure's box picks it.
            Self::Figure { fig } => {
                let (lo, hi) = prims_box(&fig.prims());
                let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
                let dy = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
                (dx * dx + dy * dy).sqrt()
            }
        }
    }
}

fn segment_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0)
    };
    let q = [a[0] + d[0] * t, a[1] + d[1] * t];
    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Rounds to the editor grid (half units, so parts can sit between grid lines).
#[must_use]
pub(crate) fn snap(p: [f32; 2]) -> [f32; 2] {
    [(p[0] * 2.0).round() * 0.5, (p[1] * 2.0).round() * 0.5]
}

/// An editable diagram: what the teacher builds in the circuit editor.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct CircuitDoc {
    pub(crate) items: Vec<Item>,
}

/// Length of a freshly dropped part, in grid units.
const NEW_PART_LEN: f32 = 4.0;

impl CircuitDoc {
    pub(crate) fn part(&mut self, part: Part, a: [f32; 2], b: [f32; 2], label: &str, side: f32) {
        self.items.push(Item::Part {
            part,
            a,
            b,
            label: label.to_owned(),
            side,
        });
    }

    pub(crate) fn wire(&mut self, a: [f32; 2], b: [f32; 2]) {
        self.items.push(Item::Wire { a, b });
    }

    pub(crate) fn dot(&mut self, at: [f32; 2]) {
        self.items.push(Item::Dot { at });
    }

    /// Drops a horizontal `part` centred on `centre`; returns its index.
    pub(crate) fn add_part_at(&mut self, part: Part, centre: [f32; 2]) -> usize {
        let c = snap(centre);
        let half = NEW_PART_LEN * 0.5;
        self.part(
            part,
            [c[0] - half, c[1]],
            [c[0] + half, c[1]],
            part.default_label(),
            1.0,
        );
        self.items.len() - 1
    }

    /// Topmost item within reach of `p`. Parts win over the wires they sit on.
    #[must_use]
    pub(crate) fn hit(&self, p: [f32; 2]) -> Option<usize> {
        self.items
            .iter()
            .enumerate()
            .map(|(idx, item)| {
                let reach = match item {
                    Item::Part { .. } => 0.7,
                    Item::Wire { .. } => 0.35,
                    Item::Dot { .. } => 0.4,
                    Item::Figure { .. } => 0.2,
                    Item::Text { .. } => 0.6,
                };
                // Parts and wires drawn over a figure stay pickable.
                let bias = if matches!(item, Item::Figure { .. }) {
                    0.5
                } else {
                    0.0
                };
                let bias = bias
                    + if matches!(item, Item::Wire { .. }) {
                        0.2
                    } else {
                        0.0
                    };
                (idx, item.distance(p), reach, bias)
            })
            .filter(|(_, dist, reach, _)| dist <= reach)
            .min_by(|x, y| (x.1 + x.3).total_cmp(&(y.1 + y.3)))
            .map(|(idx, ..)| idx)
    }

    /// Turns a part or wire a quarter turn clockwise about its centre.
    pub(crate) fn rotate(&mut self, idx: usize) {
        let Some(item) = self.items.get_mut(idx) else {
            return;
        };
        let c = item.mid();
        let turn = |p: [f32; 2]| snap([c[0] - (p[1] - c[1]), c[1] + (p[0] - c[0])]);
        match item {
            Item::Part { a, b, .. } | Item::Wire { a, b } => {
                *a = turn(*a);
                *b = turn(*b);
            }
            Item::Dot { .. } | Item::Figure { .. } | Item::Text { .. } => {}
        }
    }

    /// Lengthens (`grow` > 0) or shortens a part or wire symmetrically, keeping its centre.
    pub(crate) fn resize(&mut self, idx: usize, grow: f32) {
        let Some(Item::Part { a, b, .. } | Item::Wire { a, b }) = self.items.get_mut(idx) else {
            return;
        };
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if len <= f32::EPSILON || len + grow * 2.0 < 2.0 {
            return;
        }
        let d = [(b[0] - a[0]) / len * grow, (b[1] - a[1]) / len * grow];
        *a = snap([a[0] - d[0], a[1] - d[1]]);
        *b = snap([b[0] + d[0], b[1] + d[1]]);
    }

    pub(crate) fn flip_label(&mut self, idx: usize) {
        if let Some(Item::Part { side, .. }) = self.items.get_mut(idx) {
            *side = -*side;
        }
    }

    /// Closest connection point to `p` within `reach`, ignoring item `skip`.
    #[must_use]
    pub(crate) fn nearest_terminal(
        &self,
        p: [f32; 2],
        reach: f32,
        skip: Option<usize>,
    ) -> Option<[f32; 2]> {
        self.items
            .iter()
            .enumerate()
            .filter(|(idx, _)| Some(*idx) != skip)
            .flat_map(|(_, item)| item.terminals())
            .map(|t| (t, dist(t, p)))
            .filter(|(_, d)| *d <= reach)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(t, _)| t)
    }

    /// Every connection point, for drawing the snap markers.
    #[must_use]
    pub(crate) fn all_terminals(&self) -> Vec<[f32; 2]> {
        self.items.iter().flat_map(Item::terminals).collect()
    }

    /// Adds a wire from `a` to `b`: straight when they line up, otherwise an L through the
    /// corner level with `a`. Junction dots appear where three or more branches meet.
    pub(crate) fn connect(&mut self, a: [f32; 2], b: [f32; 2]) {
        if dist(a, b) < 0.01 {
            return;
        }
        if (a[0] - b[0]).abs() < 0.01 || (a[1] - b[1]).abs() < 0.01 {
            self.wire(a, b);
        } else {
            let corner = [b[0], a[1]];
            self.wire(a, corner);
            self.wire(corner, b);
        }
        self.add_junction_dot(a);
        self.add_junction_dot(b);
    }

    /// Puts a dot at `p` when three or more branches meet there and none is drawn yet.
    pub(crate) fn add_junction_dot(&mut self, p: [f32; 2]) {
        let mut branches = 0;
        for item in &self.items {
            match item {
                Item::Dot { at } if dist(*at, p) < 0.01 => return,
                Item::Dot { .. } | Item::Figure { .. } | Item::Text { .. } => {}
                Item::Part { a, b, .. } | Item::Wire { a, b } => {
                    if dist(*a, p) < 0.01 || dist(*b, p) < 0.01 {
                        branches += 1;
                    } else if matches!(item, Item::Wire { .. })
                        && segment_distance(p, *a, *b) < 0.01
                    {
                        // A wire running straight through the point counts twice.
                        branches += 2;
                    }
                }
            }
        }
        if branches >= 3 {
            self.dot(p);
        }
    }

    #[must_use]
    pub(crate) fn to_circuit(&self) -> Circuit {
        Circuit {
            prims: self.items.iter().flat_map(Item::prims).collect(),
        }
    }

    /// Moves the whole drawing so its top-left corner sits at `corner` (grid units).
    pub(crate) fn place_at(&mut self, corner: [f32; 2]) {
        if self.items.is_empty() {
            return;
        }
        let (lo, _) = self.to_circuit().bounds();
        let d = snap([corner[0] - lo[0], corner[1] - lo[1]]);
        for item in &mut self.items {
            item.translate(d);
        }
    }
}

/// A finished diagram.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Circuit {
    pub(crate) prims: Vec<Prim>,
}

const STROKE_UNITS: f32 = 0.06;
const LABEL_SIZE: f32 = 0.62;

struct Builder {
    prims: Vec<Prim>,
}

impl Builder {
    const fn new() -> Self {
        Self { prims: Vec::new() }
    }

    fn wire(&mut self, a: [f32; 2], b: [f32; 2]) {
        self.prims.push(Prim::Line(a, b));
    }

    fn dot(&mut self, at: [f32; 2]) {
        self.prims.push(Prim::Dot(at, 0.11));
    }

    /// Places `part` in the middle of segment `a`→`b` (axis aligned), wiring both ends.
    /// `label_side` is +1 or -1: which side of the wire the label goes on.
    fn part(&mut self, part: Part, a: [f32; 2], b: [f32; 2], label: &str, label_side: f32) {
        let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2))
            .sqrt()
            .max(1e-3);
        let dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        // Perpendicular pointing "up" for horizontal wires and "left" for vertical ones.
        let perp = [dir[1], -dir[0]];
        let at = |t: f32, n: f32| {
            [
                mid[0] + dir[0] * t + perp[0] * n,
                mid[1] + dir[1] * t + perp[1] * n,
            ]
        };

        if matches!(
            part,
            Part::Force | Part::Ray | Part::Lens | Part::DivergingLens | Part::Mirror
        ) {
            self.free_part(part, a, b, label, label_side);
            return;
        }
        let half = match part {
            Part::Resistor | Part::Rheostat => 0.9,
            Part::Lamp
            | Part::Ammeter
            | Part::Voltmeter
            | Part::AcSource
            | Part::Motor
            | Part::Galvanometer => 0.45,
            Part::Battery | Part::Capacitor => 0.13,
            Part::Switch | Part::Fuse => 0.6,
            Part::Inductor => 0.8,
            Part::Diode | Part::Led | Part::WireHop => 0.35,
            Part::Spring => (len * 0.5 - 0.35).max(0.5),
            Part::Force | Part::Ray | Part::Lens | Part::DivergingLens | Part::Mirror => 0.0,
        };
        self.wire(a, at(-half, 0.0));
        self.wire(at(half, 0.0), b);

        let mut label_n = 0.62;
        match part {
            Part::Resistor | Part::Rheostat => {
                let c1 = at(-0.9, -0.28);
                let c2 = at(0.9, 0.28);
                self.prims.push(Prim::Rect(
                    [c1[0].min(c2[0]), c1[1].min(c2[1])],
                    [c1[0].max(c2[0]), c1[1].max(c2[1])],
                ));
                if part == Part::Rheostat {
                    // Slider arrow across the body.
                    let tail = at(-0.75, -0.55);
                    let tip = at(0.75, 0.55);
                    self.prims.push(Prim::Line(tail, tip));
                    self.arrow_head(tail, tip);
                    label_n = 0.95;
                }
            }
            Part::Lamp => {
                self.prims.push(Prim::Circle(mid, 0.45));
                let d = 0.45 * std::f32::consts::FRAC_1_SQRT_2;
                self.wire(at(-d, -d), at(d, d));
                self.wire(at(-d, d), at(d, -d));
                label_n = 0.8;
            }
            Part::Ammeter | Part::Voltmeter | Part::Motor | Part::Galvanometer => {
                self.prims.push(Prim::Circle(mid, 0.45));
                self.prims.push(Prim::Text {
                    at: mid,
                    text: match part {
                        Part::Ammeter => "A",
                        Part::Voltmeter => "V",
                        Part::Motor => "M",
                        _ => "G",
                    }
                    .to_owned(),
                    size: 0.55,
                    italic: false,
                });
                label_n = 0.0;
            }
            Part::AcSource => {
                self.prims.push(Prim::Circle(mid, 0.45));
                let wave = (0..=16)
                    .map(|i| {
                        let t = -0.27 + 0.54 * (i as f32) / 16.0;
                        let n = 0.13 * (t / 0.27 * std::f32::consts::PI).sin();
                        at(t, n)
                    })
                    .collect();
                self.prims.push(Prim::Poly(wave));
                label_n = 0.8;
            }
            Part::Battery => {
                // Long thin plate is the positive pole, short one the negative.
                self.wire(at(-0.13, -0.5), at(-0.13, 0.5));
                self.wire(at(0.13, -0.28), at(0.13, 0.28));
                self.prims.push(Prim::Text {
                    at: at(-0.42, 0.42),
                    text: "+".to_owned(),
                    size: 0.5,
                    italic: false,
                });
                self.prims.push(Prim::Text {
                    at: at(0.42, 0.42),
                    text: "−".to_owned(),
                    size: 0.5,
                    italic: false,
                });
                label_n = 0.85;
            }
            Part::Capacitor => {
                self.wire(at(-0.13, -0.45), at(-0.13, 0.45));
                self.wire(at(0.13, -0.45), at(0.13, 0.45));
                label_n = 0.75;
            }
            Part::Switch => {
                self.prims.push(Prim::Dot(at(-0.6, 0.0), 0.08));
                self.prims.push(Prim::Dot(at(0.6, 0.0), 0.08));
                self.wire(at(-0.6, 0.0), at(0.5, 0.45));
                label_n = 0.75;
            }
            Part::Inductor => {
                let mut coil = Vec::new();
                for bump in 0..4 {
                    let start = -0.8 + 0.4 * bump as f32;
                    for i in 0..=8 {
                        let a = std::f32::consts::PI * (i as f32) / 8.0;
                        coil.push(at(start + 0.2 - 0.2 * a.cos(), 0.22 * a.sin()));
                    }
                }
                self.prims.push(Prim::Poly(coil));
                label_n = 0.65;
            }
            Part::Diode | Part::Led => {
                // Triangle pointing along the current, bar at its tip.
                self.prims.push(Prim::Poly(vec![
                    at(-0.35, -0.35),
                    at(0.35, 0.0),
                    at(-0.35, 0.35),
                    at(-0.35, -0.35),
                ]));
                self.wire(at(0.35, -0.35), at(0.35, 0.35));
                if part == Part::Led {
                    for t in [-0.1, 0.25] {
                        let tail = at(t, 0.5);
                        let tip = at(t + 0.35, 0.95);
                        self.prims.push(Prim::Line(tail, tip));
                        self.arrow_head(tail, tip);
                    }
                    label_n = 1.2;
                } else {
                    label_n = 0.75;
                }
            }
            Part::Fuse => {
                let c1 = at(-0.6, -0.2);
                let c2 = at(0.6, 0.2);
                self.prims.push(Prim::Rect(
                    [c1[0].min(c2[0]), c1[1].min(c2[1])],
                    [c1[0].max(c2[0]), c1[1].max(c2[1])],
                ));
                self.wire(at(-0.6, 0.0), at(0.6, 0.0));
                label_n = 0.6;
            }
            Part::Spring => {
                let zigs = 10;
                let mut pts = Vec::new();
                for i in 0..=zigs {
                    let t = -half + 2.0 * half * (i as f32) / (zigs as f32);
                    let n = if i == 0 || i == zigs {
                        0.0
                    } else if i % 2 == 0 {
                        -0.3
                    } else {
                        0.3
                    };
                    pts.push(at(t, n));
                }
                self.prims.push(Prim::Poly(pts));
                label_n = 0.75;
            }
            Part::WireHop => {
                let hop = (0..=12)
                    .map(|i| {
                        let t = std::f32::consts::PI * (i as f32) / 12.0;
                        at(-0.35 * t.cos(), 0.35 * t.sin())
                    })
                    .collect();
                self.prims.push(Prim::Poly(hop));
                label_n = 0.0;
            }
            Part::Force | Part::Ray | Part::Lens | Part::DivergingLens | Part::Mirror => {}
        }
        if !label.is_empty() {
            let n = if label_n == 0.0 { 0.85 } else { label_n };
            self.prims.push(Prim::Text {
                at: at(0.0, n * label_side),
                text: label.to_owned(),
                size: LABEL_SIZE,
                italic: true,
            });
        }
    }

    /// Parts drawn on the segment itself, with no wire leads: vectors, rays and optics.
    fn free_part(&mut self, part: Part, a: [f32; 2], b: [f32; 2], label: &str, side: f32) {
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2))
            .sqrt()
            .max(1e-3);
        let dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        let perp = [dir[1], -dir[0]];
        let off = |p: [f32; 2], t: f32, n: f32| {
            [
                p[0] + dir[0] * t + perp[0] * n,
                p[1] + dir[1] * t + perp[1] * n,
            ]
        };
        let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        self.prims.push(Prim::Line(a, b));
        let label_at = match part {
            Part::Force => {
                self.arrow_head_sized(a, b, 0.38);
                off(b, -0.5, 0.65 * side)
            }
            Part::Ray => {
                let tip = off(mid, 0.2, 0.0);
                self.arrow_head_sized(a, tip, 0.34);
                off(mid, 0.0, 0.6 * side)
            }
            Part::Lens | Part::DivergingLens => {
                // Converging: heads point out of the lens; diverging: into it.
                let out = if part == Part::Lens { 1.0 } else { -1.0 };
                for (end, sign) in [(a, -1.0_f32), (b, 1.0)] {
                    let back = off(end, -0.38 * sign * out, 0.0);
                    self.prims.push(Prim::Poly(vec![
                        off(back, 0.0, 0.32),
                        end,
                        off(back, 0.0, -0.32),
                    ]));
                }
                off(b, 0.55, 0.0)
            }
            _ => {
                // Mirror: hatch on the side away from the label.
                let mut t = 0.25;
                while t < len {
                    let p = off(a, t, 0.0);
                    self.prims.push(Prim::Line(p, off(p, -0.28, -0.4 * side)));
                    t += 0.45;
                }
                off(mid, 0.0, 0.6 * side)
            }
        };
        if label.is_empty() {
            return;
        }
        self.prims.push(Prim::Text {
            at: label_at,
            text: label.to_owned(),
            size: LABEL_SIZE,
            italic: true,
        });
        if part == Part::Force {
            // Arrow over the name, as vectors are written.
            #[allow(clippy::cast_precision_loss)]
            let base_len = label.split('_').next().map_or(1, |s| s.chars().count()) as f32;
            let half = (base_len * LABEL_SIZE * 0.32).max(0.22);
            let y = label_at[1] - LABEL_SIZE * 0.62;
            let x = label_at[0]
                - if label.contains('_') {
                    LABEL_SIZE * 0.25
                } else {
                    0.0
                };
            self.prims.push(Prim::Line([x - half, y], [x + half, y]));
            self.arrow_head_sized([x - half, y], [x + half, y], 0.16);
        }
    }

    fn arrow_head_sized(&mut self, tail: [f32; 2], tip: [f32; 2], size: f32) {
        let len = ((tip[0] - tail[0]).powi(2) + (tip[1] - tail[1]).powi(2))
            .sqrt()
            .max(1e-3);
        let d = [(tip[0] - tail[0]) / len, (tip[1] - tail[1]) / len];
        let p = [-d[1], d[0]];
        let back = [tip[0] - d[0] * size, tip[1] - d[1] * size];
        self.prims.push(Prim::Poly(vec![
            [back[0] + p[0] * size * 0.45, back[1] + p[1] * size * 0.45],
            tip,
            [back[0] - p[0] * size * 0.45, back[1] - p[1] * size * 0.45],
        ]));
    }

    fn arrow_head(&mut self, tail: [f32; 2], tip: [f32; 2]) {
        let len = ((tip[0] - tail[0]).powi(2) + (tip[1] - tail[1]).powi(2))
            .sqrt()
            .max(1e-3);
        let d = [(tip[0] - tail[0]) / len, (tip[1] - tail[1]) / len];
        let p = [-d[1], d[0]];
        let back = [tip[0] - d[0] * 0.25, tip[1] - d[1] * 0.25];
        self.prims.push(Prim::Poly(vec![
            [back[0] + p[0] * 0.12, back[1] + p[1] * 0.12],
            tip,
            [back[0] - p[0] * 0.12, back[1] - p[1] * 0.12],
        ]));
    }
}

/// Built-in template identifiers, in gallery order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CircuitTemplate {
    Series,
    Parallel,
    MeasureUi,
    LampRheostat,
    Rlc,
    LcOscillator,
}

impl CircuitTemplate {
    pub(crate) const ALL: [Self; 6] = [
        Self::Series,
        Self::Parallel,
        Self::MeasureUi,
        Self::LampRheostat,
        Self::Rlc,
        Self::LcOscillator,
    ];

    pub(crate) fn title(self, m: &'static openmath_i18n::Messages) -> &'static str {
        match self {
            Self::Series => m.dialogs.circuit_series.as_str(),
            Self::Parallel => m.dialogs.circuit_parallel.as_str(),
            Self::MeasureUi => m.dialogs.circuit_measure.as_str(),
            Self::LampRheostat => m.dialogs.circuit_rheostat.as_str(),
            Self::Rlc => m.dialogs.circuit_rlc.as_str(),
            Self::LcOscillator => m.dialogs.circuit_lc.as_str(),
        }
    }

    /// The template as an editable drawing.
    #[must_use]
    pub(crate) fn doc(self) -> CircuitDoc {
        let mut c = CircuitDoc::default();
        match self {
            Self::Series => {
                c.part(Part::Battery, [0.0, 0.0], [5.0, 0.0], "E", 1.0);
                c.part(Part::Switch, [5.0, 0.0], [10.0, 0.0], "K", 1.0);
                c.part(Part::Ammeter, [10.0, 0.0], [10.0, 5.0], "", -1.0);
                c.part(Part::Resistor, [10.0, 5.0], [5.0, 5.0], "R₂", 1.0);
                c.part(Part::Resistor, [5.0, 5.0], [0.0, 5.0], "R₁", 1.0);
                c.part(Part::Lamp, [0.0, 5.0], [0.0, 0.0], "Đ", 1.0);
            }
            Self::Parallel => {
                c.part(Part::Battery, [0.0, 0.0], [5.0, 0.0], "E", 1.0);
                c.part(Part::Switch, [5.0, 0.0], [10.0, 0.0], "K", 1.0);
                c.part(Part::Ammeter, [10.0, 0.0], [10.0, 3.5], "", -1.0);
                c.wire([10.0, 3.5], [8.0, 3.5]);
                c.part(Part::Resistor, [8.0, 3.5], [2.0, 3.5], "R₁", 1.0);
                c.wire([8.0, 3.5], [8.0, 6.0]);
                c.part(Part::Resistor, [8.0, 6.0], [2.0, 6.0], "R₂", -1.0);
                c.wire([2.0, 6.0], [2.0, 3.5]);
                c.wire([2.0, 3.5], [0.0, 3.5]);
                c.wire([0.0, 3.5], [0.0, 0.0]);
                c.dot([8.0, 3.5]);
                c.dot([2.0, 3.5]);
            }
            Self::MeasureUi => {
                c.part(Part::Battery, [0.0, 0.0], [5.0, 0.0], "E", 1.0);
                c.part(Part::Switch, [5.0, 0.0], [10.0, 0.0], "K", 1.0);
                c.part(Part::Ammeter, [10.0, 0.0], [10.0, 4.0], "", -1.0);
                c.wire([10.0, 4.0], [7.5, 4.0]);
                c.part(Part::Resistor, [7.5, 4.0], [2.5, 4.0], "R", 1.0);
                c.wire([2.5, 4.0], [0.0, 4.0]);
                c.wire([0.0, 4.0], [0.0, 0.0]);
                c.wire([7.5, 4.0], [7.5, 6.0]);
                c.part(Part::Voltmeter, [7.5, 6.0], [2.5, 6.0], "", 1.0);
                c.wire([2.5, 6.0], [2.5, 4.0]);
                c.dot([7.5, 4.0]);
                c.dot([2.5, 4.0]);
            }
            Self::LampRheostat => {
                c.part(Part::Battery, [0.0, 0.0], [5.0, 0.0], "E", 1.0);
                c.part(Part::Switch, [5.0, 0.0], [10.0, 0.0], "K", 1.0);
                c.part(Part::Lamp, [10.0, 0.0], [10.0, 5.0], "Đ", -1.0);
                c.part(Part::Rheostat, [10.0, 5.0], [0.0, 5.0], "R_b", -1.0);
                c.part(Part::Ammeter, [0.0, 5.0], [0.0, 0.0], "", 1.0);
            }
            Self::Rlc => {
                c.part(Part::AcSource, [0.0, 0.0], [10.0, 0.0], "u", 1.0);
                c.wire([10.0, 0.0], [10.0, 4.0]);
                c.part(Part::Capacitor, [10.0, 4.0], [6.67, 4.0], "C", -1.0);
                c.part(Part::Inductor, [6.67, 4.0], [3.33, 4.0], "L", -1.0);
                c.part(Part::Resistor, [3.33, 4.0], [0.0, 4.0], "R", -1.0);
                c.wire([0.0, 4.0], [0.0, 0.0]);
            }
            Self::LcOscillator => {
                c.part(Part::Switch, [0.0, 0.0], [6.0, 0.0], "K", 1.0);
                c.part(Part::Inductor, [6.0, 0.0], [6.0, 5.0], "L", -1.0);
                c.wire([6.0, 5.0], [0.0, 5.0]);
                c.part(Part::Capacitor, [0.0, 5.0], [0.0, 0.0], "C", 1.0);
            }
        }
        c
    }
}

impl Circuit {
    /// Bounding box `(min, max)` in grid units, padded for labels and stroke.
    #[must_use]
    pub(crate) fn bounds(&self) -> ([f32; 2], [f32; 2]) {
        let mut lo = [f32::MAX, f32::MAX];
        let mut hi = [f32::MIN, f32::MIN];
        let mut grow = |p: [f32; 2], r: f32| {
            lo[0] = lo[0].min(p[0] - r);
            lo[1] = lo[1].min(p[1] - r);
            hi[0] = hi[0].max(p[0] + r);
            hi[1] = hi[1].max(p[1] + r);
        };
        for prim in &self.prims {
            match prim {
                Prim::Line(a, b) | Prim::Rect(a, b) => {
                    grow(*a, 0.0);
                    grow(*b, 0.0);
                }
                Prim::Poly(points) => points.iter().for_each(|p| grow(*p, 0.0)),
                Prim::Circle(c, r) | Prim::Dot(c, r) => grow(*c, *r),
                Prim::Text { at, size, .. } => grow(*at, size * 0.6),
            }
        }
        if lo[0] > hi[0] {
            return ([0.0, 0.0], [1.0, 1.0]);
        }
        let pad = 0.3;
        ([lo[0] - pad, lo[1] - pad], [hi[0] + pad, hi[1] + pad])
    }

    /// Standalone SVG at `unit_px` pixels per grid unit (black ink, for Word).
    #[must_use]
    pub(crate) fn to_svg(&self, unit_px: f32) -> String {
        let (lo, hi) = self.bounds();
        let w = (hi[0] - lo[0]) * unit_px;
        let h = (hi[1] - lo[1]) * unit_px;
        let map = |p: [f32; 2]| ((p[0] - lo[0]) * unit_px, (p[1] - lo[1]) * unit_px);
        let stroke = STROKE_UNITS * unit_px;
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.1}\" height=\"{h:.1}\" \
             viewBox=\"0 0 {w:.1} {h:.1}\"><g fill=\"none\" stroke=\"#000\" \
             stroke-width=\"{stroke:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">"
        );
        let mut texts = String::new();
        for prim in &self.prims {
            match prim {
                Prim::Line(a, b) => {
                    let (x1, y1) = map(*a);
                    let (x2, y2) = map(*b);
                    out.push_str(&format!(
                        "<line x1=\"{x1:.1}\" y1=\"{y1:.1}\" x2=\"{x2:.1}\" y2=\"{y2:.1}\"/>"
                    ));
                }
                Prim::Poly(points) => {
                    let pts: Vec<String> = points
                        .iter()
                        .map(|p| {
                            let (x, y) = map(*p);
                            format!("{x:.1},{y:.1}")
                        })
                        .collect();
                    out.push_str(&format!("<polyline points=\"{}\"/>", pts.join(" ")));
                }
                Prim::Rect(a, b) => {
                    let (x, y) = map(*a);
                    let (x2, y2) = map(*b);
                    out.push_str(&format!(
                        "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"#fff\"/>",
                        x2 - x,
                        y2 - y
                    ));
                }
                Prim::Circle(c, r) => {
                    let (x, y) = map(*c);
                    out.push_str(&format!(
                        "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{:.1}\" fill=\"#fff\"/>",
                        r * unit_px
                    ));
                }
                Prim::Dot(c, r) => {
                    let (x, y) = map(*c);
                    out.push_str(&format!(
                        "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{:.1}\" fill=\"#000\"/>",
                        r * unit_px
                    ));
                }
                Prim::Text {
                    at,
                    text,
                    size,
                    italic,
                } => {
                    let (x, y) = map(*at);
                    let style = if *italic {
                        " font-style=\"italic\""
                    } else {
                        ""
                    };
                    texts.push_str(&format!(
                        "<text x=\"{x:.1}\" y=\"{y:.1}\" font-family=\"STIX Two Text, Times New Roman, serif\" \
                         font-size=\"{:.1}\"{style} text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                        size * unit_px,
                        svg_text(text)
                    ));
                }
            }
        }
        out.push_str("</g><g fill=\"#000\">");
        out.push_str(&texts);
        out.push_str("</g></svg>");
        out
    }
}

/// Escapes text for SVG and turns the `R_b` shorthand into a real subscript.
fn svg_text(text: &str) -> String {
    let escaped = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    match escaped.split_once('_') {
        Some((base, sub)) => {
            // `dy` instead of `baseline-shift`: the PNG rasterizer ignores the latter.
            // Numeric subscripts (m₁, α₂) are upright, as in textbooks.
            let upright = if sub.chars().all(|c| c.is_ascii_digit()) {
                " font-style=\"normal\""
            } else {
                ""
            };
            format!("{base}<tspan dy=\"0.3em\" font-size=\"70%\"{upright}>{sub}</tspan>")
        }
        None => escaped,
    }
}

/// Paints `circuit` scaled to fit the element, in `ink` (preview and gallery thumbnails).
pub(crate) fn render_circuit(circuit: &Circuit, ink: Hsla, width: f32, height: f32) -> AnyElement {
    let circuit = circuit.clone();
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| paint_circuit(&circuit, bounds, ink, window, cx),
    )
    .w(px(width))
    .h(px(height))
    .flex_shrink_0()
    .into_any_element()
}

fn paint_circuit(
    circuit: &Circuit,
    bounds: gpui_kit::Bounds<Pixels>,
    ink: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let (lo, hi) = circuit.bounds();
    let bw = f32::from(bounds.size.width);
    let bh = f32::from(bounds.size.height);
    let unit = (bw / (hi[0] - lo[0])).min(bh / (hi[1] - lo[1]));
    let off_x = f32::from(bounds.origin.x) + (bw - (hi[0] - lo[0]) * unit) * 0.5;
    let off_y = f32::from(bounds.origin.y) + (bh - (hi[1] - lo[1]) * unit) * 0.5;
    paint_prims(
        &circuit.prims,
        point(px(off_x), px(off_y)),
        lo,
        unit,
        ink,
        window,
        cx,
    );
}

/// Paints primitives at a fixed scale: grid point `lo` lands on `origin`, `unit` px per unit.
pub(crate) fn paint_prims(
    prims: &[Prim],
    origin: Point<Pixels>,
    lo: [f32; 2],
    unit: f32,
    ink: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let (off_x, off_y) = (f32::from(origin.x), f32::from(origin.y));
    let map = |p: [f32; 2]| -> Point<Pixels> {
        point(
            px(off_x + (p[0] - lo[0]) * unit),
            px(off_y + (p[1] - lo[1]) * unit),
        )
    };
    let stroke = (STROKE_UNITS * unit).max(1.0);

    let stroke_path = |pts: &[Point<Pixels>], closed: bool, window: &mut Window| {
        let mut b = PathBuilder::stroke(px(stroke));
        if let Some(first) = pts.first() {
            b.move_to(*first);
            for p in &pts[1..] {
                b.line_to(*p);
            }
            if closed {
                b.close();
            }
        }
        if let Ok(path) = b.build() {
            window.paint_path(path, ink);
        }
    };
    let circle = |c: Point<Pixels>, r: f32, fill: bool, window: &mut Window| {
        let mut b = if fill {
            PathBuilder::fill()
        } else {
            PathBuilder::stroke(px(stroke))
        };
        let left = point(c.x - px(r), c.y);
        let right = point(c.x + px(r), c.y);
        b.move_to(left);
        b.arc_to(point(px(r), px(r)), px(0.0), false, true, right);
        b.arc_to(point(px(r), px(r)), px(0.0), false, true, left);
        b.close();
        if let Ok(path) = b.build() {
            window.paint_path(path, ink);
        }
    };

    for prim in prims {
        match prim {
            Prim::Line(a, b) => stroke_path(&[map(*a), map(*b)], false, window),
            Prim::Poly(points) => {
                let pts: Vec<Point<Pixels>> = points.iter().map(|p| map(*p)).collect();
                stroke_path(&pts, false, window);
            }
            Prim::Rect(a, b) => {
                let pts = [map(*a), map([b[0], a[1]]), map(*b), map([a[0], b[1]])];
                stroke_path(&pts, true, window);
            }
            Prim::Circle(c, r) => circle(map(*c), r * unit, false, window),
            Prim::Dot(c, r) => circle(map(*c), (r * unit).max(1.5), true, window),
            Prim::Text {
                at,
                text,
                size,
                italic,
            } => {
                paint_label(text, map(*at), size * unit, *italic, ink, window, cx);
            }
        }
    }
}

fn paint_label(
    text: &str,
    centre: Point<Pixels>,
    font_px: f32,
    italic: bool,
    ink: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let (base, sub) = text
        .split_once('_')
        .map_or((text, None), |(b, s)| (b, Some(s)));
    let mut font = window.text_style().font();
    font.family = MATH_FONT.into();
    if italic {
        font.style = FontStyle::Italic;
    }
    let shape = |s: &str, size: f32, upright: bool, window: &mut Window| {
        let label: SharedString = s.to_owned().into();
        let mut font = font.clone();
        if upright {
            font.style = FontStyle::Normal;
        }
        let run = TextRun {
            len: label.len(),
            font,
            color: ink,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(label, px(size), &[run], None)
    };
    let main = shape(base, font_px, false, window);
    // Numeric subscripts (m₁, α₂) are upright, as in textbooks.
    let sub_line = sub.map(|s| {
        let digits = s.chars().all(|c| c.is_ascii_digit());
        shape(s, font_px * 0.7, digits, window)
    });
    let main_w = f32::from(main.width);
    let sub_w = sub_line.as_ref().map_or(0.0, |l| f32::from(l.width));
    let total = main_w + sub_w;
    let x0 = f32::from(centre.x) - total * 0.5;
    let y0 = f32::from(centre.y) - font_px * 0.62;
    let _ = main.paint(
        point(px(x0), px(y0)),
        px(font_px * 1.25),
        TextAlign::Left,
        None,
        window,
        cx,
    );
    if let Some(line) = sub_line {
        let _ = line.paint(
            point(px(x0 + main_w), px(y0 + font_px * 0.45)),
            px(font_px * 0.9),
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::CircuitTemplate;

    #[test]
    fn every_template_builds_and_exports_svg() {
        for template in CircuitTemplate::ALL {
            let circuit = template.doc().to_circuit();
            assert!(circuit.prims.len() > 5, "{template:?} too sparse");
            let (lo, hi) = circuit.bounds();
            assert!(hi[0] > lo[0] && hi[1] > lo[1]);
            let svg = circuit.to_svg(28.0);
            assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
        }
    }
}
