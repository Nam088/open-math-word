//! Ready-made physics figures (mechanics, optics, waves) drawn the way Vietnamese physics
//! textbooks draw them: hatched supports, dashed reference lines, angle arcs, labelled
//! vectors and light rays with direction marks.
//!
//! A figure is parametric: its labels, its main angle and its orientation can be changed
//! after it is placed, and it is rebuilt from those values each time it is drawn.
//!
//! Short names (`a`, `b`, `u`, `n`, `t`) are the usual geometry ones: segment ends, unit
//! direction, unit normal, parameter.
//!
//! Each figure is a list of circuit primitives, so it shares the circuit editor's grid,
//! preview painter and black-ink SVG export for Word.

use std::f32::consts::{FRAC_PI_2, PI};

use crate::circuit::{Circuit, CircuitDoc, Item, Prim};

/// Label size in grid units (matches circuit part labels).
const LABEL: f32 = 0.62;

/// Which tab of the diagram dialog a figure or part belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Subject {
    Circuit,
    Mechanics,
    Optics,
    Waves,
    /// Electric and magnetic fields, transformer.
    Fields,
}

impl Subject {
    pub(crate) const ALL: [Self; 5] = [
        Self::Circuit,
        Self::Mechanics,
        Self::Optics,
        Self::Waves,
        Self::Fields,
    ];

