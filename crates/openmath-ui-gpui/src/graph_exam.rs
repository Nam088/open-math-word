//! Exam-style ("chuẩn đề thi") rendering of the Graph View.
//!
//! Vietnamese textbooks and exam papers draw a function graph in a fixed way that a calculator
//! style plot does not follow:
//! - the `Oxy` frame has arrowheads on the positive ends, italic `x`, `y` names and an `O` at the
//!   origin, and no background grid;
//! - both axes use the same unit, so a circle stays round and slopes read correctly;
//! - only the values that matter are labelled: roots, the `y` intercept, extrema and intersection
//!   points, each extremum or intersection joined to both axes by dashed projection lines;
//! - asymptotes are dashed lines, and values are written exactly (`1/2`, `π/2`, `√2`) where possible;
//! - everything is black on white so the figure prints and photocopies cleanly.
//!
//! The renderer produces one SVG that the preview rasterizes, Word receives and export writes, so
//! what the user sees is what lands in the document.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::fmt::Write as _;

use crate::graph_eval::{
    Expr, GraphAnalysis, GraphMode, GraphState, ParsedCurve, PlotBounds, SampledCurve,
    analyze_graph_for, function_axis_names, parse_domain_bound,
};
use crate::i18n::Locale;

const FONT: &str = "'STIX Two Text', 'Times New Roman', serif";
const INK: &str = "#000000";
const NUM_PX: f64 = 14.0;
const FRAC_PX: f64 = 12.0;
const NAME_PX: f64 = 16.0;
const MAX_PLOT_W: f64 = 520.0;
const MAX_PLOT_H: f64 = 380.0;
const MAX_UNIT_PX: f64 = 48.0;
/// Room around the plot box for the arrowheads, axis names and labels of an edge axis.
const MARGIN_L: f64 = 40.0;
const MARGIN_R: f64 = 30.0;
const MARGIN_T: f64 = 28.0;
const MARGIN_B: f64 = 30.0;
const ARROW_EXT: f64 = 16.0;
const ARROW_LEN: f64 = 8.0;
const ARROW_HALF: f64 = 3.2;
/// Spans whose ratio exceeds this get independent axis units (physics `v(t)` over seconds).
const MAX_EQUAL_RATIO: f64 = 5.0;
const ANALYSIS_SAMPLES: usize = 1600;
/// A curve with more critical points than this is periodic or noisy: only its intercepts are marked.
const MAX_EXTREMA_PER_CURVE: usize = 8;
const MAX_ROOTS_PER_CURVE: usize = 10;
const MAX_MARKED_POINTS: usize = 12;
/// Labels on one axis closer than this (in px) would overlap; the later one is dropped.
const MIN_LABEL_GAP_X: f64 = 20.0;
const MIN_LABEL_GAP_Y: f64 = 15.0;

/// A rendered exam-style figure with its natural size in CSS pixels (96 dpi).
#[derive(Debug, Clone)]
pub(crate) struct ExamFigure {
    pub(crate) svg: String,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

impl ExamFigure {
    /// Size in points for Word, capped so a figure sits in a column like an exam picture (~10 cm).
    #[must_use]
    pub(crate) fn size_pt(&self) -> (f64, f64) {
        let scale = (300.0 / self.width).min(0.75);
        (self.width * scale, self.height * scale)
    }
}

/// A value printed on an axis: plain text, or a stacked fraction with an optional minus sign.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Label {
    Text(String),
    Frac {
        negative: bool,
        num: String,
        den: String,
    },
}

impl Label {
    pub(crate) fn approx_width(&self) -> f64 {
        match self {
            Self::Text(s) => text_width(s, NUM_PX),
            Self::Frac { negative, num, den } => {
                let body = text_width(num, FRAC_PX).max(text_width(den, FRAC_PX)) + 2.0;
                if *negative { body + NUM_PX * 0.6 } else { body }
            }
        }
    }

    pub(crate) const fn is_frac(&self) -> bool {
        matches!(self, Self::Frac { .. })
    }
}