    pub(crate) fn title(self, m: &'static openmath_i18n::Messages) -> &'static str {
        let d = &m.dialogs;
        match self {
            Self::Circuit => d.subject_circuit.as_str(),
            Self::Mechanics => d.subject_mechanics.as_str(),
            Self::Optics => d.subject_optics.as_str(),
            Self::Waves => d.subject_waves.as_str(),
            Self::Fields => d.subject_fields.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FigureKind {
    SimplePendulum,
    HangingSpring,
    HorizontalSpring,
    DoublePendulum,
    FixedPulley,
    MovablePulley,
    Atwood,
    Incline,
    ConvergingLens,
    DivergingLens,
    PlaneMirror,
    Refraction,
    Prism,
    ConcaveMirror,
    TransverseWave,
    StandingWave,
    PointCharges,
    Dipole,
    UniformField,
    WireField,
    Transformer,
}

impl FigureKind {
    pub(crate) const ALL: [Self; 21] = [
        Self::SimplePendulum,
        Self::HangingSpring,
        Self::HorizontalSpring,
        Self::DoublePendulum,
        Self::FixedPulley,
        Self::MovablePulley,
        Self::Atwood,
        Self::Incline,
        Self::ConvergingLens,
        Self::DivergingLens,
        Self::PlaneMirror,
        Self::Refraction,
        Self::Prism,
        Self::ConcaveMirror,
        Self::TransverseWave,
        Self::StandingWave,
        Self::PointCharges,
        Self::Dipole,
        Self::UniformField,
        Self::WireField,
        Self::Transformer,
    ];

    pub(crate) const fn subject(self) -> Subject {
        match self {
            Self::SimplePendulum
            | Self::HangingSpring
            | Self::HorizontalSpring
            | Self::DoublePendulum
            | Self::FixedPulley
            | Self::MovablePulley
            | Self::Atwood
            | Self::Incline => Subject::Mechanics,
            Self::ConvergingLens
            | Self::DivergingLens
            | Self::PlaneMirror
            | Self::Refraction
            | Self::Prism
            | Self::ConcaveMirror => Subject::Optics,
            Self::TransverseWave | Self::StandingWave => Subject::Waves,
            Self::PointCharges
            | Self::Dipole
            | Self::UniformField
            | Self::WireField
            | Self::Transformer => Subject::Fields,
        }
    }

    pub(crate) fn title(self, m: &'static openmath_i18n::Messages) -> &'static str {
        let d = &m.dialogs;
        match self {
            Self::SimplePendulum => d.mech_simple_pendulum.as_str(),
            Self::HangingSpring => d.mech_hanging_spring.as_str(),
            Self::HorizontalSpring => d.mech_horizontal_spring.as_str(),
            Self::DoublePendulum => d.mech_double_pendulum.as_str(),
            Self::FixedPulley => d.mech_fixed_pulley.as_str(),
            Self::MovablePulley => d.mech_movable_pulley.as_str(),
            Self::Atwood => d.mech_atwood.as_str(),
            Self::Incline => d.mech_incline.as_str(),
            Self::ConvergingLens => d.opt_converging.as_str(),
            Self::DivergingLens => d.opt_diverging.as_str(),
            Self::PlaneMirror => d.opt_mirror.as_str(),
            Self::Refraction => d.opt_refraction.as_str(),
            Self::TransverseWave => d.wave_transverse.as_str(),
            Self::StandingWave => d.wave_standing.as_str(),
            Self::Prism => d.opt_prism.as_str(),
            Self::ConcaveMirror => d.opt_concave.as_str(),
            Self::PointCharges => d.em_point_charges.as_str(),
            Self::Dipole => d.em_dipole.as_str(),
            Self::UniformField => d.em_uniform.as_str(),
            Self::WireField => d.em_wire.as_str(),
            Self::Transformer => d.em_transformer.as_str(),
        }
    }

    /// Default and allowed range (degrees) of the figure's main angle, if it has one.
    #[must_use]
    pub(crate) const fn angle_range(self) -> Option<(f32, f32, f32)> {
        match self {
            Self::SimplePendulum => Some((30.0, 10.0, 60.0)),
            Self::DoublePendulum => Some((22.0, 10.0, 35.0)),
            Self::Incline => Some((30.0, 10.0, 40.0)),
            Self::PlaneMirror => Some((40.0, 15.0, 70.0)),
            Self::Refraction => Some((45.0, 10.0, 80.0)),
            _ => None,
        }
    }

    /// The figure as one movable block in the editor.
    #[must_use]
    pub(crate) fn doc(self) -> CircuitDoc {
        CircuitDoc {
            items: vec![Item::Figure {
                fig: Figure::new(self),
            }],
        }
    }
}

/// A placed figure: what it is plus everything the teacher changed on it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Figure {
    pub(crate) kind: FigureKind,
    /// Main angle in degrees (pendulum swing, incline, angle of incidence).
    pub(crate) angle: f32,
    /// Label overrides, in the order the figure draws its labels. A missing entry keeps the
    /// default label; an empty one hides that label.
    pub(crate) labels: Vec<String>,
    /// Drawn left-right mirrored.
    pub(crate) mirrored: bool,
    /// Where the figure was moved to, in grid units.
    pub(crate) offset: [f32; 2],
}

impl Figure {
    #[must_use]
    pub(crate) fn new(kind: FigureKind) -> Self {
        Self {
            kind,
            angle: kind.angle_range().map_or(0.0, |(d, _, _)| d),
            labels: Vec::new(),
            mirrored: false,
            offset: [0.0, 0.0],
        }
    }

    #[must_use]
    pub(crate) fn prims(&self) -> Vec<Prim> {
        self.build().0
    }

    /// The labels the figure shows now, comma separated, for the label field.
    #[must_use]
    pub(crate) fn label_list(&self) -> String {
        self.build().1.join(", ")
    }

    /// Takes the label field's text: labels separated by commas.
    pub(crate) fn set_labels(&mut self, text: &str) {
        self.labels = text.split(',').map(|s| s.trim().to_owned()).collect();
    }

    /// Changes the main angle by `delta` degrees within the figure's range.
    pub(crate) fn step_angle(&mut self, delta: f32) {
        if let Some((_, lo, hi)) = self.kind.angle_range() {
            self.angle = (self.angle + delta).clamp(lo, hi);
        }
    }

    fn build(&self) -> (Vec<Prim>, Vec<String>) {
        let mut f = Fig {
            prims: Vec::new(),
            overrides: &self.labels,
            names: Vec::new(),
            rigid: Vec::new(),
        };
        let a = self.angle.to_radians();
        match self.kind {
            FigureKind::SimplePendulum => simple_pendulum(&mut f, a),
            FigureKind::HangingSpring => hanging_spring(&mut f),
            FigureKind::HorizontalSpring => horizontal_spring(&mut f),
            FigureKind::DoublePendulum => double_pendulum(&mut f, a),
            FigureKind::FixedPulley => fixed_pulley(&mut f),
            FigureKind::MovablePulley => movable_pulley(&mut f),
            FigureKind::Atwood => atwood(&mut f),
            FigureKind::Incline => incline(&mut f, a),
            FigureKind::ConvergingLens => converging_lens(&mut f),
            FigureKind::DivergingLens => diverging_lens(&mut f),
            FigureKind::PlaneMirror => plane_mirror(&mut f, a),
            FigureKind::Refraction => refraction(&mut f, a),
            FigureKind::TransverseWave => transverse_wave(&mut f),
            FigureKind::StandingWave => standing_wave(&mut f),
            FigureKind::Prism => prism(&mut f),
            FigureKind::ConcaveMirror => concave_mirror(&mut f),
            FigureKind::PointCharges => point_charges(&mut f),
            FigureKind::Dipole => dipole(&mut f),
            FigureKind::UniformField => uniform_field(&mut f),
            FigureKind::WireField => wire_field(&mut f),
            FigureKind::Transformer => transformer(&mut f),
        }
        let Fig {
            mut prims,
            names,
            rigid,
            ..
        } = f;
        if self.mirrored && !prims.is_empty() {
            let (lo, hi) = Circuit {
                prims: prims.clone(),
            }
            .bounds();
            let axis = lo[0] + hi[0];
            for (k, p) in prims.iter_mut().enumerate() {
                // Arrows over vector names move with their name instead of flipping.
                match rigid
                    .iter()
                    .find(|(start, end, _)| (*start..*end).contains(&k))
                {
                    Some((_, _, cx)) => {
                        let dx = axis - 2.0 * cx;
                        map_points(p, |q| [q[0] + dx, q[1]]);
                    }
                    None => map_points(p, |q| [axis - q[0], q[1]]),
                }
            }
        }
        let d = self.offset;
        for p in &mut prims {
            map_points(p, |q| [q[0] + d[0], q[1] + d[1]]);
        }
        (prims, names)
    }
}

fn map_points(prim: &mut Prim, f: impl Fn([f32; 2]) -> [f32; 2]) {
    match prim {
        Prim::Line(a, b) | Prim::Rect(a, b) => {
            let (na, nb) = (f(*a), f(*b));
            // Keep rectangles corner-ordered after a mirror.
            if matches!(prim, Prim::Rect(..)) {
                *prim = Prim::Rect(
                    [na[0].min(nb[0]), na[1].min(nb[1])],
                    [na[0].max(nb[0]), na[1].max(nb[1])],
                );
            } else {
                *prim = Prim::Line(na, nb);
            }
        }
        Prim::Poly(points) => points.iter_mut().for_each(|p| *p = f(*p)),
        Prim::Circle(c, _) | Prim::Dot(c, _) => *c = f(*c),
        Prim::Text { at, .. } => *at = f(*at),
    }
}

struct Fig<'a> {
    prims: Vec<Prim>,
    overrides: &'a [String],
    /// Labels actually drawn, in order (defaults where nothing was overridden).
    names: Vec<String>,
    /// Prim index ranges that keep their shape when mirrored, with their centre x.
    rigid: Vec<(usize, usize, f32)>,
}

fn add(p: [f32; 2], d: [f32; 2], k: f32) -> [f32; 2] {
    [p[0] + d[0] * k, p[1] + d[1] * k]
}

/// Unit vector at `angle` radians from +x, with y pointing down (so `PI / 2` is straight down).
fn dir(angle: f32) -> [f32; 2] {
    [angle.cos(), angle.sin()]
}

fn unit(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2))
        .sqrt()
        .max(1e-3);
    [(b[0] - a[0]) / len, (b[1] - a[1]) / len]
}

fn mid(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [f32::midpoint(a[0], b[0]), f32::midpoint(a[1], b[1])]
}

#[allow(clippy::many_single_char_names)]
impl Fig<'_> {
    /// The label to draw where the figure's default is `default`.
    fn name(&mut self, default: &str) -> String {
        let k = self.names.len();
        let name = self
            .overrides
            .get(k)
            .map_or(default, String::as_str)
            .to_owned();
        self.names.push(name.clone());
        name
    }

    fn line(&mut self, a: [f32; 2], b: [f32; 2]) {
        self.prims.push(Prim::Line(a, b));
    }

    fn raw_text(&mut self, at: [f32; 2], text: &str) {
        if text.is_empty() {
            return;
        }
        self.prims.push(Prim::Text {
            at,
            text: text.to_owned(),
            size: LABEL,
            italic: true,
        });
    }

    /// Italic label `default` (or its override) centred on `at`.
    fn text(&mut self, at: [f32; 2], default: &str) {
        let name = self.name(default);
        self.raw_text(at, &name);
    }

    /// Italic quantity with a vector arrow above it: `P⃗`, `T⃗`, `F⃗_ms`.
    fn vec_label(&mut self, at: [f32; 2], default: &str) {
        let name = self.name(default);
        if name.is_empty() {
            return;
        }
        self.raw_text(at, &name);
        #[allow(clippy::cast_precision_loss)]
        let base_len = name.split('_').next().map_or(1, |s| s.chars().count()) as f32;
        let half = (base_len * LABEL * 0.32).max(0.22);
        let y = at[1] - LABEL * 0.62;
        let x = at[0]
            - if name.contains('_') {
                LABEL * 0.25
            } else {
                0.0
            };
        let start = self.prims.len();
        self.arrow([x - half, y], [x + half, y], 0.16);
        self.rigid.push((start, self.prims.len(), x));
    }

    /// Open arrowhead with its tip at `tip`, pointing along unit `u`.
    fn head(&mut self, tip: [f32; 2], u: [f32; 2], size: f32) {
        let n = [-u[1], u[0]];
        let back = add(tip, u, -size);
        self.prims.push(Prim::Poly(vec![
            add(back, n, size * 0.45),
            tip,
            add(back, n, -size * 0.45),
        ]));
    }

    /// Straight arrow from `a` to `b` with an open head of length `size`.
    fn arrow(&mut self, a: [f32; 2], b: [f32; 2], size: f32) {
        self.line(a, b);
        self.head(b, unit(a, b), size);
    }

    /// Two-headed dimension arrow (λ, A, λ/2).
    fn dim(&mut self, a: [f32; 2], b: [f32; 2]) {
        self.line(a, b);
        let u = unit(a, b);
        self.head(b, u, 0.3);
        self.head(a, [-u[0], -u[1]], 0.3);
    }

    /// Light ray from `a` to `b` with a direction mark halfway.
    fn ray(&mut self, a: [f32; 2], b: [f32; 2]) {
        self.line(a, b);
        let u = unit(a, b);
        self.head(add(mid(a, b), u, 0.2), u, 0.34);
    }

    /// Force vector from `a` to `b`, labelled at `label_at`.
    fn force(&mut self, a: [f32; 2], b: [f32; 2], label: &str, label_at: [f32; 2]) {
        self.arrow(a, b, 0.38);
        self.vec_label(label_at, label);
    }

    fn dashed(&mut self, a: [f32; 2], b: [f32; 2]) {
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if len <= 1e-3 {
            return;
        }
        let u = unit(a, b);
        let (dash, gap) = (0.32, 0.2);
        let mut t = 0.0;
        while t < len {
            let end = (t + dash).min(len);
            self.line(add(a, u, t), add(a, u, end));
            t = end + gap;
        }
    }

    /// Support surface from `a` to `b`, hatched on the side `side` (a unit normal).
    fn hatch(&mut self, a: [f32; 2], b: [f32; 2], side: [f32; 2]) {
        self.line(a, b);
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let u = unit(a, b);
        let step = 0.5;
        let tick = [side[0] * 0.42 - u[0] * 0.3, side[1] * 0.42 - u[1] * 0.3];
        let mut t = 0.3;
        while t <= len {
            let p = add(a, u, t);
            self.line(p, add(p, tick, 1.0));
            t += step;
        }
    }

    fn ceiling(&mut self, x0: f32, x1: f32, y: f32) {
        self.hatch([x0, y], [x1, y], [0.0, -1.0]);
    }

    fn arc(&mut self, c: [f32; 2], r: f32, from: f32, to: f32) {
        // Enough segments that big circles stay round.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let steps = (((to - from).abs() * r * 6.0) as usize).max(24);
        let pts = (0..=steps)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = from + (to - from) * i as f32 / steps as f32;
                add(c, dir(t), r)
            })
            .collect();
        self.prims.push(Prim::Poly(pts));
    }

    /// Angle mark between directions `from` and `to` at `c`, labelled at radius `r + 0.55`.
    fn angle(&mut self, c: [f32; 2], r: f32, from: f32, to: f32, label: &str) {
        self.arc(c, r, from, to);
        self.text(add(c, dir(f32::midpoint(from, to)), r + 0.55), label);
    }

    /// Zigzag spring from `a` to `b` with straight leads at both ends.
    fn spring(&mut self, a: [f32; 2], b: [f32; 2], coils: usize) {
        let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let u = unit(a, b);
        let n = [-u[1], u[0]];
        let lead = 0.45;
        let body = len - lead * 2.0;
        let mut pts = vec![a, add(a, u, lead)];
        let zigs = coils * 2;
        for i in 0..zigs {
            #[allow(clippy::cast_precision_loss)]
            let t = lead + body * (i as f32 + 0.5) / zigs as f32;
            let side = if i % 2 == 0 { 0.32 } else { -0.32 };
            pts.push(add(add(a, u, t), n, side));
        }
        pts.push(add(a, u, len - lead));
        pts.push(b);
        self.prims.push(Prim::Poly(pts));
    }

    fn block(&mut self, a: [f32; 2], b: [f32; 2], label: &str) {
        self.prims.push(Prim::Rect(a, b));
        self.text(mid(a, b), label);
    }

    /// Pulley wheel with its axle.
    fn pulley(&mut self, c: [f32; 2], r: f32) {
        self.prims.push(Prim::Circle(c, r));
        self.prims.push(Prim::Circle(c, r * 0.22));
        self.prims.push(Prim::Dot(c, 0.08));
    }

    fn bob(&mut self, c: [f32; 2]) {
        self.prims.push(Prim::Dot(c, 0.34));
    }

    /// Upright symbol that is part of the drawing, not a label: `+`, `−`.
    fn sign(&mut self, at: [f32; 2], text: &str) {
        self.prims.push(Prim::Text {
            at,
            text: text.to_owned(),
            size: LABEL * 1.1,
            italic: false,
        });
    }

    /// Point charge: a small ring with its sign inside.
    fn charge(&mut self, c: [f32; 2], positive: bool) {
        self.prims.push(Prim::Circle(c, 0.42));
        self.sign(c, if positive { "+" } else { "−" });
    }

    fn dot_on(&mut self, c: [f32; 2]) {
        self.prims.push(Prim::Dot(c, 0.1));
    }

    fn point(&mut self, c: [f32; 2]) {
        self.prims.push(Prim::Dot(c, 0.09));
    }

    /// Thin lens drawn as a segment with arrowheads: outward for converging, inward for
    /// diverging.
    fn lens(&mut self, x: f32, y0: f32, y1: f32, converging: bool) {
        self.line([x, y0], [x, y1]);
        let (w, h) = (0.32, 0.38);
        let (top, bottom) = if converging { (h, -h) } else { (-h, h) };
        self.prims.push(Prim::Poly(vec![
            [x - w, y0 + top],
            [x, y0],
            [x + w, y0 + top],
        ]));
        self.prims.push(Prim::Poly(vec![
            [x - w, y1 + bottom],
            [x, y1],
            [x + w, y1 + bottom],
        ]));
    }
}