#[allow(clippy::cast_precision_loss)]
fn text_width(s: &str, px: f64) -> f64 {
    s.chars().count() as f64 * px * 0.52
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Priority {
    Point,
    Asymptote,
    Root,
    Intercept,
}

#[derive(Debug, Clone)]
pub(crate) struct AxisMark {
    pub(crate) value: f64,
    pub(crate) label: Label,
    /// For `Ox` marks: put the label above the axis. For `Oy` marks: put it right of the axis.
    pub(crate) flip: bool,
    /// Shift in px along the axis that moves the label off the curve crossing there.
    pub(crate) nudge: f64,
    priority: Priority,
}

#[derive(Debug, Default)]
pub(crate) struct Features {
    pub(crate) x_marks: Vec<AxisMark>,
    pub(crate) y_marks: Vec<AxisMark>,
    /// Points joined to both axes by dashed projections.
    pub(crate) guides: Vec<(f64, f64)>,
    pub(crate) dots: Vec<(f64, f64)>,
    pub(crate) vertical_asymptotes: Vec<f64>,
    /// `y = a x + b` dashed lines (horizontal when `a == 0`).
    pub(crate) slant_asymptotes: Vec<(f64, f64)>,
}

/// Renders `state` as an exam-style SVG figure.
#[must_use]
#[allow(clippy::too_many_lines)]
pub(crate) fn export_graph_exam_svg(
    state: &GraphState,
    locale: Locale,
    transparent_bg: bool,
) -> ExamFigure {
    let exam_state = with_origin_in_view(state);
    let analysis = analyze_graph_for(&exam_state, locale);
    let bounds = analysis.domain.bounds;
    let comma = locale == Locale::Vi;

    let (sx, sy) = axis_units(bounds, state.equal_aspect);
    let plot_w = bounds.x_span() * sx;
    let plot_h = bounds.y_span() * sy;
    let width = MARGIN_L + plot_w + MARGIN_R;
    let height = MARGIN_T + plot_h + MARGIN_B;
    let map_x = |x: f64| MARGIN_L + (x - bounds.x_min) * sx;
    let map_y = |y: f64| MARGIN_T + (bounds.y_max - y) * sy;
    let ox = map_x(0.0);
    let oy = map_y(0.0);

    let features = collect_features(
        &exam_state,
        &analysis.curves,
        &analysis.intersections,
        &analysis.param_values,
        bounds,
        (sx, sy),
        comma,
    );

    let mut svg = String::with_capacity(8192);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.1} {height:.1}" width="{width:.1}" height="{height:.1}" font-family="{FONT}">"#
    );
    let _ = writeln!(
        svg,
        r#"  <defs><clipPath id="exam-clip"><rect x="{MARGIN_L:.2}" y="{MARGIN_T:.2}" width="{plot_w:.2}" height="{plot_h:.2}" /></clipPath></defs>"#
    );
    if !transparent_bg {
        let _ = writeln!(
            svg,
            r##"  <rect x="0" y="0" width="{width:.1}" height="{height:.1}" fill="#FFFFFF" />"##
        );
    }

    // Dashed projections from marked points to both axes.
    let _ = writeln!(
        svg,
        r#"  <g stroke="{INK}" stroke-width="0.8" stroke-dasharray="3 2.5" fill="none">"#
    );
    for &(px, py) in &features.guides {
        let (gx, gy) = (map_x(px), map_y(py));
        if (gy - oy).abs() > 0.5 {
            let _ = writeln!(
                svg,
                r#"    <line x1="{gx:.2}" y1="{gy:.2}" x2="{gx:.2}" y2="{oy:.2}" />"#
            );
        }
        if (gx - ox).abs() > 0.5 {
            let _ = writeln!(
                svg,
                r#"    <line x1="{gx:.2}" y1="{gy:.2}" x2="{ox:.2}" y2="{gy:.2}" />"#
            );
        }
    }
    let _ = writeln!(svg, "  </g>");

    // Asymptotes.
    let _ = writeln!(
        svg,
        r#"  <g stroke="{INK}" stroke-width="0.9" stroke-dasharray="5 3" fill="none" clip-path="url(#exam-clip)">"#
    );
    for &ax in &features.vertical_asymptotes {
        let x = map_x(ax);
        let _ = writeln!(
            svg,
            r#"    <line x1="{x:.2}" y1="{:.2}" x2="{x:.2}" y2="{:.2}" />"#,
            MARGIN_T,
            MARGIN_T + plot_h
        );
    }
    for &(a, b) in &features.slant_asymptotes {
        let (x1, x2) = (bounds.x_min, bounds.x_max);
        let _ = writeln!(
            svg,
            r#"    <line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" />"#,
            map_x(x1),
            map_y(a * x1 + b),
            map_x(x2),
            map_y(a * x2 + b)
        );
    }
    let _ = writeln!(svg, "  </g>");

    // Axes with arrowheads on the positive ends.
    let x_end = MARGIN_L + plot_w + ARROW_EXT;
    let y_end = MARGIN_T - ARROW_EXT;
    let _ = writeln!(svg, r#"  <g stroke="{INK}" stroke-width="1" fill="none">"#);
    let _ = writeln!(
        svg,
        r#"    <line x1="{:.2}" y1="{oy:.2}" x2="{:.2}" y2="{oy:.2}" />"#,
        MARGIN_L - 4.0,
        x_end - 1.0
    );
    let _ = writeln!(
        svg,
        r#"    <line x1="{ox:.2}" y1="{:.2}" x2="{ox:.2}" y2="{:.2}" />"#,
        MARGIN_T + plot_h + 4.0,
        y_end + 1.0
    );
    let _ = writeln!(svg, "  </g>");
    let _ = writeln!(
        svg,
        r#"  <path d="M{x_end:.2} {oy:.2} L{:.2} {:.2} L{:.2} {:.2} Z M{ox:.2} {y_end:.2} L{:.2} {:.2} L{:.2} {:.2} Z" fill="{INK}" />"#,
        x_end - ARROW_LEN,
        oy - ARROW_HALF,
        x_end - ARROW_LEN,
        oy + ARROW_HALF,
        ox - ARROW_HALF,
        y_end + ARROW_LEN,
        ox + ARROW_HALF,
        y_end + ARROW_LEN
    );

    // Curves.
    let _ = writeln!(
        svg,
        r#"  <g clip-path="url(#exam-clip)" fill="none" stroke="{INK}" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">"#
    );
    for sampled in &analysis.curves {
        if sampled.color_slot.is_none() || sampled.segments.is_empty() {
            continue;
        }
        let curve = &exam_state.curves[sampled.curve_idx];
        let mut d = String::new();
        for seg in &sampled.segments {
            for (i, &(x, y)) in seg.iter().enumerate() {
                let px = map_x(x);
                let py = map_y(y).clamp(MARGIN_T - 400.0, MARGIN_T + plot_h + 400.0);
                let cmd = if i == 0 { 'M' } else { 'L' };
                let _ = write!(d, "{cmd}{px:.2} {py:.2}");
            }
        }
        let dash = if curve.dashed {
            r#" stroke-dasharray="6 3.5""#
        } else {
            ""
        };
        let _ = writeln!(svg, r#"    <path d="{d}"{dash} />"#);
    }
    let _ = writeln!(svg, "  </g>");

    // Marked points.
    for &(px, py) in &features.dots {
        let _ = writeln!(
            svg,
            r#"  <circle cx="{:.2}" cy="{:.2}" r="2.4" fill="{INK}" />"#,
            map_x(px),
            map_y(py)
        );
    }

    // Short ticks and values on the axes.
    let _ = writeln!(
        svg,
        r##"  <g fill="{INK}" font-size="{NUM_PX}" stroke="#FFFFFF" stroke-width="3.2" stroke-linejoin="round" paint-order="stroke">"##
    );
    for mark in &features.x_marks {
        let x = map_x(mark.value);
        let _ = writeln!(
            svg,
            r#"    <line x1="{x:.2}" y1="{:.2}" x2="{x:.2}" y2="{:.2}" stroke="{INK}" stroke-width="1" />"#,
            oy - 2.5,
            oy + 2.5
        );
        let half = if mark.label.is_frac() { 17.0 } else { 12.0 };
        let cy = if mark.flip { oy - half } else { oy + half };
        emit_label(&mut svg, &mark.label, x + mark.nudge, cy, Anchor::Middle);
    }
    for mark in &features.y_marks {
        let y = map_y(mark.value);
        let _ = writeln!(
            svg,
            r#"    <line x1="{:.2}" y1="{y:.2}" x2="{:.2}" y2="{y:.2}" stroke="{INK}" stroke-width="1" />"#,
            ox - 2.5,
            ox + 2.5
        );
        let cy = y + mark.nudge;
        if mark.flip {
            emit_label(&mut svg, &mark.label, ox + 6.0, cy, Anchor::Start);
        } else {
            emit_label(&mut svg, &mark.label, ox - 6.0, cy, Anchor::End);
        }
    }
    let _ = writeln!(svg, "  </g>");

    // Axis names and the origin.
    let (x_name, y_name) = if state.mode == GraphMode::Function {
        function_axis_names(&state.curves)
    } else {
        ("x".to_owned(), "y".to_owned())
    };
    let _ = writeln!(
        svg,
        r##"  <g fill="{INK}" font-size="{NAME_PX}" font-style="italic" stroke="#FFFFFF" stroke-width="3.2" stroke-linejoin="round" paint-order="stroke">"##
    );
    let _ = writeln!(
        svg,
        r#"    <text x="{:.2}" y="{:.2}" text-anchor="end">{}</text>"#,
        x_end,
        oy + 17.0,
        escape_xml(&x_name)
    );
    let _ = writeln!(
        svg,
        r#"    <text x="{:.2}" y="{:.2}" text-anchor="end">{}</text>"#,
        ox - 7.0,
        y_end + 11.0,
        escape_xml(&y_name)
    );
    let curve_px: Vec<Vec<(f64, f64)>> = analysis
        .curves
        .iter()
        .filter(|c| c.color_slot.is_some())
        .flat_map(|c| c.segments.iter())
        .map(|seg| seg.iter().map(|&(x, y)| (map_x(x), map_y(y))).collect())
        .collect();
    let (o_shift_x, o_shift_y, o_anchor) = origin_label_offset(&curve_px, ox, oy);
    let _ = writeln!(
        svg,
        r#"    <text x="{:.2}" y="{:.2}" text-anchor="{o_anchor}">O</text>"#,
        ox + o_shift_x,
        oy + o_shift_y
    );
    let _ = writeln!(svg, "  </g>");

    emit_curve_names(
        &mut svg,
        &exam_state,
        &analysis.curves,
        bounds,
        &map_x,
        &map_y,
    );

    let _ = write!(svg, "</svg>");
    ExamFigure { svg, width, height }
}

/// Where `O` goes, as an offset from the origin and a text anchor: below left of the axes as
/// textbooks put it, or the first other corner a curve through the origin leaves free.
fn origin_label_offset(curves: &[Vec<(f64, f64)>], ox: f64, oy: f64) -> (f64, f64, &'static str) {
    // (text dx, text dy, anchor, glyph box relative to the origin: x0, x1, y0, y1)
    let corners: [(f64, f64, &str, [f64; 4]); 4] = [
        (-4.0, 15.0, "end", [-14.0, -2.0, 3.0, 17.0]),
        (-4.0, -5.0, "end", [-14.0, -2.0, -17.0, -3.0]),
        (4.0, 15.0, "start", [2.0, 14.0, 3.0, 17.0]),
        (4.0, -5.0, "start", [2.0, 14.0, -17.0, -3.0]),
    ];
    let hits = |b: [f64; 4]| {
        let inside =
            |x: f64, y: f64| x >= ox + b[0] && x <= ox + b[1] && y >= oy + b[2] && y <= oy + b[3];
        curves.iter().any(|seg| {
            seg.windows(2).any(|w| {
                let ((x0, y0), (x1, y1)) = (w[0], w[1]);
                let len = (x1 - x0).hypot(y1 - y0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let steps = (len / 1.5).ceil().clamp(1.0, 400.0) as usize;
                (0..=steps).any(|k| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = k as f64 / steps as f64;
                    inside(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
                })
            })
        })
    };
    corners
        .iter()
        .find(|c| !hits(c.3))
        .map_or((-4.0, 15.0, "end"), |c| (c.0, c.1, c.2))
}

/// Exam figures always show `O`: widens the domain so both axes pass through the plot.
pub(crate) fn with_origin_in_view(state: &GraphState) -> GraphState {
    let mut out = state.clone();
    let (Some(x_min), Some(x_max), Some(y_min), Some(y_max)) = (
        parse_domain_bound(&state.x_min),
        parse_domain_bound(&state.x_max),
        parse_domain_bound(&state.y_min),
        parse_domain_bound(&state.y_max),
    ) else {
        return out;
    };
    if x_min >= x_max || y_min >= y_max {
        return out;
    }
    let pad_x = (x_max - x_min) * 0.04;
    let pad_y = (y_max - y_min) * 0.04;
    if x_min >= 0.0 {
        out.x_min = format!("{}", -pad_x);
    } else if x_max <= 0.0 {
        out.x_max = format!("{pad_x}");
    }
    if y_min >= 0.0 {
        out.y_min = format!("{}", -pad_y);
    } else if y_max <= 0.0 {
        out.y_max = format!("{pad_y}");
    }
    out
}

/// The plot box `(x, y, w, h)` for `bounds` inside an `avail_w`×`avail_h` area: equal units
/// centred like the exported figure, or the whole area when the spans differ wildly.
#[must_use]
pub(crate) fn exam_plot_box(
    avail_w: f64,
    avail_h: f64,
    bounds: PlotBounds,
    force_equal: bool,
) -> (f64, f64, f64, f64) {
    let inner_w = (avail_w - MARGIN_L - MARGIN_R).max(20.0);
    let inner_h = (avail_h - MARGIN_T - MARGIN_B).max(20.0);
    let ratio = bounds.x_span() / bounds.y_span();
    let equal = force_equal || (1.0 / MAX_EQUAL_RATIO..=MAX_EQUAL_RATIO).contains(&ratio);
    if !equal {
        return (MARGIN_L, MARGIN_T, inner_w, inner_h);
    }
    let unit = (inner_w / bounds.x_span()).min(inner_h / bounds.y_span());
    let (w, h) = (bounds.x_span() * unit, bounds.y_span() * unit);
    (
        MARGIN_L + (inner_w - w) * 0.5,
        MARGIN_T + (inner_h - h) * 0.5,
        w,
        h,
    )
}

/// Pixels per unit on each axis: equal units unless the spans differ wildly.
fn axis_units(bounds: PlotBounds, force_equal: bool) -> (f64, f64) {
    let ratio = bounds.x_span() / bounds.y_span();
    let equal = force_equal || (1.0 / MAX_EQUAL_RATIO..=MAX_EQUAL_RATIO).contains(&ratio);
    if equal {
        let unit = (MAX_PLOT_W / bounds.x_span())
            .min(MAX_PLOT_H / bounds.y_span())
            .min(MAX_UNIT_PX);
        (unit, unit)
    } else {
        (
            (MAX_PLOT_W / bounds.x_span()).min(MAX_UNIT_PX * 4.0),
            (MAX_PLOT_H * 0.75 / bounds.y_span()).min(MAX_UNIT_PX * 4.0),
        )
    }
}

#[allow(clippy::too_many_lines)]
/// Values, projections and asymptotes to mark, for a plot drawn at `sx`/`sy` pixels per unit
/// (label collisions are measured in pixels). `analysis` must come from [`with_origin_in_view`].
pub(crate) fn exam_features(
    state: &GraphState,
    analysis: &GraphAnalysis,
    sx: f64,
    sy: f64,
    comma: bool,
) -> Features {
    collect_features(
        state,
        &analysis.curves,
        &analysis.intersections,
        &analysis.param_values,
        analysis.domain.bounds,
        (sx, sy),
        comma,
    )
}

#[allow(clippy::too_many_lines)]
fn collect_features(
    state: &GraphState,
    curves: &[SampledCurve],
    intersections: &[crate::graph_eval::GraphIntersection],
    params: &HashMap<String, f64>,
    bounds: PlotBounds,
    (sx, sy): (f64, f64),
    comma: bool,
) -> Features {
    let mut f = Features::default();
    let in_view = |x: f64, y: f64| {
        x >= bounds.x_min && x <= bounds.x_max && y >= bounds.y_min && y <= bounds.y_max
    };
    let exact_tol = 1e-6;
    let approx_tol = bounds.x_span().max(bounds.y_span()) * 2e-3;

    // (x, y, tolerance, vertical label shift in px when the point sits on `Oy`)
    let mut points: Vec<(f64, f64, f64, f64)> = Vec::new();
    // (x, tolerance, side the label moves to, whether the label goes above the axis)
    let mut roots: Vec<(f64, f64, f64, bool)> = Vec::new();
    // (y, tolerance, vertical label shift in px)
    let mut intercepts: Vec<(f64, f64, f64)> = Vec::new();
    let mut asym_x: Vec<f64> = Vec::new();
    let mut asym_y: Vec<f64> = Vec::new();

    for sampled in curves {
        if sampled.color_slot.is_none() {
            continue;
        }
        match sampled.parsed.as_ref() {
            Some(ParsedCurve::Explicit(expr)) => {
                let fx = |x: f64| expr.eval_x_with_params(x, params);
                let explicit = analyze_explicit(&fx, bounds, &sampled.asymptotes);
                if explicit.extrema.len() <= MAX_EXTREMA_PER_CURVE {
                    let h = bounds.x_span() * 1e-3;
                    for &(x, y) in &explicit.extrema {
                        if in_view(x, y) {
                            // Below a minimum, above a maximum: away from the curve.
                            let shift = if fx(x + h) > y { 9.0 } else { -9.0 };
                            points.push((x, y, exact_tol, shift));
                        }
                    }
                }
                let h = bounds.x_span() * 1e-4;
                if explicit.roots.len() <= MAX_ROOTS_PER_CURVE {
                    for &x in &explicit.roots {
                        let (yl, yr) = (fx(x - h), fx(x + h));
                        // The label goes where the curve is not: beside a crossing, under a
                        // touching minimum, over a touching maximum.
                        let (side, above) = if yl < 0.0 && yr < 0.0 {
                            (0.0, true)
                        } else if yl > 0.0 && yr > 0.0 {
                            (0.0, false)
                        } else if yr > yl {
                            (1.0, false)
                        } else {
                            (-1.0, false)
                        };
                        roots.push((x, exact_tol, side, above));
                    }
                }
                if let Some(y0) = explicit.y_intercept
                    && y0 >= bounds.y_min
                    && y0 <= bounds.y_max
                {
                    // Left of `Oy` the curve sits above `y0` when it falls, below when it rises.
                    let slope = (fx(h) - fx(-h)) / (2.0 * h);
                    let shift = if slope > 0.05 { -8.0 } else { 8.0 };
                    intercepts.push((y0, exact_tol, shift));
                }
                for &ax in &sampled.asymptotes {
                    asym_x.push(ax);
                    f.vertical_asymptotes.push(ax);
                }
                if let Some((a, b)) = slant_asymptote(expr, params) {
                    if a.abs() < 1e-9 {
                        if b.abs() > 1e-9 && b >= bounds.y_min && b <= bounds.y_max {
                            asym_y.push(b);
                            f.slant_asymptotes.push((0.0, b));
                        }
                    } else {
                        f.slant_asymptotes.push((a, b));
                    }
                }
            }
            Some(ParsedCurve::Points(pts)) => {
                if pts.len() <= MAX_MARKED_POINTS {
                    for &(x, y) in pts {
                        if in_view(x, y) {
                            points.push((x, y, exact_tol, 0.0));
                            f.dots.push((x, y));
                        }
                    }
                }
            }
            Some(_) => {
                // Implicit, parametric and polar curves: mark where they cross the axes.
                for seg in &sampled.segments {
                    for pair in seg.windows(2) {
                        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
                        if (y0 < 0.0) != (y1 < 0.0) && (y1 - y0).abs() > 1e-12 {
                            let x = x0 + (x1 - x0) * (-y0 / (y1 - y0));
                            if x >= bounds.x_min && x <= bounds.x_max {
                                roots.push((x, approx_tol, x.signum(), false));
                            }
                        }
                        if (x0 < 0.0) != (x1 < 0.0) && (x1 - x0).abs() > 1e-12 {
                            let y = y0 + (y1 - y0) * (-x0 / (x1 - x0));
                            if y >= bounds.y_min && y <= bounds.y_max {
                                intercepts.push((y, approx_tol, -9.0 * y.signum()));
                            }
                        }
                    }
                }
            }
            None => {}
        }
    }

    if state.show_intersections {
        for pt in intersections {
            if in_view(pt.x, pt.y) {
                points.push((pt.x, pt.y, exact_tol, 0.0));
                f.dots.push((pt.x, pt.y));
            }
        }
    }
    points.truncate(MAX_MARKED_POINTS);

    let mut x_taken: Vec<f64> = Vec::new();
    let mut y_taken: Vec<f64> = Vec::new();
    // `side` moves the label off a curve crossing; `exact_only` drops values like `1,88` that an
    // exam figure leaves unlabelled (irrational roots are read from the curve, not the axis).
    let mut push_x = |f: &mut Features,
                      value: f64,
                      tol: f64,
                      mut flip: bool,
                      side: f64,
                      exact_only: bool,
                      priority: Priority| {
        if value.abs() * sx < 8.0 {
            return false; // collides with `O`
        }
        if x_taken
            .iter()
            .any(|&t| (t - value).abs() < 1e-7 * value.abs().max(1.0))
        {
            return true;
        }
        let Some(label) =
            exact_label(value, tol).or_else(|| (!exact_only).then(|| decimal_label(value, comma)))
        else {
            return false;
        };
        let half = label.approx_width() * 0.5;
        let nudge = side * (half + 3.0);
        let center = value * sx + nudge;
        // `O` sits below the axis just left of the origin.
        if !flip && center + half > -16.0 && center - half < -1.0 {
            flip = true;
        }
        let clash = f.x_marks.iter().any(|m| {
            let gap = (m.value * sx + m.nudge - center).abs();
            m.flip == flip && gap < (half + m.label.approx_width() * 0.5 + 4.0).max(MIN_LABEL_GAP_X)
        });
        if clash {
            return false;
        }
        x_taken.push(value);
        f.x_marks.push(AxisMark {
            value,
            label,
            flip,
            nudge,
            priority,
        });
        true
    };
    let mut push_y = |f: &mut Features,
                      value: f64,
                      tol: f64,
                      mut flip: bool,
                      mut nudge: f64,
                      exact_only: bool,
                      priority: Priority| {
        if value.abs() * sy < 8.0 {
            return false;
        }
        if y_taken
            .iter()
            .any(|&t| (t - value).abs() < 1e-7 * value.abs().max(1.0))
        {
            return true;
        }
        let Some(label) =
            exact_label(value, tol).or_else(|| (!exact_only).then(|| decimal_label(value, comma)))
        else {
            return false;
        };
        let half_h = if label.is_frac() { 13.0 } else { 7.0 };
        // Screen offset below the origin (down is positive).
        let mut center = -value * sy + nudge;
        if !flip && center + half_h > 3.0 && center - half_h < 18.0 {
            flip = true;
            // An intercept label moved right of `Oy` meets the curve on the other side.
            if priority == Priority::Intercept {
                nudge = -nudge;
                center = -value * sy + nudge;
            }
        }
        let need = if label.is_frac() {
            26.0
        } else {
            MIN_LABEL_GAP_Y
        };
        let clash = f
            .y_marks
            .iter()
            .any(|m| m.flip == flip && (-m.value * sy + m.nudge - center).abs() < need);
        if clash {
            return false;
        }
        y_taken.push(value);
        f.y_marks.push(AxisMark {
            value,
            label,
            flip,
            nudge,
            priority,
        });
        true
    };

    // Highest priority first: points (extrema, intersections) claim label room before the rest.
    for &(x, y, tol, shift) in &points {
        let on_x = y.abs() * sy < 1.0;
        let on_y = x.abs() * sx < 1.0;
        let mut shown = false;
        if !on_y {
            shown |= push_x(&mut f, x, tol, y < 0.0, 0.0, false, Priority::Point);
        }
        if !on_x {
            let nudge = if on_y { shift } else { 0.0 };
            shown |= push_y(&mut f, y, tol, x < 0.0, nudge, false, Priority::Point);
        }
        if shown && !on_x && !on_y {
            f.guides.push((x, y));
        }
    }
    for &ax in &asym_x {
        push_x(
            &mut f,
            ax,
            exact_tol,
            false,
            1.0,
            false,
            Priority::Asymptote,
        );
    }
    for &ay in &asym_y {
        push_y(
            &mut f,
            ay,
            exact_tol,
            false,
            -8.0,
            false,
            Priority::Asymptote,
        );
    }
    for &(x, tol, side, above) in &roots {
        push_x(&mut f, x, tol, above, side, true, Priority::Root);
    }
    for &(y, tol, shift) in &intercepts {
        push_y(&mut f, y, tol, false, shift, true, Priority::Intercept);
    }
    debug_assert!(f.x_marks.iter().all(|m| m.priority != Priority::Intercept));
    f.vertical_asymptotes.sort_by(f64::total_cmp);
    f.vertical_asymptotes
        .dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    f
}

struct ExplicitFeatures {
    roots: Vec<f64>,
    extrema: Vec<(f64, f64)>,
    y_intercept: Option<f64>,
}

#[allow(clippy::cast_precision_loss)]
fn analyze_explicit(
    fx: &dyn Fn(f64) -> f64,
    bounds: PlotBounds,
    asymptotes: &[f64],
) -> ExplicitFeatures {
    let n = ANALYSIS_SAMPLES;
    let step = bounds.x_span() / n as f64;
    let xs: Vec<f64> = (0..=n).map(|i| bounds.x_min + step * i as f64).collect();
    let ys: Vec<f64> = xs.iter().map(|&x| fx(x)).collect();
    let near_asym = |a: f64, b: f64| {
        asymptotes
            .iter()
            .any(|&p| p >= a - 2.0 * step && p <= b + 2.0 * step)
    };
    let y_jump = bounds.y_span() * 1.5;

    let mut roots: Vec<f64> = Vec::new();
    for i in 0..n {
        let (x0, x1, y0, y1) = (xs[i], xs[i + 1], ys[i], ys[i + 1]);
        if !y0.is_finite() || !y1.is_finite() || near_asym(x0, x1) {
            continue;
        }
        if y0 == 0.0 {
            roots.push(x0);
        } else if y0 * y1 < 0.0 && (y1 - y0).abs() < y_jump {
            roots.push(bisect_root(fx, x0, x1));
        }
    }
    if let (Some(&y_last), Some(&x_last)) = (ys.last(), xs.last())
        && y_last == 0.0
    {
        roots.push(x_last);
    }

    let mut extrema: Vec<(f64, f64)> = Vec::new();
    for i in 1..n {
        let (ya, yb, yc) = (ys[i - 1], ys[i], ys[i + 1]);
        if !(ya.is_finite() && yb.is_finite() && yc.is_finite()) || near_asym(xs[i - 1], xs[i + 1])
        {
            continue;
        }
        let d1 = yb - ya;
        let d2 = yc - yb;
        if d1 * d2 < 0.0 || (d1 != 0.0 && d2 == 0.0 && i + 2 <= n && (ys[i + 2] - yc) * d1 < 0.0) {
            let maximize = d1 > 0.0;
            let x = golden_extremum(fx, xs[i - 1], xs[i + 1], maximize);
            let y = fx(x);
            if y.is_finite() {
                extrema.push((x, y));
            }
        }
    }
    // A double root shows up as an extremum on the axis: keep it as a root too.
    for &(x, y) in &extrema {
        if y.abs() < 1e-7 && !roots.iter().any(|&r| (r - x).abs() < step * 2.0) {
            roots.push(x);
        }
    }
    roots.sort_by(f64::total_cmp);
    roots.dedup_by(|a, b| (*a - *b).abs() < step * 2.0);
    extrema.dedup_by(|a, b| (a.0 - b.0).abs() < step * 2.0);

    let y_intercept = (bounds.x_min <= 0.0 && bounds.x_max >= 0.0)
        .then(|| fx(0.0))
        .filter(|y| y.is_finite() && y.abs() > 1e-9);

    ExplicitFeatures {
        roots: roots.into_iter().map(clean_value).collect(),
        extrema: extrema
            .into_iter()
            .map(|(x, y)| (clean_value(x), clean_value(y)))
            .collect(),
        y_intercept: y_intercept.map(clean_value),
    }
}

/// Snaps numerical noise (`0.999999998`) onto the exact value it approximates.
fn clean_value(v: f64) -> f64 {
    let r = v.round();
    if (v - r).abs() < 1e-7 {
        return if r == 0.0 { 0.0 } else { r };
    }
    v
}

fn bisect_root(fx: &dyn Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    let mut f_lo = fx(lo);
    for _ in 0..60 {
        let mid = f64::midpoint(lo, hi);
        let f_mid = fx(mid);
        if f_mid == 0.0 {
            return mid;
        }
        if (f_mid < 0.0) == (f_lo < 0.0) {
            lo = mid;
            f_lo = f_mid;
        } else {
            hi = mid;
        }
    }
    f64::midpoint(lo, hi)
}

fn golden_extremum(fx: &dyn Fn(f64) -> f64, mut lo: f64, mut hi: f64, maximize: bool) -> f64 {
    let g = |x: f64| if maximize { -fx(x) } else { fx(x) };
    let inv_phi = (5.0_f64.sqrt() - 1.0) * 0.5;
    let mut c = hi - (hi - lo) * inv_phi;
    let mut d = lo + (hi - lo) * inv_phi;
    let (mut gc, mut gd) = (g(c), g(d));
    for _ in 0..80 {
        if gc < gd {
            hi = d;
            d = c;
            gd = gc;
            c = hi - (hi - lo) * inv_phi;
            gc = g(c);
        } else {
            lo = c;
            c = d;
            gc = gd;
            d = lo + (hi - lo) * inv_phi;
            gd = g(d);
        }
    }
    f64::midpoint(lo, hi)
}

/// `y = a x + b` that the curve approaches as `x → ±∞`, when both ends agree.
fn slant_asymptote(expr: &Expr, params: &HashMap<String, f64>) -> Option<(f64, f64)> {
    let fit = |sign: f64| {
        let (x1, x2, x3) = (sign * 1e5, sign * 1e6, sign * 1e7);
        let (y1, y2, y3) = (
            expr.eval_x_with_params(x1, params),
            expr.eval_x_with_params(x2, params),
            expr.eval_x_with_params(x3, params),
        );
        if !(y1.is_finite() && y2.is_finite() && y3.is_finite()) {
            return None;
        }
        let a = (y3 - y2) / (x3 - x2);
        let b = y3 - a * x3;
        let a_prev = (y2 - y1) / (x2 - x1);
        let b_prev = y2 - a_prev * x2;
        let a_ok = (a - a_prev).abs() < 1e-4 * a.abs().max(1.0);
        let b_ok = (b - b_prev).abs() < 2e-3 * b.abs().max(1.0);
        (a_ok && b_ok && a.abs() < 1e3).then_some((snap(a, 1e-4), snap(b, 2e-3)))
    };
    let right = fit(1.0)?;
    let left = fit(-1.0)?;
    let same = (right.0 - left.0).abs() < 1e-4 && (right.1 - left.1).abs() < 2e-3;
    // A line is its own asymptote: only report one when the curve is not that line.
    let is_line = {
        let probe = |x: f64| expr.eval_x_with_params(x, params) - (right.0 * x + right.1);
        probe(0.37).abs() < 1e-9 && probe(-1.3).abs() < 1e-9 && probe(2.1).abs() < 1e-9
    };
    (same && !is_line).then_some(right)
}

fn snap(v: f64, tol: f64) -> f64 {
    for den in [1.0, 2.0, 3.0, 4.0] {
        let r = (v * den).round() / den;
        if (v - r).abs() < tol {
            return if r == 0.0 { 0.0 } else { r };
        }
    }
    v
}

/// Writes `value` the way a textbook would: `2`, `1/2`, `π/3`, `√3`, `2√2`, else `1,25`.
#[cfg(test)]
fn nice_label(value: f64, tol: f64, comma: bool) -> Label {
    exact_label(value, tol).unwrap_or_else(|| decimal_label(value, comma))
}

/// `value` as an exact textbook value (`2`, `1/2`, `π/3`, `√3`, `2√2`), if it is one.
pub(crate) fn exact_label(value: f64, tol: f64) -> Option<Label> {
    let negative = value < 0.0;
    let a = value.abs();
    let minus = if negative { "−" } else { "" };
    let close = |x: f64, y: f64| (x - y).abs() <= tol * y.abs().max(1.0);

    if close(a, a.round()) {
        return Some(Label::Text(format!("{minus}{}", a.round())));
    }
    // Multiples of π (trigonometric graphs).
    for den in [1_u32, 2, 3, 4, 6] {
        let k = a / PI * f64::from(den);
        if k.round() >= 1.0 && close(k, k.round()) {
            let k = k.round();
            let num = if (k - 1.0).abs() < 0.5 {
                "π".to_owned()
            } else {
                format!("{k}π")
            };
            if den == 1 {
                return Some(Label::Text(format!("{minus}{num}")));
            }
            if gcd(k_as_u32(k), den) == 1 {
                return Some(Label::Frac {
                    negative,
                    num,
                    den: den.to_string(),
                });
            }
        }
    }
    // Simple fractions.
    for den in 2_u32..=9 {
        let p = a * f64::from(den);
        if close(p, p.round()) && gcd(k_as_u32(p.round()), den) == 1 {
            return Some(Label::Frac {
                negative,
                num: format!("{}", p.round()),
                den: den.to_string(),
            });
        }
    }
    // Square roots, simplified: √8 → 2√2, and over small denominators: √3/3.
    for den in [1_u32, 2, 3] {
        let scaled = a * f64::from(den);
        let sq = scaled * scaled;
        if sq < 400.0 && close(sq, sq.round()) {
            let n = k_as_u32(sq.round());
            let (outer, inner) = simplify_sqrt(n);
            if inner > 1 {
                let body = if outer == 1 {
                    format!("√{inner}")
                } else {
                    format!("{outer}√{inner}")
                };
                if den == 1 {
                    return Some(Label::Text(format!("{minus}{body}")));
                }
                if gcd(outer, den) == 1 {
                    return Some(Label::Frac {
                        negative,
                        num: body,
                        den: den.to_string(),
                    });
                }
            }
        }
    }
    None
}

/// `value` rounded for display: `1,25` (Vietnamese comma) or `1.25`.
pub(crate) fn decimal_label(value: f64, comma: bool) -> Label {
    let minus = if value < 0.0 { "−" } else { "" };
    let a = value.abs();
    let decimals = if a >= 100.0 {
        0
    } else if a >= 10.0 {
        1
    } else {
        2
    };
    let mut s = format!("{a:.decimals$}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_owned();
    }
    if comma {
        s = s.replace('.', ",");
    }
    Label::Text(format!("{minus}{s}"))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn k_as_u32(v: f64) -> u32 {
    v.abs().round().min(f64::from(u32::MAX)) as u32
}

const fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn simplify_sqrt(n: u32) -> (u32, u32) {
    let mut outer = 1;
    let mut inner = n;
    let mut k = 2;
    while k * k <= inner {
        while inner.is_multiple_of(k * k) {
            inner /= k * k;
            outer *= k;
        }
        k += 1;
    }
    (outer, inner)
}

#[derive(Clone, Copy)]
enum Anchor {
    Start,
    Middle,
    End,
}

/// Draws `label` vertically centred on `cy`, aligned on `x` by `anchor`.
fn emit_label(svg: &mut String, label: &Label, x: f64, cy: f64, anchor: Anchor) {
    match label {
        Label::Text(s) => {
            let anchor_attr = match anchor {
                Anchor::Start => "start",
                Anchor::Middle => "middle",
                Anchor::End => "end",
            };
            let _ = writeln!(
                svg,
                r#"    <text x="{x:.2}" y="{:.2}" text-anchor="{anchor_attr}">{}</text>"#,
                cy + NUM_PX * 0.33,
                escape_xml(s)
            );
        }
        Label::Frac { negative, num, den } => {
            let bar = text_width(num, FRAC_PX).max(text_width(den, FRAC_PX)) + 2.0;
            let sign_w = if *negative { NUM_PX * 0.6 } else { 0.0 };
            let total = sign_w + bar;
            let left = match anchor {
                Anchor::Start => x,
                Anchor::Middle => x - total * 0.5,
                Anchor::End => x - total,
            };
            if *negative {
                let _ = writeln!(
                    svg,
                    r#"    <text x="{:.2}" y="{:.2}" text-anchor="middle">−</text>"#,
                    left + sign_w * 0.45,
                    cy + NUM_PX * 0.33
                );
            }
            let mid = left + sign_w + bar * 0.5;
            let _ = writeln!(
                svg,
                r#"    <text x="{mid:.2}" y="{:.2}" font-size="{FRAC_PX}" text-anchor="middle">{}</text>"#,
                cy - 3.0,
                escape_xml(num)
            );
            let _ = writeln!(
                svg,
                r#"    <line x1="{:.2}" y1="{cy:.2}" x2="{:.2}" y2="{cy:.2}" stroke="{INK}" stroke-width="0.8" />"#,
                left + sign_w,
                left + sign_w + bar
            );
            let _ = writeln!(
                svg,
                r#"    <text x="{mid:.2}" y="{:.2}" font-size="{FRAC_PX}" text-anchor="middle">{}</text>"#,
                cy + FRAC_PX * 0.85 + 1.0,
                escape_xml(den)
            );
        }
    }
}

/// With several curves, names each one (`y = f(x)`) near where it leaves the frame.
fn emit_curve_names(
    svg: &mut String,
    state: &GraphState,
    curves: &[SampledCurve],
    bounds: PlotBounds,
    map_x: &dyn Fn(f64) -> f64,
    map_y: &dyn Fn(f64) -> f64,
) {
    let names = curve_name_positions(state, curves, bounds, map_x, map_y, MARGIN_L);
    if names.is_empty() {
        return;
    }
    let _ = writeln!(
        svg,
        r##"  <g fill="{INK}" font-size="{NUM_PX}" font-style="italic" stroke="#FFFFFF" stroke-width="3.2" stroke-linejoin="round" paint-order="stroke">"##
    );
    for (name, px, py) in names {
        let _ = writeln!(
            svg,
            r#"    <text x="{px:.2}" y="{py:.2}" text-anchor="end">{}</text>"#,
            escape_xml(&name)
        );
    }
    let _ = writeln!(svg, "  </g>");
}

/// Names (`y = f(x)`) for each drawn curve when there are several, with the pixel position of
/// the name's right end on its baseline: the rightmost spot on the curve where the name touches
/// no drawn curve and no earlier name, else the rightmost point inside the frame.
pub(crate) fn curve_name_positions(
    state: &GraphState,
    curves: &[SampledCurve],
    bounds: PlotBounds,
    map_x: &dyn Fn(f64) -> f64,
    map_y: &dyn Fn(f64) -> f64,
    min_left: f64,
) -> Vec<(String, f64, f64)> {
    let drawn: Vec<&SampledCurve> = curves
        .iter()
        .filter(|c| c.color_slot.is_some() && !c.segments.is_empty())
        .collect();
    if drawn.len() < 2 {
        return Vec::new();
    }
    let mut out: Vec<(String, f64, f64)> = Vec::new();
    let all_px: Vec<(f64, f64)> = drawn
        .iter()
        .flat_map(|c| c.segments.iter().flat_map(|s| s.iter()))
        .map(|&(x, y)| (map_x(x), map_y(y)))
        .collect();
    for sampled in drawn {
        let curve = &state.curves[sampled.curve_idx];
        let name = if curve.label.trim().is_empty() {
            format!("C{}", sampled.curve_idx + 1)
        } else if state.mode == GraphMode::Function && curve.label.contains('(') {
            format!("y = {}", curve.label.trim())
        } else {
            curve.label.trim().to_owned()
        };
        let name_w = text_width(&name, NUM_PX) + 4.0;
        let mut candidates: Vec<(f64, f64)> = sampled
            .segments
            .iter()
            .flat_map(|s| s.iter().copied())
            .filter(|&(x, y)| {
                x >= bounds.x_min
                    && x <= bounds.x_max - bounds.x_span() * 0.06
                    && y >= bounds.y_min + bounds.y_span() * 0.08
                    && y <= bounds.y_max - bounds.y_span() * 0.04
            })
            .map(|(x, y)| (map_x(x), map_y(y)))
            .collect();
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
        let free = |ax: f64, ay: f64| {
            let (l, r, t, b) = (
                ax - 4.0 - name_w - 3.0,
                ax - 1.0,
                ay - 8.0 - 15.0,
                ay - 8.0 + 4.0,
            );
            let hits_curve = all_px
                .iter()
                .any(|&(qx, qy)| qx > l && qx < r && qy > t && qy < b);
            let hits_name = out.iter().any(|(_, nx, ny)| {
                (nx - (ax - 4.0)).abs() < name_w + 6.0 && (ny - (ay - 8.0)).abs() < 16.0
            });
            !hits_curve && !hits_name && l > min_left
        };
        let Some(&(ax, ay)) = candidates
            .iter()
            .step_by(3)
            .find(|&&(ax, ay)| free(ax, ay))
            .or_else(|| candidates.first())
        else {
            continue;
        };
        out.push((name, (ax - 4.0).max(min_left + 20.0), ay - 8.0));
    }
    out
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::{Label, export_graph_exam_svg, nice_label};
    use crate::graph_eval::{GraphCurve, GraphState};
    use crate::i18n::Locale;

    fn state_with(exprs: &[&str], x: (&str, &str), y: (&str, &str)) -> GraphState {
        GraphState {
            curves: exprs
                .iter()
                .enumerate()
                .map(|(i, e)| GraphCurve {
                    id: i + 1,
                    label: ["f(x)", "g(x)", "h(x)"][i].to_owned(),
                    expr: (*e).to_owned(),
                    visible: true,
                    dashed: false,
                })
                .collect(),
            x_min: x.0.to_owned(),
            x_max: x.1.to_owned(),
            y_min: y.0.to_owned(),
            y_max: y.1.to_owned(),
            ..GraphState::default()
        }
    }

    #[test]
    fn vertical_asymptote_is_labelled_at_its_exact_value() {
        let fig = export_graph_exam_svg(
            &state_with(&["(x + 1)/(x - 2)"], ("-5", "6"), ("-5", "6")),
            Locale::Vi,
            false,
        );
        assert!(
            !fig.svg.contains("2,01"),
            "asymptote must read 2, not a sample position"
        );
        assert!(fig.svg.contains(">2<"));
    }

    #[test]
    fn origin_label_moves_off_a_curve_through_the_origin() {
        // x⁴ − 2x² has a maximum at O and falls on both sides: O cannot sit below left.
        let curve = vec![vec![(-40.0, 30.0), (0.0, 0.0), (40.0, 30.0)]];
        assert_eq!(super::origin_label_offset(&curve, 0.0, 0.0).1, -5.0);
        assert_eq!(
            super::origin_label_offset(&[], 0.0, 0.0),
            (-4.0, 15.0, "end")
        );
    }

    fn text(s: &str) -> Label {
        Label::Text(s.to_owned())
    }

    fn frac(negative: bool, num: &str, den: &str) -> Label {
        Label::Frac {
            negative,
            num: num.to_owned(),
            den: den.to_owned(),
        }
    }

    #[test]
    fn writes_values_exactly_like_a_textbook() {
        assert_eq!(nice_label(2.0, 1e-6, true), text("2"));
        assert_eq!(nice_label(-3.0, 1e-6, true), text("−3"));
        assert_eq!(nice_label(0.5, 1e-6, true), frac(false, "1", "2"));
        assert_eq!(nice_label(-2.0 / 3.0, 1e-6, true), frac(true, "2", "3"));
        assert_eq!(
            nice_label(std::f64::consts::FRAC_PI_2, 1e-6, true),
            frac(false, "π", "2")
        );
        assert_eq!(nice_label(-std::f64::consts::PI, 1e-6, true), text("−π"));
        assert_eq!(
            nice_label(3.0 * std::f64::consts::PI / 4.0, 1e-6, true),
            frac(false, "3π", "4")
        );
        assert_eq!(nice_label(2.0_f64.sqrt(), 1e-6, true), text("√2"));
        assert_eq!(nice_label(-(8.0_f64.sqrt()), 1e-6, true), text("−2√2"));
        assert_eq!(
            nice_label(3.0_f64.sqrt() / 3.0, 1e-6, true),
            frac(false, "√3", "3")
        );
        assert_eq!(nice_label(1.234_567, 1e-6, true), text("1,23"));
        assert_eq!(nice_label(1.234_567, 1e-6, false), text("1.23"));
    }

    #[test]
    fn cubic_marks_extrema_with_projections_and_roots() {
        // y = x^3 - 3x + 1: CĐ(−1; 3), CT(1; −1), y-intercept 1.
        let state = state_with(&["x^3 - 3x + 1"], ("-3", "3"), ("-3", "4"));
        let fig = export_graph_exam_svg(&state, Locale::Vi, false);
        let svg = &fig.svg;
        assert!(svg.contains(">O</text>"), "origin label");
        assert!(svg.contains(">x</text>") && svg.contains(">y</text>"));
        assert!(
            svg.contains("stroke-dasharray=\"3 2.5\""),
            "projection lines"
        );
        for v in [">−1<", ">1<", ">3<"] {
            assert!(svg.contains(v), "missing label {v}\n{svg}");
        }
        assert!(!svg.contains("#2"), "exam figures are black only");
        // Equal units: 6 by 7 domain must not be stretched.
        let ratio = (fig.width - 70.0) / (fig.height - 58.0);
        assert!((ratio - 6.0 / 7.0).abs() < 0.02, "ratio {ratio}");
    }

    #[test]
    fn rational_function_draws_both_asymptotes() {
        // y = (2x + 1)/(x − 1): TCĐ x = 1, TCN y = 2.
        let state = state_with(&["(2x+1)/(x-1)"], ("-4", "5"), ("-4", "7"));
        let svg = export_graph_exam_svg(&state, Locale::Vi, false).svg;
        assert!(svg.contains("stroke-dasharray=\"5 3\""));
        assert!(svg.contains(">2<"), "horizontal asymptote value\n{svg}");
        // Root −1/2 written as a fraction.
        assert!(svg.contains(">1</text>") && svg.contains(">2</text>"));
    }

    #[test]
    fn origin_is_always_in_view() {
        let state = state_with(&["x^2"], ("1", "4"), ("1", "16"));
        let svg = export_graph_exam_svg(&state, Locale::En, true).svg;
        assert!(svg.contains(">O</text>"));
        assert!(!svg.contains("fill=\"#FFFFFF\""), "transparent background");
    }

    #[test]
    fn renders_to_png() {
        let state = state_with(&["sin(x)", "x/2"], ("-7", "7"), ("-2", "2"));
        let fig = export_graph_exam_svg(&state, Locale::Vi, true);
        assert!(fig.svg.contains("y = f(x)") && fig.svg.contains("y = g(x)"));
        assert!(openmath_adapter_omml::svg_to_png_bytes(&fig.svg, 150).is_ok());
    }
}

#[cfg(test)]
mod gallery {
    use super::export_graph_exam_svg;
    use crate::graph_eval::{GraphCurve, GraphState};
    use crate::i18n::Locale;

    /// Writes PNGs of common exam graphs to `$EXAM_GALLERY_DIR` for visual review.
    #[test]
    #[ignore = "visual review helper"]
    #[allow(clippy::type_complexity)]
    fn write_gallery() {
        let Ok(dir) = std::env::var("EXAM_GALLERY_DIR") else {
            return;
        };
        let cases: &[(&str, &[&str], (&str, &str, &str, &str))] = &[
            ("cubic", &["x^3-3x+1"], ("-3", "3", "-3", "4")),
            ("cubic_neg", &["-x^3+3x^2-2"], ("-2", "4", "-3", "3")),
            ("quartic", &["x^4-2x^2-1"], ("-2.5", "2.5", "-3", "3")),
            ("quartic_w", &["-x^4+2x^2+1"], ("-2.5", "2.5", "-2", "3")),
            ("bac1", &["(2x+1)/(x-1)"], ("-4", "5", "-4", "7")),
            ("bac2", &["(x^2-x+1)/(x-1)"], ("-4", "5", "-6", "7")),
            ("parabola", &["x^2-2x-3"], ("-3", "5", "-5", "6")),
            ("sin", &["sin(x)"], ("-7", "7", "-2", "2")),
            ("two", &["x^2", "x+2"], ("-3", "3", "-1", "6")),
            ("exp_log", &["2^x", "ln(x)"], ("-3", "4", "-3", "5")),
            ("circle", &["x^2+y^2=4"], ("-3", "3", "-3", "3")),
            ("double_root", &["(x-1)^2(x+2)"], ("-3", "3", "-2", "6")),
        ];
        for (name, exprs, (a, b, c, d)) in cases {
            let state = GraphState {
                curves: exprs
                    .iter()
                    .enumerate()
                    .map(|(i, e)| GraphCurve {
                        id: i + 1,
                        label: ["f(x)", "g(x)", "h(x)"][i].to_owned(),
                        expr: (*e).to_owned(),
                        visible: true,
                        dashed: false,
                    })
                    .collect(),
                x_min: (*a).to_owned(),
                x_max: (*b).to_owned(),
                y_min: (*c).to_owned(),
                y_max: (*d).to_owned(),
                ..GraphState::default()
            };
            let fig = export_graph_exam_svg(&state, Locale::Vi, false);
            let png = openmath_adapter_omml::svg_to_png_bytes(&fig.svg, 110).unwrap_or_default();
            let _ = std::fs::write(format!("{dir}/{name}.png"), png);
        }
    }
}