/// Simple pendulum: string ℓ at angle α, bob m, tension T⃗ and weight P⃗.
fn simple_pendulum(f: &mut Fig, alpha: f32) {
    let pivot = [5.0, 0.0];
    let len = 6.5;
    f.ceiling(2.5, 7.5, 0.0);
    f.dashed(pivot, [5.0, 7.4]);
    let bob = add(pivot, dir(FRAC_PI_2 - alpha), len);
    f.line(pivot, bob);
    f.bob(bob);
    f.angle(pivot, 1.6, FRAC_PI_2 - alpha, FRAC_PI_2, "α");
    let at = add(pivot, dir(FRAC_PI_2 - alpha), len * 0.55);
    f.text(add(at, dir(-alpha), 0.6), "ℓ");
    f.text(add(bob, [1.0, 0.0], 0.75), "m");
    let up = dir(FRAC_PI_2 - alpha + PI);
    let t_tip = add(bob, up, 2.0);
    f.force(add(bob, up, 0.35), t_tip, "T", add(t_tip, [-0.7, 0.0], 1.0));
    let p_tip = add(bob, [0.0, 1.0], 2.3);
    f.force(
        add(bob, [0.0, 1.0], 0.35),
        p_tip,
        "P",
        add(p_tip, [0.65, -0.2], 1.0),
    );
}

/// Vertical spring k holding block m, with the x axis and equilibrium O.
fn hanging_spring(f: &mut Fig) {
    f.ceiling(2.5, 7.5, 0.0);
    f.spring([5.0, 0.0], [5.0, 4.6], 7);
    f.text([6.0, 2.3], "k");
    f.block([4.0, 4.6], [6.0, 6.0], "m");
    let eq = 5.3;
    f.dashed([6.0, eq], [8.6, eq]);
    f.arrow([9.0, 2.8], [9.0, 9.0], 0.38);
    f.line([8.8, eq], [9.2, eq]);
    f.text([9.65, eq], "O");
    f.text([9.55, 8.7], "x");
}

/// Horizontal spring on a frictionless floor, wall on the left, x axis below.
fn horizontal_spring(f: &mut Fig) {
    f.hatch([0.0, 4.0], [0.0, 0.0], [-1.0, 0.0]);
    f.hatch([0.0, 4.0], [12.0, 4.0], [0.0, 1.0]);
    f.spring([0.0, 2.9], [5.5, 2.9], 8);
    f.text([2.75, 1.95], "k");
    f.block([5.5, 1.8], [7.7, 4.0], "m");
    let o = 6.6;
    f.dashed([o, 4.0], [o, 5.6]);
    f.arrow([1.0, 5.6], [11.6, 5.6], 0.38);
    f.line([o, 5.4], [o, 5.8]);
    f.text([o, 6.25], "O");
    f.text([11.4, 6.15], "x");
}

/// Double pendulum: ℓ₁, m₁ hanging from the support, ℓ₂, m₂ hanging from m₁.
fn double_pendulum(f: &mut Fig, a1: f32) {
    let pivot = [5.0, 0.0];
    let a2 = a1 * 38.0 / 22.0;
    f.ceiling(2.5, 7.5, 0.0);
    f.dashed(pivot, [5.0, 5.2]);
    let m1 = add(pivot, dir(FRAC_PI_2 - a1), 4.4);
    f.line(pivot, m1);
    f.bob(m1);
    f.dashed(m1, add(m1, [0.0, 1.0], 4.2));
    let m2 = add(m1, dir(FRAC_PI_2 - a2), 4.0);
    f.line(m1, m2);
    f.bob(m2);
    f.angle(pivot, 1.5, FRAC_PI_2 - a1, FRAC_PI_2, "α_1");
    f.angle(m1, 1.4, FRAC_PI_2 - a2, FRAC_PI_2, "α_2");
    let l1 = add(pivot, dir(FRAC_PI_2 - a1), 2.6);
    f.text(add(l1, dir(-a1), 0.65), "ℓ_1");
    let l2 = add(m1, dir(FRAC_PI_2 - a2), 2.4);
    f.text(add(l2, dir(-a2), 0.65), "ℓ_2");
    f.text(add(m1, [-1.0, 0.0], 0.8), "m_1");
    f.text(add(m2, [1.0, 0.0], 0.8), "m_2");
}

/// Fixed pulley: load m on one side, pulling force F⃗ on the other.
fn fixed_pulley(f: &mut Fig) {
    let c = [6.0, 2.8];
    let r = 1.2;
    f.ceiling(3.5, 8.5, 0.0);
    f.line([6.0, 0.0], [6.0, c[1]]);
    f.arc(c, r, PI, 2.0 * PI);
    f.pulley(c, r);
    f.line([c[0] - r, c[1]], [c[0] - r, 7.0]);
    f.block([4.0, 7.0], [5.6, 8.5], "m");
    f.line([c[0] + r, c[1]], [c[0] + r, 6.2]);
    f.force(
        [c[0] + r, 6.2],
        [c[0] + r, 8.4],
        "F",
        [c[0] + r + 0.75, 8.1],
    );
}

/// Movable pulley: rope fixed to the ceiling, under the pulley, pulled up with F⃗.
fn movable_pulley(f: &mut Fig) {
    let c = [6.0, 5.2];
    let r = 1.0;
    f.ceiling(3.0, 6.4, 0.0);
    f.line([c[0] - r, 0.0], [c[0] - r, c[1]]);
    f.arc(c, r, 0.0, PI);
    f.pulley(c, r);
    f.line([c[0] + r, c[1]], [c[0] + r, 2.0]);
    f.force(
        [c[0] + r, 2.0],
        [c[0] + r, 0.0],
        "F",
        [c[0] + r + 0.75, 0.4],
    );
    f.line(c, [c[0], 7.4]);
    f.block([5.1, 7.4], [6.9, 8.9], "m");
}

/// `Atwood` machine: two loads on one rope over a fixed pulley.
fn atwood(f: &mut Fig) {
    let c = [6.0, 2.8];
    let r = 1.3;
    f.ceiling(3.5, 8.5, 0.0);
    f.line([6.0, 0.0], [6.0, c[1]]);
    f.arc(c, r, PI, 2.0 * PI);
    f.pulley(c, r);
    f.line([c[0] - r, c[1]], [c[0] - r, 6.0]);
    f.block([3.8, 6.0], [5.6, 7.6], "m_1");
    f.line([c[0] + r, c[1]], [c[0] + r, 7.4]);
    f.block([6.4, 7.4], [8.2, 9.0], "m_2");
}

/// Block on a plane inclined at α, with weight P⃗, normal force N⃗ and friction `F⃗_ms`.
fn incline(f: &mut Fig, alpha: f32) {
    let base = [0.5, 8.0];
    let run = 11.0;
    let top = [base[0] + run, base[1] - run * alpha.tan()];
    f.hatch(base, [base[0] + run, base[1]], [0.0, 1.0]);
    f.line([base[0] + run, base[1]], top);
    f.line(base, top);
    f.angle(base, 2.0, -alpha, 0.0, "α");
    let u = dir(-alpha);
    let n = [u[1], -u[0]];
    let p0 = add(base, u, 5.6);
    let p1 = add(p0, u, 2.4);
    let p2 = add(p1, n, 1.5);
    let p3 = add(p0, n, 1.5);
    f.prims.push(Prim::Poly(vec![p0, p1, p2, p3, p0]));
    let centre = add(add(p0, u, 1.2), n, 0.75);
    f.text(centre, "m");
    let p_tip = add(centre, [0.0, 1.0], 2.6);
    f.force(
        add(centre, [0.0, 1.0], 0.75),
        p_tip,
        "P",
        add(p_tip, [0.6, -0.1], 1.0),
    );
    let n_tip = add(centre, n, 2.6);
    f.force(
        add(centre, n, 0.75),
        n_tip,
        "N",
        add(n_tip, [-0.6, 0.0], 1.0),
    );
    let contact = add(p0, u, 2.4);
    let fr_tip = add(contact, u, 2.0);
    f.force(contact, fr_tip, "F_ms", add(fr_tip, n, 0.7));
}

/// Object AB in front of a converging lens and its real, inverted image A'B', built with
/// the three special rays.
#[allow(clippy::many_single_char_names)]
fn converging_lens(f: &mut Fig) {
    let y = 6.0;
    let o = [13.0, y];
    f.line([0.5, y], [25.0, y]);
    f.lens(o[0], 1.0, 11.0, true);
    f.point(o);
    f.point([9.0, y]);
    f.point([17.0, y]);
    f.text([13.5, 6.55], "O");
    f.text([9.0, 6.6], "F");
    f.text([17.0, 6.6], "F'");
    // Object at d = 9, focal length 4: image at d' = 7.2, magnification -0.8.
    let a = [4.0, y];
    let b = [4.0, 3.5];
    let a2 = [20.2, y];
    let b2 = [20.2, 8.0];
    f.arrow(a, b, 0.36);
    f.arrow(a2, b2, 0.36);
    f.text([4.0, 6.6], "A");
    f.text([3.45, 3.35], "B");
    f.text([20.2, 5.4], "A'");
    f.text([20.8, 8.25], "B'");
    // Parallel to the axis, then through F'.
    let i1 = [13.0, 3.5];
    f.ray(b, i1);
    f.ray(i1, b2);
    f.line(b2, [23.0, 9.75]);
    // Through the optical centre, undeviated.
    f.ray(b, o);
    f.ray(o, b2);
    f.line(b2, [23.0, 8.78]);
    // Through F, then parallel to the axis.
    let i3 = [13.0, 8.0];
    f.ray(b, i3);
    f.ray(i3, b2);
    f.line(b2, [23.0, 8.0]);
}

/// Object AB in front of a diverging lens and its virtual, upright image A'B'.
#[allow(clippy::many_single_char_names)]
fn diverging_lens(f: &mut Fig) {
    let y = 6.0;
    let o = [13.0, y];
    f.line([0.5, y], [25.0, y]);
    f.lens(o[0], 1.0, 11.0, false);
    f.point(o);
    f.point([9.0, y]);
    f.point([17.0, y]);
    f.text([13.5, 6.55], "O");
    f.text([9.0, 6.6], "F'");
    f.text([17.0, 6.6], "F");
    // Object at d = 9, focal length -4: image at d' = -36/13, magnification 4/13.
    let a = [4.0, y];
    let b = [4.0, 3.0];
    let image_x = 13.0 - 36.0 / 13.0;
    let a2 = [image_x, y];
    let b2 = [image_x, y - 3.0 * 4.0 / 13.0];
    f.arrow(a, b, 0.36);
    f.dashed(a2, b2);
    f.head(b2, [0.0, -1.0], 0.3);
    f.text([4.0, 6.6], "A");
    f.text([3.45, 2.85], "B");
    f.text([image_x - 0.1, 6.6], "A'");
    f.text([image_x - 0.8, b2[1] - 0.5], "B'");
    // Parallel to the axis, then away from F' (its extension passes through F').
    let i1 = [13.0, 3.0];
    f.ray(b, i1);
    let u = unit([9.0, y], i1);
    f.ray(i1, add(i1, u, 4.2));
    f.dashed(i1, [9.0, y]);
    // Through the optical centre, undeviated.
    f.ray(b, o);
    f.ray(o, [20.0, y + 7.0 / 3.0]);
}

/// Reflection on a plane mirror: incident ray SI, reflected ray IR, normal IN, i = i'.
#[allow(clippy::many_single_char_names)]
fn plane_mirror(f: &mut Fig, i: f32) {
    let at = [8.0, 8.0];
    f.hatch([2.0, 8.0], [14.0, 8.0], [0.0, 1.0]);
    f.dashed(at, [8.0, 2.0]);
    let s = add(at, [-i.sin(), -i.cos()], 5.5);
    let r = add(at, [i.sin(), -i.cos()], 5.5);
    f.ray(s, at);
    f.ray(at, r);
    let up = -FRAC_PI_2;
    f.angle(at, 1.5, up - i, up, "i");
    f.angle(at, 1.5, up, up + i, "i'");
    f.text(add(s, [-i.sin(), -i.cos()], 0.5), "S");
    f.text(add(r, [i.sin(), -i.cos()], 0.5), "R");
    f.text([8.0, 9.15], "I");
    f.text([8.0, 1.5], "N");
}

/// Refraction from medium n₁ into a denser medium n₂ (n₂ = 1.5 n₁): sin i = 1.5 sin r.
#[allow(clippy::many_single_char_names)]
fn refraction(f: &mut Fig, i: f32) {
    let at = [8.0, 6.0];
    f.line([1.0, 6.0], [15.0, 6.0]);
    f.dashed([8.0, 1.0], [8.0, 11.0]);
    let r = (i.sin() / 1.5).asin();
    let s = add(at, [-i.sin(), -i.cos()], 5.0);
    let out = add(at, [r.sin(), r.cos()], 5.0);
    f.ray(s, at);
    f.ray(at, out);
    let up = -FRAC_PI_2;
    f.angle(at, 1.5, up - i, up, "i");
    f.angle(at, 1.5, FRAC_PI_2 - r, FRAC_PI_2, "r");
    f.text(add(s, [-i.sin(), -i.cos()], 0.5), "S");
    f.text(add(out, [r.sin(), r.cos()], 0.5), "R");
    f.text([8.45, 6.5], "I");
    f.text([8.45, 0.8], "N");
    f.text([8.5, 11.2], "N'");
    f.text([2.2, 5.3], "n_1");
    f.text([2.2, 6.8], "n_2");
}

/// Transverse wave at one instant, with wavelength λ, amplitude A and speed v⃗.
fn transverse_wave(f: &mut Fig) {
    let y = 5.0;
    let (amp, lambda, x0) = (2.2, 8.0, 0.5);
    f.arrow([x0, y], [23.0, y], 0.38);
    f.arrow([x0, 9.0], [x0, 0.6], 0.38);
    f.text([22.7, 5.6], "x");
    f.text([1.1, 0.8], "u");
    f.text([0.0, 5.5], "O");
    let pts = (0..=160)
        .map(|k| {
            #[allow(clippy::cast_precision_loss)]
            let x = x0 + 20.0 * k as f32 / 160.0;
            [x, y - amp * (2.0 * PI * (x - x0) / lambda).sin()]
        })
        .collect();
    f.prims.push(Prim::Poly(pts));
    let crest = y - amp;
    let (c1, c2) = (x0 + lambda / 4.0, x0 + lambda * 1.25);
    f.dashed([c1, crest], [c1, 1.2]);
    f.dashed([c2, crest], [c2, 1.2]);
    f.dim([c1, 1.5], [c2, 1.5]);
    f.text([f32::midpoint(c1, c2), 1.0], "λ");
    let c3 = x0 + lambda * 2.25;
    f.dim([c3, y], [c3, crest]);
    f.text([c3 + 0.55, f32::midpoint(y, crest)], "A");
    f.arrow([14.0, 1.4], [17.0, 1.4], 0.36);
    f.vec_label([15.5, 0.75], "v");
}

/// Standing wave on a string fixed at both ends: three loops, nodes N and antinodes B.
fn standing_wave(f: &mut Fig) {
    let y = 5.0;
    let (x0, x1, amp) = (1.0, 19.0, 2.0);
    f.hatch([x0, 2.5], [x0, 7.5], [-1.0, 0.0]);
    f.hatch([x1, 7.5], [x1, 2.5], [1.0, 0.0]);
    let curve = |sign: f32| -> Vec<[f32; 2]> {
        (0..=180)
            .map(|k| {
                #[allow(clippy::cast_precision_loss)]
                let x = x0 + (x1 - x0) * k as f32 / 180.0;
                [x, y - sign * amp * (3.0 * PI * (x - x0) / (x1 - x0)).sin()]
            })
            .collect()
    };
    f.prims.push(Prim::Poly(curve(1.0)));
    let lower = curve(-1.0);
    for pair in lower.chunks(6).step_by(2) {
        if pair.len() > 1 {
            f.prims.push(Prim::Poly(pair.to_vec()));
        }
    }
    for x in [x0, 7.0, 13.0, x1] {
        f.point([x, y]);
    }
    f.text([7.0, 5.85], "N");
    f.text([10.0, 2.35], "B");
    f.dashed([7.0, 6.45], [7.0, 8.6]);
    f.dashed([13.0, 6.45], [13.0, 8.6]);
    f.dim([7.0, 8.2], [13.0, 8.2]);
    f.text([10.0, 8.85], "λ/2");
}

fn rotate(v: [f32; 2], angle: f32) -> [f32; 2] {
    let (s, c) = angle.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

/// Refracts unit direction `u` at a surface with unit normal `n` facing the incoming ray,
/// going from index `n1` into `n2` (Snell's law in vector form).
#[allow(clippy::many_single_char_names)]
fn refract(u: [f32; 2], n: [f32; 2], n1: f32, n2: f32) -> [f32; 2] {
    let eta = n1 / n2;
    let cos_i = -dot(n, u);
    let k = (1.0 - eta * eta * (1.0 - cos_i * cos_i)).max(0.0);
    let t = eta * cos_i - k.sqrt();
    let v = [eta * u[0] + t * n[0], eta * u[1] + t * n[1]];
    let len = dot(v, v).sqrt().max(1e-6);
    [v[0] / len, v[1] / len]
}

/// Where the line `p + s·u` crosses the line `q + t·v`.
#[allow(clippy::many_single_char_names)]
fn intersect(p: [f32; 2], u: [f32; 2], q: [f32; 2], v: [f32; 2]) -> [f32; 2] {
    let det = u[0] * v[1] - u[1] * v[0];
    if det.abs() < 1e-6 {
        return p;
    }
    let s = ((q[0] - p[0]) * v[1] - (q[1] - p[1]) * v[0]) / det;
    add(p, u, s)
}

/// Light ray through a glass prism (n = 1.5): two refractions, apex angle A, deviation D.
#[allow(clippy::many_single_char_names)]
fn prism(f: &mut Fig) {
    let (a, b, c) = ([8.0, 1.0], [3.0, 10.0], [13.0, 10.0]);
    f.prims.push(Prim::Poly(vec![a, b, c, a]));
    let n_left = unit([0.0, 0.0], [-(b[1] - a[1]), b[0] - a[0]]);
    let n_left = if n_left[0] > 0.0 {
        [-n_left[0], -n_left[1]]
    } else {
        n_left
    };
    let n_right = unit([0.0, 0.0], [c[1] - a[1], -(c[0] - a[0])]);
    let n_right = if n_right[0] < 0.0 {
        [-n_right[0], -n_right[1]]
    } else {
        n_right
    };
    let i = mid(a, b);
    let u0 = rotate([-n_left[0], -n_left[1]], -45f32.to_radians());
    let s = add(i, u0, -4.5);
    let u1 = refract(u0, n_left, 1.0, 1.5);
    let j = intersect(i, u1, a, unit(a, c));
    let u2 = refract(u1, [-n_right[0], -n_right[1]], 1.5, 1.0);
    let r = add(j, u2, 4.5);
    f.ray(s, i);
    f.ray(i, j);
    f.ray(j, r);
    f.dashed(add(i, n_left, 1.4), add(i, n_left, -1.4));
    f.dashed(add(j, n_right, 1.4), add(j, n_right, -1.4));
    // Deviation: the incident ray's continuation against the emergent ray's extension.
    let p = intersect(i, u0, j, u2);
    f.dashed(i, add(p, u0, 2.2));
    f.dashed(j, p);
    let from = u0[1].atan2(u0[0]);
    let to = u2[1].atan2(u2[0]);
    f.angle(p, 1.3, from, to, "D");
    let ab = unit(a, b);
    let ac = unit(a, c);
    f.angle(a, 1.3, ac[1].atan2(ac[0]), ab[1].atan2(ab[0]), "A");
    f.text(add(s, u0, -0.5), "S");
    f.text(add(i, n_left, 0.55), "I");
    f.text(add(j, n_right, 0.55), "J");
    f.text(add(r, u2, 0.5), "R");
}

/// Object AB in front of a concave mirror (outside C) and its real, inverted image A'B'.
#[allow(clippy::many_single_char_names)]
fn concave_mirror(f: &mut Fig) {
    let y = 6.0;
    let (cx, radius) = (10.0, 8.0);
    let centre = [cx, y];
    let focus = [cx + radius * 0.5, y];
    let vertex = [cx + radius, y];
    f.line([0.5, y], [19.5, y]);
    let (lo, hi) = (-35f32.to_radians(), 35f32.to_radians());
    f.arc(centre, radius, lo, hi);
    let mut t = lo + 0.03;
    while t < hi {
        let p = add(centre, dir(t), radius);
        f.line(
            p,
            add(add(centre, dir(t - 0.035), radius + 0.45), [0.0, 0.0], 1.0),
        );
        t += 0.07;
    }
    f.point(centre);
    f.point(focus);
    f.text([cx, 6.6], "C");
    f.text([focus[0], 6.6], "F");
    f.text([vertex[0] - 0.5, 6.55], "O");
    // Object at d = 14, focal length 4: image at d' = 5.6, magnification -0.4.
    let a = [4.0, y];
    let b = [4.0, 3.5];
    let a2 = [vertex[0] - 5.6, y];
    let b2 = [a2[0], y + 1.0];
    f.arrow(a, b, 0.36);
    f.arrow(a2, b2, 0.3);
    f.text([4.0, 6.6], "A");
    f.text([3.45, 3.35], "B");
    f.text([a2[0], 5.4], "A'");
    f.text([a2[0] - 0.55, b2[1] + 0.45], "B'");
    let on_mirror = |py: f32| [cx + (radius * radius - (py - y).powi(2)).sqrt(), py];
    // Parallel to the axis, reflected through F.
    let h1 = on_mirror(b[1]);
    f.ray(b, h1);
    f.ray(h1, b2);
    // Through F, reflected parallel to the axis.
    let h2 = on_mirror(b2[1]);
    f.ray(b, h2);
    f.ray(h2, b2);
    // Through C, reflected back on itself.
    let h3 = add(centre, unit(b, centre), radius);
    f.ray(b, h3);
    f.ray(h3, b2);
}

/// Field lines of a positive and a negative point charge.
fn point_charges(f: &mut Fig) {
    for (c, positive) in [([5.5, 5.5], true), ([16.5, 5.5], false)] {
        f.charge(c, positive);
        for k in 0..12 {
            #[allow(clippy::cast_precision_loss)]
            let d = dir(k as f32 * PI / 6.0);
            let (near, far) = (add(c, d, 0.75), add(c, d, 4.6));
            if positive {
                f.ray(near, far);
            } else {
                f.ray(far, near);
            }
        }
    }
    f.text([5.5, 11.0], "q > 0");
    f.text([16.5, 11.0], "q < 0");
}

/// Field lines between two opposite charges, traced from the field itself.
fn dipole(f: &mut Fig) {
    let (pos, neg) = ([6.5, 6.0], [14.5, 6.0]);
    let field = |p: [f32; 2]| {
        let mut e = [0.0, 0.0];
        for (c, q) in [(pos, 1.0), (neg, -1.0)] {
            let d = [p[0] - c[0], p[1] - c[1]];
            let r3 = dot(d, d).powf(1.5).max(1e-4);
            e = [e[0] + q * d[0] / r3, e[1] + q * d[1] / r3];
        }
        e
    };
    for k in 0..12 {
        #[allow(clippy::cast_precision_loss)]
        let mut p = add(pos, dir(k as f32 * PI / 6.0), 0.5);
        let mut pts = vec![p];
        for _ in 0..900 {
            let e = field(p);
            let len = dot(e, e).sqrt().max(1e-6);
            p = add(p, [e[0] / len, e[1] / len], 0.05);
            if dist(p, neg) < 0.5 {
                break;
            }
            if !(0.5..=20.5).contains(&p[0]) || !(0.5..=11.5).contains(&p[1]) {
                break;
            }
            pts.push(p);
        }
        if pts.len() > 4 {
            let m = pts.len() / 2;
            let u = unit(pts[m - 1], pts[m + 1]);
            f.head(add(pts[m], u, 0.17), u, 0.32);
            f.prims.push(Prim::Poly(pts));
        }
    }
    f.charge(pos, true);
    f.charge(neg, false);
    // Between two field lines, so the names stay clear of them.
    f.text(add(pos, dir(105f32.to_radians()), 1.15), "q_1");
    f.text([neg[0] + 1.0, neg[1]], "q_2");
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Uniform field E⃗ between the plates of a charged parallel plate capacitor.
fn uniform_field(f: &mut Fig) {
    let (x0, x1, top, bottom) = (3.0, 13.0, 2.0, 9.0);
    f.line([x0, top], [x1, top]);
    f.line([x0, top - 0.12], [x1, top - 0.12]);
    f.line([x0, bottom], [x1, bottom]);
    f.line([x0, bottom + 0.12], [x1, bottom + 0.12]);
    for k in 0..6 {
        #[allow(clippy::cast_precision_loss)]
        let x = x0 + 0.9 + k as f32 * 1.64;
        f.sign([x, top - 0.75], "+");
        f.sign([x, bottom + 0.75], "−");
        f.ray([x, top + 0.1], [x, bottom - 0.1]);
    }
    f.vec_label([x1 - 0.2, 5.3], "E");
    f.dim([15.0, top], [15.0, bottom]);
    f.text([15.55, f32::midpoint(top, bottom)], "d");
}

/// Magnetic field lines around a straight wire carrying current I out of the page.
fn wire_field(f: &mut Fig) {
    let c = [8.0, 6.0];
    f.prims.push(Prim::Circle(c, 0.38));
    f.prims.push(Prim::Dot(c, 0.1));
    for r in [1.6, 2.9, 4.2] {
        f.arc(c, r, 0.0, 2.0 * PI);
        // Anticlockwise as seen by the reader (right-hand rule): leftward at the top.
        f.head(add(c, [-0.18, -r], 1.0), [-1.0, 0.0], 0.32);
        f.head(add(c, [0.18, r], 1.0), [1.0, 0.0], 0.32);
    }
    f.text([8.75, 5.35], "I");
    let at = [c[0] + 4.2, c[1]];
    f.force(at, [at[0], at[1] - 2.2], "B", [at[0] + 0.75, at[1] - 1.9]);
    f.dot_on(at);
    f.text([at[0] + 0.55, at[1] + 0.45], "M");
}

/// Transformer: primary N₁ and secondary N₂ windings on one closed iron core.
#[allow(clippy::cast_precision_loss)]
fn transformer(f: &mut Fig) {
    f.prims.push(Prim::Rect([3.0, 1.0], [15.0, 11.0]));
    f.prims.push(Prim::Rect([5.0, 3.0], [13.0, 9.0]));
    let winding = |f: &mut Fig, x0: f32, x1: f32, turns: usize, lead_x: f32| {
        let (y0, y1) = (3.6, 8.4);
        #[allow(clippy::cast_precision_loss)]
        let step = (y1 - y0) / turns as f32;
        for k in 0..turns {
            #[allow(clippy::cast_precision_loss)]
            let y = y0 + step * k as f32;
            f.line([x0, y], [x1, y + step * 0.6]);
        }
        let outer = if lead_x < x0 { x0 } else { x1 };
        let first = if lead_x < x0 { y0 } else { y0 + step * 0.6 };
        let last = if lead_x < x0 {
            y0 + step * (turns - 1) as f32
        } else {
            y0 + step * (turns as f32 - 0.4)
        };
        for y in [first, last] {
            f.line([outer, y], [lead_x, y]);
            f.prims.push(Prim::Circle([lead_x, y], 0.14));
        }
    };
    winding(f, 2.5, 5.5, 7, 0.5);
    winding(f, 12.5, 15.5, 4, 17.5);
    f.text([0.5, 6.0], "U_1");
    f.text([17.5, 6.0], "U_2");
    f.text([4.0, 11.75], "N_1");
    f.text([14.0, 11.75], "N_2");
}

#[cfg(test)]
mod tests {
    use super::{Figure, FigureKind};
    use crate::circuit::Circuit;

    #[test]
    fn every_figure_builds_and_exports_svg_at_every_angle() {
        for kind in FigureKind::ALL {
            let mut fig = Figure::new(kind);
            let angles = kind
                .angle_range()
                .map_or(vec![0.0], |(d, lo, hi)| vec![lo, d, hi]);
            for angle in angles {
                fig.angle = angle;
                let circuit = Circuit { prims: fig.prims() };
                assert!(circuit.prims.len() > 8, "{kind:?} too sparse");
                let (lo, hi) = circuit.bounds();
                assert!(hi[0] > lo[0] && hi[1] > lo[1]);
                let svg = circuit.to_svg(28.0);
                assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
            }
        }
    }

    #[test]
    fn labels_can_be_renamed_hidden_and_listed() {
        let mut fig = Figure::new(FigureKind::SimplePendulum);
        assert_eq!(fig.label_list(), "α, ℓ, m, T, P");
        fig.set_labels("β, , m_0");
        assert_eq!(fig.label_list(), "β, , m_0, T, P");
        let texts: Vec<String> = fig
            .prims()
            .into_iter()
            .filter_map(|p| match p {
                crate::circuit::Prim::Text { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"β".to_owned()) && texts.contains(&"m_0".to_owned()));
        assert!(
            !texts.contains(&"ℓ".to_owned()),
            "empty entry hides the label"
        );
    }

    #[test]
    fn angle_stays_in_range_and_mirror_keeps_the_box() {
        let mut fig = Figure::new(FigureKind::Incline);
        fig.step_angle(100.0);
        assert!((fig.angle - 40.0).abs() < f32::EPSILON);
        fig.step_angle(-100.0);
        assert!((fig.angle - 10.0).abs() < f32::EPSILON);
        let before = Circuit { prims: fig.prims() }.bounds();
        fig.mirrored = true;
        let after = Circuit { prims: fig.prims() }.bounds();
        assert!((before.0[0] - after.0[0]).abs() < 1e-3 && (before.1[0] - after.1[0]).abs() < 1e-3);
    }
}
