use std::collections::{HashMap, VecDeque};
use std::f64::consts::{E, PI, TAU};
use std::fmt::Write as _;

use crate::design::Design;
use crate::i18n::{Locale, Messages, fmt, tr_for};

/// Maximum number of curves simultaneously visible on one graph (Artboard 33F).
pub(crate) const MAX_VISIBLE_CURVES: usize = 3;

/// Maximum total number of curve entries stored in the function list.
pub(crate) const MAX_TOTAL_CURVES: usize = 6;

const FUNCTION_SAMPLES: usize = 400;
const PARAMETRIC_SAMPLES: usize = 480;
const POLAR_SAMPLES: usize = 400;
const IMPLICIT_GRID_COLS: usize = 140;
const IMPLICIT_GRID_ROWS: usize = 105;
const IMPLICIT_BISECT_ITERS: usize = 4;
const BISECTION_ITERS: usize = 32;
const POLE_REFINE_ITERS: usize = 18;
const DEFAULT_FALLBACK_DOMAIN: PlotBounds = PlotBounds {
    x_min: -6.0,
    x_max: 6.0,
    y_min: -2.5,
    y_max: 2.5,
};

/// Plot coordinate mode in Graph View (v1.4 / v2.1 Section C.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum GraphMode {
    #[default]
    Function,
    Parametric,
    Polar,
    Points,
}

impl GraphMode {
    pub(crate) const ALL: [Self; 4] = [Self::Function, Self::Parametric, Self::Polar, Self::Points];

    pub(crate) fn label(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Function => m.graph.mode_function.as_str(),
            Self::Parametric => m.graph.mode_parametric.as_str(),
            Self::Polar => m.graph.mode_polar.as_str(),
            Self::Points => m.graph.mode_points.as_str(),
        }
    }

    pub(crate) const fn default_new_expr(self, idx: usize) -> &'static str {
        match self {
            Self::Function => match idx % 4 {
                0 => "cos(x)",
                1 => "0,5x",
                2 => "x^3/8 - x",
                _ => "e^x",
            },
            Self::Parametric => match idx % 3 {
                0 => "2cos(t); 2sin(t)",
                1 => "cos(2t); sin(3t)",
                _ => "t; t^2/4",
            },
            Self::Polar => match idx % 3 {
                0 => "1 + cos(theta)",
                1 => "2sin(3theta)",
                _ => "1,5",
            },
            Self::Points => "(-2; -1); (0; 0,5); (2; 1,5)",
        }
    }

    pub(crate) fn input_hint(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Function => m.graph.hint_function.as_str(),
            Self::Parametric => m.graph.hint_parametric.as_str(),
            Self::Polar => m.graph.hint_polar.as_str(),
            Self::Points => m.graph.hint_points.as_str(),
        }
    }
}

/// Single plottable curve entry in the Graph View function list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GraphCurve {
    pub(crate) id: usize,
    pub(crate) label: String,
    pub(crate) expr: String,
    pub(crate) visible: bool,
    pub(crate) dashed: bool,
}

/// Identifier for each built-in 1-click graph example preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GraphExampleId {
    Heart,
    Circle,
    SinParabola,
    Asymptotes,
    PolarRose,
    Lissajous,
    Harmonic,
    Damped,
    Velocity,
    AlternatingCurrent,
    Decay,
}

/// Static curve specification belonging to a [`GraphExample`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct GraphExampleCurve {
    pub(crate) label: &'static str,
    pub(crate) expr: &'static str,
    pub(crate) dashed: bool,
}

/// Curated 1-click example preset for the Graph View.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GraphExample {
    pub(crate) id: GraphExampleId,
    pub(crate) mode: GraphMode,
    pub(crate) curves: &'static [GraphExampleCurve],
    pub(crate) x_min: &'static str,
    pub(crate) x_max: &'static str,
    pub(crate) y_min: &'static str,
    pub(crate) y_max: &'static str,
    pub(crate) equal_aspect: bool,
}

impl GraphExample {
    #[must_use]
    pub(crate) fn title(&self, m: &'static Messages) -> &'static str {
        match self.id {
            GraphExampleId::Heart => m.graph.example_heart.as_str(),
            GraphExampleId::Circle => m.graph.example_circle.as_str(),
            GraphExampleId::SinParabola => m.graph.example_sin_parabola.as_str(),
            GraphExampleId::Asymptotes => m.graph.example_asymptotes.as_str(),
            GraphExampleId::PolarRose => m.graph.example_polar_rose.as_str(),
            GraphExampleId::Lissajous => m.graph.example_lissajous.as_str(),
            GraphExampleId::Harmonic => m.graph.example_harmonic.as_str(),
            GraphExampleId::Damped => m.graph.example_damped.as_str(),
            GraphExampleId::Velocity => m.graph.example_velocity.as_str(),
            GraphExampleId::AlternatingCurrent => m.graph.example_ac.as_str(),
            GraphExampleId::Decay => m.graph.example_decay.as_str(),
        }
    }

    #[must_use]
    pub(crate) fn preview_expr(&self) -> String {
        self.curves
            .iter()
            .map(|c| prettify_math_expr(c.expr))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Built-in curated examples covering implicit, explicit, polar, and parametric curves.
pub(crate) const GRAPH_EXAMPLES: [GraphExample; 11] = [
    GraphExample {
        id: GraphExampleId::Heart,
        mode: GraphMode::Function,
        curves: &[GraphExampleCurve {
            label: "f(x)",
            expr: "(x^{2}+y^{2}-1)^{3}-x^{2}y^{3}=0",
            dashed: false,
        }],
        x_min: "-1.8",
        x_max: "1.8",
        y_min: "-1.4",
        y_max: "1.5",
        equal_aspect: true,
    },
    GraphExample {
        id: GraphExampleId::Circle,
        mode: GraphMode::Function,
        curves: &[GraphExampleCurve {
            label: "f(x)",
            expr: "x^2 + y^2 = 4",
            dashed: false,
        }],
        x_min: "-4",
        x_max: "4",
        y_min: "-3",
        y_max: "3",
        equal_aspect: true,
    },
    GraphExample {
        id: GraphExampleId::SinParabola,
        mode: GraphMode::Function,
        curves: &[
            GraphExampleCurve {
                label: "f(x)",
                expr: "sin(x)",
                dashed: false,
            },
            GraphExampleCurve {
                label: "g(x)",
                expr: "x^2/4",
                dashed: false,
            },
        ],
        x_min: "-6",
        x_max: "6",
        y_min: "-2.5",
        y_max: "2.5",
        equal_aspect: false,
    },
    GraphExample {
        id: GraphExampleId::Asymptotes,
        mode: GraphMode::Function,
        curves: &[GraphExampleCurve {
            label: "f(x)",
            expr: "1/x",
            dashed: false,
        }],
        x_min: "-6",
        x_max: "6",
        y_min: "-4",
        y_max: "4",
        equal_aspect: false,
    },
    GraphExample {
        id: GraphExampleId::PolarRose,
        mode: GraphMode::Polar,
        curves: &[GraphExampleCurve {
            label: "f(x)",
            expr: "2sin(3theta)",
            dashed: false,
        }],
        x_min: "-3",
        x_max: "3",
        y_min: "-2.5",
        y_max: "2.5",
        equal_aspect: true,
    },
    GraphExample {
        id: GraphExampleId::Lissajous,
        mode: GraphMode::Parametric,
        curves: &[GraphExampleCurve {
            label: "f(x)",
            expr: "2cos(2t); 2sin(3t)",
            dashed: false,
        }],
        x_min: "-3",
        x_max: "3",
        y_min: "-2.5",
        y_max: "2.5",
        equal_aspect: true,
    },
    // Physics: time on the horizontal axis (`name(t) = …`).
    GraphExample {
        id: GraphExampleId::Harmonic,
        mode: GraphMode::Function,
        curves: &[GraphExampleCurve {
            label: "x(t)",
            expr: "4cos(2t + pi/3)",
            dashed: false,
        }],
        x_min: "0",
        x_max: "7",
        y_min: "-5",
        y_max: "5",
        equal_aspect: false,
    },
    // Physics: time on the horizontal axis (`name(t) = …`).
    GraphExample {
        id: GraphExampleId::Damped,
        mode: GraphMode::Function,
        curves: &[
            GraphExampleCurve {
                label: "x(t)",
                expr: "3e^(-0,25t)cos(3t)",
                dashed: false,
            },
            GraphExampleCurve {
                label: "A(t)",
                expr: "3e^(-0,25t)",
                dashed: true,
            },
        ],
        x_min: "0",
        x_max: "12",
        y_min: "-3,5",
        y_max: "3,5",
        equal_aspect: false,
    },
    // Physics: time on the horizontal axis (`name(t) = …`).
    GraphExample {
        id: GraphExampleId::Velocity,
        mode: GraphMode::Function,
        curves: &[GraphExampleCurve {
            label: "v(t)",
            expr: "2 + 1,5t",
            dashed: false,
        }],
        x_min: "0",
        x_max: "6",
        y_min: "0",
        y_max: "12",
        equal_aspect: false,
    },
    // Physics: time on the horizontal axis (`name(t) = …`).
    GraphExample {
        id: GraphExampleId::AlternatingCurrent,
        mode: GraphMode::Function,
        curves: &[
            GraphExampleCurve {
                label: "u(t)",
                expr: "4cos(t)",
                dashed: false,
            },
            GraphExampleCurve {
                label: "i(t)",
                expr: "2cos(t - pi/3)",
                dashed: true,
            },
        ],
        x_min: "0",
        x_max: "12,6",
        y_min: "-5",
        y_max: "5",
        equal_aspect: false,
    },
    // Physics: time on the horizontal axis (`name(t) = …`).
    GraphExample {
        id: GraphExampleId::Decay,
        mode: GraphMode::Function,
        curves: &[GraphExampleCurve {
            label: "N(t)",
            expr: "100e^(-0,35t)",
            dashed: false,
        }],
        x_min: "0",
        x_max: "12",
        y_min: "0",
        y_max: "110",
        equal_aspect: false,
    },
];

/// Interactive scalar parameter slider auto-detected from graph expressions.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GraphParameter {
    pub(crate) name: String,
    pub(crate) value: f64,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) step: f64,
}

impl GraphParameter {
    #[must_use]
    pub(crate) fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: 1.0,
            min: -5.0,
            max: 5.0,
            step: 0.1,
        }
    }

    #[must_use]
    pub(crate) fn snap(&self, raw: f64) -> f64 {
        let clamped = raw.clamp(self.min, self.max);
        let step = if self.step > 1e-9 { self.step } else { 0.1 };
        let snapped = (clamped / step).round() * step;
        let rounded = (snapped * 1000.0).round() / 1000.0;
        let clean = if rounded.abs() < 1e-9 { 0.0 } else { rounded };
        clean.clamp(self.min, self.max)
    }
}

/// Shared state for Graphing Mode (Artboards 04, 21, 33, 35).
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct GraphState {
    pub(crate) mode: GraphMode,
    pub(crate) curves: Vec<GraphCurve>,
    pub(crate) selected_idx: usize,
    pub(crate) next_curve_id: usize,
    pub(crate) x_min: String,
    pub(crate) x_max: String,
    pub(crate) y_min: String,
    pub(crate) y_max: String,
    pub(crate) show_grid: bool,
    pub(crate) equal_aspect: bool,
    pub(crate) show_intersections: bool,
    /// Draw like a Vietnamese exam paper (`Oxy` arrows, exact key values, no grid, black ink).
    pub(crate) exam_style: bool,
    pub(crate) hover_x: Option<f64>,
    pub(crate) hover_y: Option<f64>,
    pub(crate) error_banner_dismissed: bool,
    pub(crate) examples_open: bool,
    pub(crate) parameters: Vec<GraphParameter>,
}

impl Default for GraphState {
    fn default() -> Self {
        Self {
            mode: GraphMode::Function,
            curves: Vec::new(),
            selected_idx: 0,
            next_curve_id: 1,
            x_min: "-6".to_owned(),
            x_max: "6".to_owned(),
            y_min: "-2.5".to_owned(),
            y_max: "2.5".to_owned(),
            show_grid: true,
            equal_aspect: false,
            show_intersections: true,
            exam_style: true,
            hover_x: None,
            hover_y: None,
            error_banner_dismissed: false,
            examples_open: false,
            parameters: Vec::new(),
        }
    }
}

impl GraphState {
    /// Replaces the current curves and viewport with a curated [`GraphExample`].
    pub(crate) fn apply_example(&mut self, example: &GraphExample) {
        self.mode = example.mode;
        self.curves = example
            .curves
            .iter()
            .enumerate()
            .map(|(i, spec)| GraphCurve {
                id: i + 1,
                label: spec.label.to_owned(),
                expr: spec.expr.to_owned(),
                visible: true,
                dashed: spec.dashed,
            })
            .collect();
        self.selected_idx = 0;
        self.next_curve_id = self.curves.len() + 1;
        example.x_min.clone_into(&mut self.x_min);
        example.x_max.clone_into(&mut self.x_max);
        example.y_min.clone_into(&mut self.y_min);
        example.y_max.clone_into(&mut self.y_max);
        self.equal_aspect = example.equal_aspect;
        self.hover_x = None;
        self.hover_y = None;
        self.error_banner_dismissed = false;
        self.examples_open = false;
        self.parameters.clear();
        self.sync_parameters(Locale::Vi);
    }

    /// Removes all curves and returns the graph to the clean empty state.
    pub(crate) fn clear_curves(&mut self) {
        self.curves.clear();
        self.selected_idx = 0;
        self.hover_x = None;
        self.hover_y = None;
        self.error_banner_dismissed = false;
        self.examples_open = false;
        self.parameters.clear();
    }

    /// Synchronizes `self.parameters` with free single-letter parameters used across visible
    /// curves, preserving existing slider values while dropping unused parameters.
    pub(crate) fn sync_parameters(&mut self, locale: Locale) {
        let detected = detect_curve_parameters(self, locale);
        if detected.is_empty() {
            self.parameters.clear();
            return;
        }
        let existing: HashMap<String, GraphParameter> = self
            .parameters
            .drain(..)
            .map(|p| (p.name.clone(), p))
            .collect();
        self.parameters = detected
            .into_iter()
            .map(|name| {
                existing
                    .get(&name)
                    .cloned()
                    .unwrap_or_else(|| GraphParameter::new(name))
            })
            .collect();
    }
}

/// Numeric coordinate bounds of the plotting viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlotBounds {
    pub(crate) x_min: f64,
    pub(crate) x_max: f64,
    pub(crate) y_min: f64,
    pub(crate) y_max: f64,
}

impl PlotBounds {
    #[must_use]
    pub(crate) fn x_span(self) -> f64 {
        (self.x_max - self.x_min).max(1e-9)
    }

    #[must_use]
    pub(crate) fn y_span(self) -> f64 {
        (self.y_max - self.y_min).max(1e-9)
    }

    /// Expands the narrower axis so 1 unit in `x` equals 1 unit in `y` in screen pixels.
    #[must_use]
    pub(crate) fn with_equal_aspect(self, width_px: f64, height_px: f64) -> Self {
        if width_px <= 1.0 || height_px <= 1.0 {
            return self;
        }
        let px_per_x = width_px / self.x_span();
        let px_per_y = height_px / self.y_span();
        if (px_per_x - px_per_y).abs() <= 1e-6 {
            return self;
        }
        let scale = px_per_x.min(px_per_y);
        let half_x = (width_px / scale) * 0.5;
        let half_y = (height_px / scale) * 0.5;
        let cx = f64::midpoint(self.x_min, self.x_max);
        let cy = f64::midpoint(self.y_min, self.y_max);
        Self {
            x_min: cx - half_x,
            x_max: cx + half_x,
            y_min: cy - half_y,
            y_max: cy + half_y,
        }
    }
}

/// Validation result for user-entered `x`/`y` domain bounds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DomainCheck {
    pub(crate) bounds: PlotBounds,
    pub(crate) x_error: Option<String>,
    pub(crate) y_error: Option<String>,
}

impl DomainCheck {
    #[must_use]
    pub(crate) fn is_valid(&self) -> bool {
        self.x_error.is_none() && self.y_error.is_none()
    }

    #[must_use]
    pub(crate) fn first_error(&self) -> Option<&str> {
        self.x_error.as_deref().or(self.y_error.as_deref())
    }
}

/// Syntax error with 1-based character offset and Vietnamese explanation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParseError {
    pub(crate) position: usize,
    pub(crate) message: String,
}

/// Supported built-in unary math functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MathFn {
    Sin,
    Cos,
    Tan,
    Cot,
    Sec,
    Csc,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Ln,
    Log10,
    Log2,
    Exp,
    Sqrt,
    Cbrt,
    Abs,
    Floor,
    Ceil,
}

impl MathFn {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "sin" => Some(Self::Sin),
            "cos" => Some(Self::Cos),
            "tan" | "tg" => Some(Self::Tan),
            "cot" | "cotg" => Some(Self::Cot),
            "sec" => Some(Self::Sec),
            "csc" => Some(Self::Csc),
            "asin" | "arcsin" => Some(Self::Asin),
            "acos" | "arccos" => Some(Self::Acos),
            "atan" | "arctan" => Some(Self::Atan),
            "sinh" => Some(Self::Sinh),
            "cosh" => Some(Self::Cosh),
            "tanh" => Some(Self::Tanh),
            "ln" => Some(Self::Ln),
            "log" | "lg" => Some(Self::Log10),
            "log2" => Some(Self::Log2),
            "exp" => Some(Self::Exp),
            "sqrt" => Some(Self::Sqrt),
            "cbrt" => Some(Self::Cbrt),
            "abs" => Some(Self::Abs),
            "floor" => Some(Self::Floor),
            "ceil" => Some(Self::Ceil),
            _ => None,
        }
    }

    fn eval(self, v: f64) -> f64 {
        match self {
            Self::Sin => v.sin(),
            Self::Cos => v.cos(),
            Self::Tan => v.tan(),
            Self::Cot => {
                let t = v.tan();
                if t.abs() < 1e-12 { f64::NAN } else { 1.0 / t }
            }
            Self::Sec => {
                let c = v.cos();
                if c.abs() < 1e-12 { f64::NAN } else { 1.0 / c }
            }
            Self::Csc => {
                let s = v.sin();
                if s.abs() < 1e-12 { f64::NAN } else { 1.0 / s }
            }
            Self::Asin => v.asin(),
            Self::Acos => v.acos(),
            Self::Atan => v.atan(),
            Self::Sinh => v.sinh(),
            Self::Cosh => v.cosh(),
            Self::Tanh => v.tanh(),
            Self::Ln => {
                if v <= 0.0 {
                    f64::NAN
                } else {
                    v.ln()
                }
            }
            Self::Log10 => {
                if v <= 0.0 {
                    f64::NAN
                } else {
                    v.log10()
                }
            }
            Self::Log2 => {
                if v <= 0.0 {
                    f64::NAN
                } else {
                    v.log2()
                }
            }
            Self::Exp => v.exp(),
            Self::Sqrt => {
                if v < 0.0 {
                    f64::NAN
                } else {
                    v.sqrt()
                }
            }
            Self::Cbrt => v.cbrt(),
            Self::Abs => v.abs(),
            Self::Floor => v.floor(),
            Self::Ceil => v.ceil(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

#[allow(clippy::approx_constant)]
const GOLDEN_PHI: f64 = 1.618_033_988_749_895;

/// Abstract syntax tree for a single scalar mathematical expression.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Expr {
    Number(f64),
    Var(VarKind),
    Param(String),
    Neg(Box<Self>),
    Binary(BinOp, Box<Self>, Box<Self>),
    Call(MathFn, Box<Self>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VarKind {
    X,
    Y,
    T,
    Theta,
}

impl Expr {
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn eval_full(&self, x: f64, y: f64, t: f64, theta: f64) -> f64 {
        self.eval_opt(x, y, t, theta, None)
    }

    #[must_use]
    pub(crate) fn eval_with_params(
        &self,
        x: f64,
        y: f64,
        t: f64,
        theta: f64,
        params: &HashMap<String, f64>,
    ) -> f64 {
        self.eval_opt(x, y, t, theta, Some(params))
    }

    fn eval_opt(
        &self,
        x: f64,
        y: f64,
        t: f64,
        theta: f64,
        params: Option<&HashMap<String, f64>>,
    ) -> f64 {
        match self {
            Self::Number(v) => *v,
            Self::Var(VarKind::X) => x,
            Self::Var(VarKind::Y) => y,
            Self::Var(VarKind::T) => t,
            Self::Var(VarKind::Theta) => theta,
            Self::Param(name) => params.and_then(|map| map.get(name).copied()).unwrap_or(1.0),
            Self::Neg(inner) => -inner.eval_opt(x, y, t, theta, params),
            Self::Binary(op, lhs, rhs) => {
                let a = lhs.eval_opt(x, y, t, theta, params);
                let b = rhs.eval_opt(x, y, t, theta, params);
                match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => {
                        if b == 0.0 {
                            f64::NAN
                        } else {
                            a / b
                        }
                    }
                    BinOp::Pow => eval_pow(a, b),
                }
            }
            Self::Call(func, arg) => func.eval(arg.eval_opt(x, y, t, theta, params)),
        }
    }

    fn eval_constant_only(&self) -> f64 {
        match self {
            Self::Number(v) => *v,
            Self::Var(_) | Self::Param(_) => f64::NAN,
            Self::Neg(inner) => -inner.eval_constant_only(),
            Self::Binary(op, lhs, rhs) => {
                let a = lhs.eval_constant_only();
                let b = rhs.eval_constant_only();
                match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Div => {
                        if b == 0.0 {
                            f64::NAN
                        } else {
                            a / b
                        }
                    }
                    BinOp::Pow => eval_pow(a, b),
                }
            }
            Self::Call(func, arg) => func.eval(arg.eval_constant_only()),
        }
    }

    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn eval(&self, x: f64, t: f64, theta: f64) -> f64 {
        self.eval_full(x, 0.0, t, theta)
    }

    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn eval_x(&self, x: f64) -> f64 {
        self.eval_full(x, 0.0, x, x)
    }

    #[must_use]
    pub(crate) fn eval_x_with_params(&self, x: f64, params: &HashMap<String, f64>) -> f64 {
        self.eval_with_params(x, 0.0, x, x, params)
    }

    #[must_use]
    pub(crate) fn eval_xy_with_params(&self, x: f64, y: f64, params: &HashMap<String, f64>) -> f64 {
        self.eval_with_params(x, y, x, x, params)
    }

    #[must_use]
    pub(crate) fn contains_var(&self, kind: VarKind) -> bool {
        match self {
            Self::Number(_) | Self::Param(_) => false,
            Self::Var(v) => *v == kind,
            Self::Neg(inner) | Self::Call(_, inner) => inner.contains_var(kind),
            Self::Binary(_, l, r) => l.contains_var(kind) || r.contains_var(kind),
        }
    }

    fn collect_params(&self, out: &mut Vec<String>) {
        match self {
            Self::Number(_) | Self::Var(_) => {}
            Self::Param(name) => {
                if !out.contains(name) {
                    out.push(name.clone());
                }
            }
            Self::Neg(inner) | Self::Call(_, inner) => inner.collect_params(out),
            Self::Binary(_, l, r) => {
                l.collect_params(out);
                r.collect_params(out);
            }
        }
    }

    fn contains_tan_or_cot(&self) -> bool {
        match self {
            Self::Number(_) | Self::Var(_) | Self::Param(_) => false,
            Self::Neg(inner) => inner.contains_tan_or_cot(),
            Self::Binary(_, l, r) => l.contains_tan_or_cot() || r.contains_tan_or_cot(),
            Self::Call(MathFn::Tan | MathFn::Cot | MathFn::Sec | MathFn::Csc, _) => true,
            Self::Call(_, arg) => arg.contains_tan_or_cot(),
        }
    }
}

fn eval_pow(base: f64, exp: f64) -> f64 {
    if !base.is_finite() || !exp.is_finite() {
        return f64::NAN;
    }
    if base < 0.0 {
        let rounded = exp.round();
        if (exp - rounded).abs() < 1e-9 && rounded.abs() < 1e6 {
            #[allow(clippy::cast_possible_truncation)]
            let int_exp = rounded as i32;
            return base.powi(int_exp);
        }
        // Handle odd integer roots such as x^(1/3) cleanly for negative bases.
        let inv = 1.0 / exp;
        let inv_round = inv.round();
        if (inv - inv_round).abs() < 1e-9 && inv_round.abs() < 100.0 {
            #[allow(clippy::cast_possible_truncation)]
            let denom = inv_round as i64;
            if denom % 2 != 0 {
                return -(-base).powf(exp);
            }
        }
        return f64::NAN;
    }
    base.powf(exp)
}

/// Parsed representation matching the active [`GraphMode`].
#[derive(Debug, Clone)]
pub(crate) enum ParsedCurve {
    Explicit(Expr),
    Implicit(Expr),
    Parametric(Expr, Expr),
    Polar(Expr),
    Points(Vec<(f64, f64)>),
}

/// Information about a curve exceeding the visible `y` range (Artboard 33E).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OverflowInfo {
    pub(crate) expr_display: String,
    pub(crate) bound_y: f64,
    pub(crate) cross_x: f64,
    pub(crate) is_upper: bool,
    pub(crate) subtitle: String,
}

/// Intersection point between two visible curves.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GraphIntersection {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) curve_a: usize,
    pub(crate) curve_b: usize,
    pub(crate) label: String,
}

/// Analyzed and sampled data for one entry in `GraphState::curves`.
#[derive(Debug, Clone)]
pub(crate) struct SampledCurve {
    pub(crate) curve_idx: usize,
    pub(crate) color_slot: Option<usize>,
    pub(crate) segments: Vec<Vec<(f64, f64)>>,
    pub(crate) points: Vec<(f64, f64)>,
    pub(crate) asymptotes: Vec<f64>,
    pub(crate) discontinuity_note: Option<String>,
    pub(crate) error: Option<ParseError>,
    pub(crate) parsed: Option<ParsedCurve>,
}

/// Complete computed plot snapshot for rendering and SVG export.
#[derive(Debug, Clone)]
pub(crate) struct GraphAnalysis {
    pub(crate) domain: DomainCheck,
    pub(crate) curves: Vec<SampledCurve>,
    pub(crate) intersections: Vec<GraphIntersection>,
    pub(crate) y_overflow: Option<OverflowInfo>,
    pub(crate) suggested_y: (f64, f64),
    pub(crate) visible_count: usize,
    pub(crate) param_values: HashMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Pipe,
    Eof,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    pos: usize,
}

/// Returns `true` when `lhs` is an explicit function declaration such as `y`, `f(x)`, `g'(x)`.
///
/// Built-in math functions (e.g. `sin(x)`) and independent variable `x` are explicitly excluded
/// so equations like `sin(x) = 0.5` and `x = 2` are parsed as implicit equations.
fn is_explicit_function_lhs(lhs: &str) -> bool {
    let clean: String = lhs.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.is_empty() {
        return false;
    }
    if clean.eq_ignore_ascii_case("y") {
        return true;
    }
    // `v(t) = …` (physics) is an explicit function of time; time is plotted on the x axis.
    if let Some(prefix) = clean
        .strip_suffix("(x)")
        .or_else(|| clean.strip_suffix("(X)"))
        .or_else(|| clean.strip_suffix("(t)"))
    {
        if prefix.is_empty() {
            return false;
        }
        let mut chars = prefix.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if !first.is_ascii_alphabetic() {
            return false;
        }
        let valid_rest = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '\'' | '′'));
        if !valid_rest {
            return false;
        }
        let base_name: String = prefix
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect();
        return MathFn::from_name(&base_name.to_ascii_lowercase()).is_none();
    }
    false
}

/// Returns `true` when `lhs` is a polar declaration such as `r` or `r(theta)` / `r(θ)`.
fn is_polar_lhs(lhs: &str) -> bool {
    let clean: String = lhs
        .replace(r"\theta", "theta")
        .replace('θ', "theta")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    clean == "r" || clean == "r(theta)"
}

/// Strips an explicit scalar LHS (`f(x) = `, `y = `, or `r(θ) = `) when applicable.
fn strip_explicit_or_polar_lhs(raw: &str) -> (&str, usize) {
    let trimmed_start_bytes = raw.len() - raw.trim_start().len();
    let trimmed = raw.trim();
    if let Some(eq_idx) = find_top_level_delim(trimmed, '=') {
        let lhs = trimmed[..eq_idx].trim();
        let rhs_raw = &trimmed[eq_idx + 1..];
        let has_second_eq = find_top_level_delim(rhs_raw, '=').is_some();
        if !has_second_eq && (is_explicit_function_lhs(lhs) || is_polar_lhs(lhs)) {
            let leading_ws = rhs_raw.len() - rhs_raw.trim_start().len();
            let offset_bytes = trimmed_start_bytes + eq_idx + 1 + leading_ws;
            let char_offset = raw[..offset_bytes.min(raw.len())].chars().count();
            return (rhs_raw.trim(), char_offset);
        }
    }
    let char_offset = raw[..trimmed_start_bytes].chars().count();
    (trimmed, char_offset)
}

/// Normalizes LaTeX, Unicode operators, superscripts, and Vietnamese decimal commas without
/// stripping any `=` equation sides.
fn normalize_math_body(raw: &str, convert_decimal_comma: bool) -> String {
    let mut s = raw.trim().to_owned();

    // Strip common LaTeX sizing / formatting wrappers first.
    for noise in [
        r"\left",
        r"\right",
        r"\,",
        r"\;",
        r"\:",
        r"\!",
        r"\quad",
        r"\qquad",
        r"\displaystyle",
        r"\textstyle",
        r"\mathrm",
        r"\mathbf",
        r"\mathit",
    ] {
        s = s.replace(noise, "");
    }

    // Replace LaTeX \frac{a}{b} and \sqrt[n]{a} / \sqrt{a} recursively.
    s = expand_latex_frac(&s);
    s = expand_latex_sqrt(&s);

    // Replace LaTeX named functions & symbols.
    for (from, to) in [
        (r"\arcsin", "arcsin"),
        (r"\arccos", "arccos"),
        (r"\arctan", "arctan"),
        (r"\sinh", "sinh"),
        (r"\cosh", "cosh"),
        (r"\tanh", "tanh"),
        (r"\sin", "sin"),
        (r"\cos", "cos"),
        (r"\tan", "tan"),
        (r"\cot", "cot"),
        (r"\sec", "sec"),
        (r"\csc", "csc"),
        (r"\ln", "ln"),
        (r"\log", "log"),
        (r"\exp", "exp"),
        (r"\abs", "abs"),
        (r"\pi", "pi"),
        (r"\theta", "theta"),
        (r"\cdot", "*"),
        (r"\times", "*"),
        (r"\div", "/"),
    ] {
        s = s.replace(from, to);
    }

    // Replace Unicode math operators and symbols.
    let mut out = String::with_capacity(s.len() + 8);
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        match ch {
            '−' | '–' | '—' => out.push('-'),
            '×' | '·' | '⋅' => out.push('*'),
            '÷' => out.push('/'),
            'π' => {
                out.push_str("pi");
            }
            'θ' => {
                out.push_str("theta");
            }
            '²' => out.push_str("^2"),
            '³' => out.push_str("^3"),
            '⁴' => out.push_str("^4"),
            '⁵' => out.push_str("^5"),
            '⁶' => out.push_str("^6"),
            '⁷' => out.push_str("^7"),
            '⁸' => out.push_str("^8"),
            '⁹' => out.push_str("^9"),
            '⁰' => out.push_str("^0"),
            '¹' => out.push_str("^1"),
            '{' => {
                // Simplify simple single-digit/single-letter exponent braces like `^{2}` -> `^2`.
                if out.ends_with('^')
                    && i + 2 < chars.len()
                    && chars[i + 1].is_ascii_alphanumeric()
                    && chars[i + 2] == '}'
                {
                    out.push(chars[i + 1]);
                    i += 3;
                    continue;
                }
                out.push('(');
            }
            '}' => out.push(')'),
            ',' if convert_decimal_comma => {
                let prev_digit = i > 0 && chars[i - 1].is_ascii_digit();
                let next_digit = i + 1 < chars.len() && chars[i + 1].is_ascii_digit();
                if prev_digit && next_digit {
                    out.push('.');
                } else {
                    out.push(',');
                }
            }
            _ => out.push(ch),
        }
        i += 1;
    }

    out
}

/// Converts LaTeX, Unicode operators, superscripts, and Vietnamese decimal commas into
/// canonical parser input while preserving implicit equations (`F(x, y) = G(x, y)`).
pub(crate) fn normalize_math_input(raw: &str, convert_decimal_comma: bool) -> String {
    let normalized = normalize_math_body(raw, convert_decimal_comma);
    if let Some(eq_idx) = find_top_level_delim(&normalized, '=') {
        let lhs = normalized[..eq_idx].trim();
        let rhs = normalized[eq_idx + 1..].trim();
        let has_second_eq = find_top_level_delim(rhs, '=').is_some();
        if !has_second_eq
            && (is_explicit_function_lhs(lhs) || is_polar_lhs(lhs))
            && (is_polar_lhs(lhs) || !normalized_str_uses_var_y(rhs))
        {
            return rhs.to_owned();
        }
    }
    normalized
}

/// Returns `true` if a normalized expression string references the variable `y`.
fn normalized_str_uses_var_y(normalized: &str) -> bool {
    let m = tr_for(Locale::Vi);
    let Ok(tokens) = tokenize(normalized, 0, m) else {
        return false;
    };
    tokens
        .iter()
        .any(|tok| matches!(&tok.kind, TokenKind::Ident(name) if name == "y"))
}

/// Returns `true` when `raw` represents an implicit equation rather than an explicit `y = f(x)`.
#[must_use]
pub(crate) fn is_implicit_curve_input(raw: &str) -> bool {
    let normalized = normalize_math_body(raw, true);
    if let Some(eq_idx) = find_top_level_delim(&normalized, '=') {
        let lhs = normalized[..eq_idx].trim();
        let rhs = normalized[eq_idx + 1..].trim();
        if is_explicit_function_lhs(lhs) && !normalized_str_uses_var_y(rhs) {
            return false;
        }
        return true;
    }
    normalized_str_uses_var_y(&normalized)
}

fn read_brace_group(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut idx = start;
    while idx < chars.len() && chars[idx].is_whitespace() {
        idx += 1;
    }
    if idx >= chars.len() {
        return None;
    }
    if chars[idx] == '{' {
        let mut depth = 0usize;
        let mut content = String::new();
        while idx < chars.len() {
            let c = chars[idx];
            if c == '{' {
                if depth > 0 {
                    content.push(c);
                }
                depth += 1;
            } else if c == '}' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((content, idx + 1));
                }
                content.push(c);
            } else {
                content.push(c);
            }
            idx += 1;
        }
        None
    } else {
        Some((chars[idx].to_string(), idx + 1))
    }
}

fn expand_latex_frac(input: &str) -> String {
    let mut current = input.to_owned();
    for _ in 0..12 {
        let Some(pos) = current.find(r"\frac") else {
            break;
        };
        let chars: Vec<char> = current[pos + 5..].chars().collect();
        let Some((num, next_idx)) = read_brace_group(&chars, 0) else {
            break;
        };
        let Some((den, end_idx)) = read_brace_group(&chars, next_idx) else {
            break;
        };
        let consumed_bytes: usize = chars[..end_idx].iter().map(|c| c.len_utf8()).sum();
        let replacement = format!("(({num})/({den}))");
        let mut rebuilt = String::with_capacity(current.len() + 8);
        rebuilt.push_str(&current[..pos]);
        rebuilt.push_str(&replacement);
        rebuilt.push_str(&current[pos + 5 + consumed_bytes..]);
        current = rebuilt;
    }
    current
}

fn expand_latex_sqrt(input: &str) -> String {
    let mut current = input.to_owned();
    for _ in 0..12 {
        let Some(pos) = current.find(r"\sqrt") else {
            break;
        };
        let chars: Vec<char> = current[pos + 5..].chars().collect();
        let mut idx = 0usize;
        while idx < chars.len() && chars[idx].is_whitespace() {
            idx += 1;
        }
        let mut root_degree: Option<String> = None;
        if idx < chars.len() && chars[idx] == '[' {
            idx += 1;
            let mut deg = String::new();
            while idx < chars.len() && chars[idx] != ']' {
                deg.push(chars[idx]);
                idx += 1;
            }
            if idx < chars.len() && chars[idx] == ']' {
                idx += 1;
                root_degree = Some(deg);
            }
        }
        let Some((body, end_idx)) = read_brace_group(&chars, idx) else {
            break;
        };
        let consumed_bytes: usize = chars[..end_idx].iter().map(|c| c.len_utf8()).sum();
        let replacement = match root_degree {
            Some(deg) => format!("(({body})^(1/({deg})))"),
            None => format!("sqrt({body})"),
        };
        let mut rebuilt = String::with_capacity(current.len() + 8);
        rebuilt.push_str(&current[..pos]);
        rebuilt.push_str(&replacement);
        rebuilt.push_str(&current[pos + 5 + consumed_bytes..]);
        current = rebuilt;
    }
    current
}

fn tokenize(input: &str, base_pos: usize, m: &'static Messages) -> Result<Vec<Token>, ParseError> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0usize;

    while i < chars.len() {
        let ch = chars[i];
        let pos = base_pos + i + 1;
        if ch.is_whitespace() {
            i += 1;
            continue;
        }

        if ch.is_ascii_digit()
            || (ch == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit())
        {
            let start = i;
            let mut has_dot = ch == '.';
            i += 1;
            while i < chars.len() {
                let c = chars[i];
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == '.' && !has_dot {
                    has_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            // Optional scientific notation: 1e-3, 2E4
            if i < chars.len() && matches!(chars[i], 'e' | 'E') {
                let save = i;
                i += 1;
                if i < chars.len() && matches!(chars[i], '+' | '-') {
                    i += 1;
                }
                let exp_start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if i == exp_start {
                    i = save;
                }
            }
            let num_str: String = chars[start..i].iter().collect();
            let value = num_str.parse::<f64>().map_err(|_| ParseError {
                position: pos,
                message: fmt(
                    &m.graph.err_invalid_number_fmt,
                    &[("token", &num_str), ("pos", &pos.to_string())],
                ),
            })?;
            tokens.push(Token {
                kind: TokenKind::Number(value),
                pos,
            });
            continue;
        }

        if ch.is_ascii_alphabetic() {
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_alphabetic()
                    || (chars[i].is_ascii_digit() && chars[start..i] == ['l', 'o', 'g']))
            {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            let lower = ident.to_ascii_lowercase();
            push_ident_tokens(&lower, pos, &mut tokens);
            continue;
        }

        let kind = match ch {
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '^' => TokenKind::Caret,
            '(' | '[' => TokenKind::LParen,
            ')' | ']' => TokenKind::RParen,
            '|' => TokenKind::Pipe,
            other => {
                let token = other.to_string();
                let pos_str = pos.to_string();
                return Err(ParseError {
                    position: pos,
                    message: fmt(
                        &m.graph.err_invalid_char_fmt,
                        &[("token", &token), ("pos", &pos_str)],
                    ),
                });
            }
        };
        tokens.push(Token { kind, pos });
        i += 1;
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        pos: base_pos + chars.len() + 1,
    });
    Ok(tokens)
}

fn is_param_letter(byte: u8) -> bool {
    byte.is_ascii_lowercase() && !matches!(byte, b'x' | b'y' | b't' | b'r' | b'e')
}

fn is_single_known_ident(ident: &str) -> bool {
    MathFn::from_name(ident).is_some()
        || matches!(
            ident,
            "x" | "y" | "t" | "theta" | "pi" | "e" | "tau" | "phi"
        )
        || (ident.len() == 1 && is_param_letter(ident.as_bytes()[0]))
}

/// Splits juxtaposed variable/constant runs such as `xy`, `yx`, `pix`, `ax`, `xsin` into
/// individual tokens for implicit multiplication while keeping unrecognized words intact for error
/// reporting.
fn push_ident_tokens(ident: &str, start_pos: usize, out: &mut Vec<Token>) {
    if is_single_known_ident(ident) {
        out.push(Token {
            kind: TokenKind::Ident(ident.to_owned()),
            pos: start_pos,
        });
        return;
    }

    let mut pieces: Vec<(&str, usize)> = Vec::new();
    let mut offset = 0usize;
    let bytes = ident.as_bytes();
    while offset < bytes.len() {
        let rest = &ident[offset..];
        if MathFn::from_name(rest).is_some() {
            pieces.push((rest, start_pos + offset));
            break;
        }
        if rest.starts_with("theta") {
            pieces.push(("theta", start_pos + offset));
            offset += 5;
        } else if rest.starts_with("tau") {
            pieces.push(("tau", start_pos + offset));
            offset += 3;
        } else if rest.starts_with("phi") {
            pieces.push(("phi", start_pos + offset));
            offset += 3;
        } else if rest.starts_with("pi") {
            pieces.push(("pi", start_pos + offset));
            offset += 2;
        } else if matches!(bytes[offset], b'x' | b'y' | b't') {
            pieces.push((&ident[offset..=offset], start_pos + offset));
            offset += 1;
        } else if offset == 0 && bytes.len() > 1 && is_param_letter(bytes[0]) {
            // Allow a single leading parameter letter before a known var/const/function
            // (e.g. `ax`, `ksin`), while keeping multi-letter typos (`foo`) intact.
            pieces.push((&ident[..1], start_pos));
            offset += 1;
        } else {
            // Not a clean implicit-multiplication run; keep intact so parser reports unknown ident.
            out.push(Token {
                kind: TokenKind::Ident(ident.to_owned()),
                pos: start_pos,
            });
            return;
        }
    }

    for (piece, pos) in pieces {
        out.push(Token {
            kind: TokenKind::Ident(piece.to_owned()),
            pos,
        });
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    m: &'static Messages,
}

impl Parser {
    const fn new(tokens: Vec<Token>, m: &'static Messages) -> Self {
        Self { tokens, pos: 0, m }
    }

    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .or_else(|| self.tokens.last())
            .unwrap_or(&Token {
                kind: TokenKind::Eof,
                pos: 1,
            })
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn parse_all(mut self) -> Result<Expr, ParseError> {
        if matches!(self.peek().kind, TokenKind::Eof) {
            return Err(ParseError {
                position: 1,
                message: self.m.graph.expr_placeholder.clone(),
            });
        }
        let expr = self.parse_add_sub()?;
        match &self.peek().kind {
            TokenKind::Eof => Ok(expr),
            TokenKind::RParen => {
                let p = self.peek().pos;
                Err(ParseError {
                    position: p,
                    message: fmt(
                        &self.m.graph.err_extra_paren_fmt,
                        &[("pos", &p.to_string())],
                    ),
                })
            }
            _ => {
                let p = self.peek().pos;
                Err(ParseError {
                    position: p,
                    message: fmt(&self.m.graph.err_syntax_fmt, &[("pos", &p.to_string())]),
                })
            }
        }
    }

    fn parse_add_sub(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_mul_div()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let rhs = self.parse_mul_div()?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn can_start_implicit_mul(&self) -> bool {
        matches!(
            self.peek().kind,
            TokenKind::Number(_) | TokenKind::Ident(_) | TokenKind::LParen
        )
    }

    fn parse_mul_div(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_signed()?;
        loop {
            match self.peek().kind {
                TokenKind::Star => {
                    self.advance();
                    let rhs = self.parse_signed()?;
                    lhs = Expr::Binary(BinOp::Mul, Box::new(lhs), Box::new(rhs));
                }
                TokenKind::Slash => {
                    self.advance();
                    let rhs = self.parse_signed()?;
                    lhs = Expr::Binary(BinOp::Div, Box::new(lhs), Box::new(rhs));
                }
                _ if self.can_start_implicit_mul() => {
                    let rhs = self.parse_power()?;
                    lhs = Expr::Binary(BinOp::Mul, Box::new(lhs), Box::new(rhs));
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_signed(&mut self) -> Result<Expr, ParseError> {
        match self.peek().kind {
            TokenKind::Plus => {
                self.advance();
                self.parse_signed()
            }
            TokenKind::Minus => {
                self.advance();
                let inner = self.parse_signed()?;
                Ok(Expr::Neg(Box::new(inner)))
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<Expr, ParseError> {
        let base = self.parse_atom()?;
        if matches!(self.peek().kind, TokenKind::Caret) {
            self.advance();
            let exp = self.parse_signed()?;
            Ok(Expr::Binary(BinOp::Pow, Box::new(base), Box::new(exp)))
        } else {
            Ok(base)
        }
    }

    /// Parses a bare argument to a function written without parentheses, e.g. `sin x`, `cos 2x`, `ln x^2`.
    fn parse_bare_fn_arg(&mut self) -> Result<Expr, ParseError> {
        if matches!(self.peek().kind, TokenKind::Minus) {
            self.advance();
            let inner = self.parse_bare_fn_arg()?;
            return Ok(Expr::Neg(Box::new(inner)));
        }
        if matches!(self.peek().kind, TokenKind::Plus) {
            self.advance();
            return self.parse_bare_fn_arg();
        }
        let first_is_num = matches!(self.peek().kind, TokenKind::Number(_));
        let mut arg = self.parse_power()?;
        // Support `cos 2x`, `sin 2pi`, `sin 3x^2` while leaving `sin x cos x` as `(sin x) * (cos x)`.
        if first_is_num && self.can_start_implicit_mul() {
            let rhs = self.parse_power()?;
            arg = Expr::Binary(BinOp::Mul, Box::new(arg), Box::new(rhs));
        }
        Ok(arg)
    }

    #[allow(clippy::too_many_lines)]
    fn parse_atom(&mut self) -> Result<Expr, ParseError> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Number(v) => {
                self.advance();
                Ok(Expr::Number(v))
            }
            TokenKind::LParen => {
                self.advance();
                if matches!(self.peek().kind, TokenKind::RParen) {
                    let p = self.peek().pos;
                    return Err(ParseError {
                        position: p,
                        message: fmt(
                            &self.m.graph.err_empty_paren_fmt,
                            &[("pos", &p.to_string())],
                        ),
                    });
                }
                let inner = self.parse_add_sub()?;
                if matches!(self.peek().kind, TokenKind::RParen) {
                    self.advance();
                    Ok(inner)
                } else {
                    let p = self.peek().pos;
                    Err(ParseError {
                        position: p,
                        message: fmt(
                            &self.m.graph.err_missing_paren_fmt,
                            &[("pos", &p.to_string())],
                        ),
                    })
                }
            }
            TokenKind::Pipe => {
                self.advance();
                let inner = self.parse_add_sub()?;
                if matches!(self.peek().kind, TokenKind::Pipe) {
                    self.advance();
                    Ok(Expr::Call(MathFn::Abs, Box::new(inner)))
                } else {
                    let p = self.peek().pos;
                    Err(ParseError {
                        position: p,
                        message: fmt(
                            &self.m.graph.err_missing_abs_fmt,
                            &[("pos", &p.to_string())],
                        ),
                    })
                }
            }
            TokenKind::Ident(ref name) => {
                let ident_pos = tok.pos;
                let name = name.clone();
                self.advance();
                if let Some(func) = MathFn::from_name(&name) {
                    // Support trig powers like `sin^2(x)` or `sin^2 x`.
                    let mut fn_power: Option<Expr> = None;
                    if matches!(self.peek().kind, TokenKind::Caret) {
                        self.advance();
                        fn_power = Some(self.parse_signed()?);
                    }
                    let arg = if matches!(self.peek().kind, TokenKind::LParen) {
                        self.advance();
                        if matches!(self.peek().kind, TokenKind::RParen) {
                            let p = self.peek().pos;
                            return Err(ParseError {
                                position: p,
                                message: fmt(
                                    &self.m.graph.err_missing_arg_fmt,
                                    &[("name", &name), ("pos", &p.to_string())],
                                ),
                            });
                        }
                        let inner = self.parse_add_sub()?;
                        if matches!(self.peek().kind, TokenKind::RParen) {
                            self.advance();
                            inner
                        } else {
                            let p = self.peek().pos;
                            return Err(ParseError {
                                position: p,
                                message: fmt(
                                    &self.m.graph.err_missing_paren_fmt,
                                    &[("pos", &p.to_string())],
                                ),
                            });
                        }
                    } else {
                        self.parse_bare_fn_arg()?
                    };
                    let call = Expr::Call(func, Box::new(arg));
                    if let Some(pow_expr) = fn_power {
                        return Ok(Expr::Binary(BinOp::Pow, Box::new(call), Box::new(pow_expr)));
                    }
                    return Ok(call);
                }
                match name.as_str() {
                    "x" => Ok(Expr::Var(VarKind::X)),
                    "y" => Ok(Expr::Var(VarKind::Y)),
                    "t" => Ok(Expr::Var(VarKind::T)),
                    "theta" => Ok(Expr::Var(VarKind::Theta)),
                    "pi" => Ok(Expr::Number(PI)),
                    "e" => Ok(Expr::Number(E)),
                    "tau" => Ok(Expr::Number(TAU)),
                    "phi" => Ok(Expr::Number(GOLDEN_PHI)),
                    _ if name.len() == 1 && is_param_letter(name.as_bytes()[0]) => {
                        Ok(Expr::Param(name))
                    }
                    _ => Err(ParseError {
                        position: ident_pos,
                        message: fmt(
                            &self.m.graph.err_unknown_ident_fmt,
                            &[("name", &name), ("pos", &ident_pos.to_string())],
                        ),
                    }),
                }
            }
            TokenKind::Eof => Err(ParseError {
                position: tok.pos,
                message: fmt(
                    &self.m.graph.err_incomplete_fmt,
                    &[("pos", &tok.pos.to_string())],
                ),
            }),
            _ => Err(ParseError {
                position: tok.pos,
                message: fmt(
                    &self.m.graph.err_invalid_op_fmt,
                    &[("pos", &tok.pos.to_string())],
                ),
            }),
        }
    }
}

/// Parses a scalar mathematical expression (function of `x`, `t`, or `theta`) in the given locale.
pub(crate) fn parse_expr_for(raw: &str, locale: Locale) -> Result<Expr, ParseError> {
    parse_expr_with(raw, tr_for(locale))
}

fn parse_normalized_expr(
    normalized: &str,
    base_pos: usize,
    m: &'static Messages,
) -> Result<Expr, ParseError> {
    let tokens = tokenize(normalized, base_pos, m)?;
    Parser::new(tokens, m).parse_all()
}

fn parse_expr_with(raw: &str, m: &'static Messages) -> Result<Expr, ParseError> {
    let (rhs, offset) = strip_explicit_or_polar_lhs(raw);
    let normalized = normalize_math_body(rhs, true);
    parse_normalized_expr(&normalized, offset, m)
}

/// Parses an expression in `GraphMode::Function`, auto-detecting explicit `y = f(x)` vs.
/// implicit `F(x, y) = G(x, y)` / `F(x, y) = 0`.
fn parse_function_or_implicit(raw: &str, m: &'static Messages) -> Result<ParsedCurve, ParseError> {
    let normalized = normalize_math_body(raw, true);
    if normalized.trim().is_empty() {
        return Err(ParseError {
            position: 1,
            message: m.graph.expr_placeholder.clone(),
        });
    }

    if let Some(eq_idx) = find_top_level_delim(&normalized, '=') {
        let lhs_str = normalized[..eq_idx].trim();
        let rhs_raw = &normalized[eq_idx + 1..];
        let rhs_str = rhs_raw.trim();
        let eq_char_pos = normalized[..eq_idx].chars().count() + 1;

        if let Some(extra_eq) = find_top_level_delim(rhs_raw, '=') {
            let extra_pos = eq_char_pos + rhs_raw[..extra_eq].chars().count() + 1;
            return Err(ParseError {
                position: extra_pos,
                message: fmt(
                    &m.graph.err_multiple_equals_fmt,
                    &[("pos", &extra_pos.to_string())],
                ),
            });
        }

        if lhs_str.is_empty() || rhs_str.is_empty() {
            return Err(ParseError {
                position: eq_char_pos,
                message: fmt(
                    &m.graph.err_implicit_empty_side_fmt,
                    &[("pos", &eq_char_pos.to_string())],
                ),
            });
        }

        let leading_ws = rhs_raw.len() - rhs_raw.trim_start().len();
        let rhs_offset = normalized[..(eq_idx + 1 + leading_ws).min(normalized.len())]
            .chars()
            .count();

        if is_explicit_function_lhs(lhs_str) {
            let rhs_expr = parse_normalized_expr(rhs_str, rhs_offset, m)?;
            if !rhs_expr.contains_var(VarKind::Y) {
                return Ok(ParsedCurve::Explicit(rhs_expr));
            }
            // LHS was `y` / `f(x)` and RHS also references `y` -> implicit `y - rhs = 0`.
            let implicit_expr = Expr::Binary(
                BinOp::Sub,
                Box::new(Expr::Var(VarKind::Y)),
                Box::new(rhs_expr),
            );
            return Ok(ParsedCurve::Implicit(implicit_expr));
        }

        let lhs_expr = parse_normalized_expr(lhs_str, 0, m)?;
        let rhs_expr = parse_normalized_expr(rhs_str, rhs_offset, m)?;
        let implicit_expr = Expr::Binary(BinOp::Sub, Box::new(lhs_expr), Box::new(rhs_expr));
        return Ok(ParsedCurve::Implicit(implicit_expr));
    }

    let expr = parse_normalized_expr(&normalized, 0, m)?;
    if expr.contains_var(VarKind::Y) {
        Ok(ParsedCurve::Implicit(expr))
    } else {
        Ok(ParsedCurve::Explicit(expr))
    }
}

/// Parses a scalar mathematical expression (function of `x`, `t`, or `theta`) using [`Locale::Vi`].
#[allow(dead_code)]
pub(crate) fn parse_expr(raw: &str) -> Result<Expr, ParseError> {
    parse_expr_for(raw, Locale::Vi)
}

/// Splits a parametric expression such as `cos(t); sin(t)` or `(cos(t), sin(t))` into `(x_str, y_str)`.
fn split_parametric(raw: &str) -> Option<(String, String)> {
    let mut trimmed = raw.trim();
    if trimmed.starts_with('(') && trimmed.ends_with(')') && is_wrapped_pair(trimmed) {
        trimmed = &trimmed[1..trimmed.len() - 1];
    }
    if let Some(idx) = find_top_level_delim(trimmed, ';') {
        return Some((
            trimmed[..idx].trim().to_owned(),
            trimmed[idx + 1..].trim().to_owned(),
        ));
    }
    // Fall back to a top-level comma that is NOT a Vietnamese decimal comma (`0,5`).
    let chars: Vec<(usize, char)> = trimmed.char_indices().collect();
    let mut depth = 0i32;
    for (k, &(byte_idx, ch)) in chars.iter().enumerate() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                let prev_digit = k > 0 && chars[k - 1].1.is_ascii_digit();
                let next_digit = k + 1 < chars.len() && chars[k + 1].1.is_ascii_digit();
                if !(prev_digit && next_digit) {
                    return Some((
                        trimmed[..byte_idx].trim().to_owned(),
                        trimmed[byte_idx + 1..].trim().to_owned(),
                    ));
                }
            }
            _ => {}
        }
    }
    None
}

fn is_wrapped_pair(s: &str) -> bool {
    let mut depth = 0i32;
    let total = s.chars().count();
    for (i, ch) in s.chars().enumerate() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 && i + 1 < total {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

fn find_top_level_delim(s: &str, delim: char) -> Option<usize> {
    let mut depth = 0i32;
    for (byte_idx, ch) in s.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            c if c == delim && depth == 0 => return Some(byte_idx),
            _ => {}
        }
    }
    None
}

/// Parses a list of discrete points such as `(1, 2); (3, 4)` or `(1,5; -2,5); (0; 1)`.
fn parse_points_list(raw: &str, m: &'static Messages) -> Result<Vec<(f64, f64)>, ParseError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ParseError {
            position: 1,
            message: m.graph.err_no_points.clone(),
        });
    }

    // Extract parenthesized tuples `(a, b)` or `(a; b)` if present.
    let mut points = Vec::new();
    let chars: Vec<(usize, char)> = trimmed.char_indices().collect();
    let mut i = 0usize;
    let mut found_parens = false;

    while i < chars.len() {
        if chars[i].1 == '(' {
            found_parens = true;
            let open_pos = i + 1;
            let start_byte = chars[i].0 + 1;
            let mut depth = 1i32;
            i += 1;
            while i < chars.len() && depth > 0 {
                match chars[i].1 {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                if depth > 0 {
                    i += 1;
                }
            }
            if depth != 0 {
                let err_pos = chars.len() + 1;
                return Err(ParseError {
                    position: err_pos,
                    message: fmt(
                        &m.graph.err_points_paren_fmt,
                        &[("pos", &err_pos.to_string())],
                    ),
                });
            }
            let end_byte = chars[i].0;
            let inner = &trimmed[start_byte..end_byte];
            let pair = parse_single_point(inner, open_pos, m)?;
            points.push(pair);
        }
        i += 1;
    }

    if !found_parens {
        for part in trimmed.split([';', '\n']) {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            points.push(parse_single_point(p, 1, m)?);
        }
    }

    if points.is_empty() {
        return Err(ParseError {
            position: 1,
            message: m.graph.err_no_points.clone(),
        });
    }
    Ok(points)
}

fn parse_single_point(
    inner: &str,
    pos: usize,
    m: &'static Messages,
) -> Result<(f64, f64), ParseError> {
    let (xs, ys) = split_parametric(inner).ok_or_else(|| ParseError {
        position: pos,
        message: fmt(
            &m.graph.err_point_coords_fmt,
            &[("inner", inner), ("pos", &pos.to_string())],
        ),
    })?;
    let x = eval_constant_expr(&xs, pos, m)?;
    let y = eval_constant_expr(&ys, pos, m)?;
    Ok((x, y))
}

fn eval_constant_expr(raw: &str, pos: usize, m: &'static Messages) -> Result<f64, ParseError> {
    let expr = parse_expr_with(raw, m)?;
    let val = expr.eval_constant_only();
    if val.is_finite() {
        Ok(val)
    } else {
        Err(ParseError {
            position: pos,
            message: fmt(
                &m.graph.err_invalid_value_fmt,
                &[("raw", raw), ("pos", &pos.to_string())],
            ),
        })
    }
}

/// Parses a curve expression according to the active [`GraphMode`] and [`Locale`].
#[allow(dead_code)]
pub(crate) fn parse_curve_for(
    mode: GraphMode,
    raw: &str,
    locale: Locale,
) -> Result<ParsedCurve, ParseError> {
    parse_curve_with(mode, raw, tr_for(locale))
}

fn parse_curve_with(
    mode: GraphMode,
    raw: &str,
    m: &'static Messages,
) -> Result<ParsedCurve, ParseError> {
    match mode {
        GraphMode::Function => parse_function_or_implicit(raw, m),
        GraphMode::Polar => Ok(ParsedCurve::Polar(parse_expr_with(raw, m)?)),
        GraphMode::Parametric => {
            let Some((xs, ys)) = split_parametric(raw) else {
                return Err(ParseError {
                    position: 1,
                    message: m.graph.err_parametric_format.clone(),
                });
            };
            let x_expr = parse_expr_with(&xs, m)?;
            let y_expr = parse_expr_with(&ys, m)?;
            Ok(ParsedCurve::Parametric(x_expr, y_expr))
        }
        GraphMode::Points => Ok(ParsedCurve::Points(parse_points_list(raw, m)?)),
    }
}

/// Parses a curve expression according to the active [`GraphMode`] using [`Locale::Vi`].
#[allow(dead_code)]
pub(crate) fn parse_curve(mode: GraphMode, raw: &str) -> Result<ParsedCurve, ParseError> {
    parse_curve_for(mode, raw, Locale::Vi)
}

/// Parses a single numeric domain bound (supports Vietnamese decimal comma and `pi`).
pub(crate) fn parse_domain_bound(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let expr = parse_expr_with(trimmed, tr_for(Locale::Vi)).ok()?;
    let val = expr.eval_constant_only();
    val.is_finite().then_some(val)
}

/// Validates `x_min < x_max` and `y_min < y_max` (Artboard 33C) in the given [`Locale`].
#[must_use]
pub(crate) fn validate_domain_for(state: &GraphState, locale: Locale) -> DomainCheck {
    validate_domain_with(state, tr_for(locale))
}

fn validate_domain_with(state: &GraphState, m: &'static Messages) -> DomainCheck {
    let x_min = parse_domain_bound(&state.x_min);
    let x_max = parse_domain_bound(&state.x_max);
    let y_min = parse_domain_bound(&state.y_min);
    let y_max = parse_domain_bound(&state.y_max);

    let x_error = match (x_min, x_max) {
        (Some(lo), Some(hi)) if lo < hi => None,
        _ => Some(m.graph.err_domain_x.clone()),
    };
    let y_error = match (y_min, y_max) {
        (Some(lo), Some(hi)) if lo < hi => None,
        _ => Some(m.graph.err_domain_y.clone()),
    };

    let bounds = PlotBounds {
        x_min: match (x_min, x_max) {
            (Some(lo), Some(hi)) if lo < hi => lo,
            _ => DEFAULT_FALLBACK_DOMAIN.x_min,
        },
        x_max: match (x_min, x_max) {
            (Some(lo), Some(hi)) if lo < hi => hi,
            _ => DEFAULT_FALLBACK_DOMAIN.x_max,
        },
        y_min: match (y_min, y_max) {
            (Some(lo), Some(hi)) if lo < hi => lo,
            _ => DEFAULT_FALLBACK_DOMAIN.y_min,
        },
        y_max: match (y_min, y_max) {
            (Some(lo), Some(hi)) if lo < hi => hi,
            _ => DEFAULT_FALLBACK_DOMAIN.y_max,
        },
    };

    DomainCheck {
        bounds,
        x_error,
        y_error,
    }
}

/// Validates `x_min < x_max` and `y_min < y_max` (Artboard 33C) using [`Locale::Vi`].
#[allow(dead_code)]
#[must_use]
pub(crate) fn validate_domain(state: &GraphState) -> DomainCheck {
    validate_domain_for(state, Locale::Vi)
}

/// Collects free single-letter parameters referenced by visible curves in `state`.
#[must_use]
pub(crate) fn detect_curve_parameters(state: &GraphState, locale: Locale) -> Vec<String> {
    let m = tr_for(locale);
    let mut names = Vec::new();
    for curve in &state.curves {
        if !curve.visible {
            continue;
        }
        if let Ok(parsed) = parse_curve_with(state.mode, &curve.expr, m) {
            match &parsed {
                ParsedCurve::Explicit(e) | ParsedCurve::Implicit(e) | ParsedCurve::Polar(e) => {
                    e.collect_params(&mut names)
                }
                ParsedCurve::Parametric(ex, ey) => {
                    ex.collect_params(&mut names);
                    ey.collect_params(&mut names);
                }
                ParsedCurve::Points(_) => {}
            }
        }
    }
    names
}

/// Samples all curves, detects discontinuities/asymptotes, finds pairwise intersections,
/// and evaluates y-range overflow (Artboards 04, 21, 33, 35) in the given [`Locale`].
#[must_use]
pub(crate) fn analyze_graph_for(state: &GraphState, locale: Locale) -> GraphAnalysis {
    let m = tr_for(locale);
    let domain = validate_domain_with(state, m);
    let bounds = domain.bounds;
    let param_values: HashMap<String, f64> = state
        .parameters
        .iter()
        .map(|p| (p.name.clone(), p.value))
        .collect();

    let mut visible_slot = 0usize;
    let mut curves = Vec::with_capacity(state.curves.len());

    for (idx, curve) in state.curves.iter().enumerate() {
        let color_slot = if curve.visible {
            let slot = visible_slot.min(MAX_VISIBLE_CURVES.saturating_sub(1));
            visible_slot += 1;
            Some(slot)
        } else {
            None
        };

        match parse_curve_with(state.mode, &curve.expr, m) {
            Ok(parsed) => {
                let geom = if curve.visible {
                    sample_parsed_curve(&parsed, bounds, &param_values, m)
                } else {
                    SampledGeometry {
                        segments: Vec::new(),
                        points: Vec::new(),
                        asymptotes: Vec::new(),
                        discontinuity_note: None,
                    }
                };
                curves.push(SampledCurve {
                    curve_idx: idx,
                    color_slot,
                    segments: geom.segments,
                    points: geom.points,
                    asymptotes: geom.asymptotes,
                    discontinuity_note: geom.discontinuity_note,
                    error: None,
                    parsed: Some(parsed),
                });
            }
            Err(err) => {
                curves.push(SampledCurve {
                    curve_idx: idx,
                    color_slot,
                    segments: Vec::new(),
                    points: Vec::new(),
                    asymptotes: Vec::new(),
                    discontinuity_note: None,
                    error: Some(err),
                    parsed: None,
                });
            }
        }
    }

    let intersections = if state.mode == GraphMode::Function && state.show_intersections {
        find_intersections(&curves, bounds, &param_values)
    } else {
        Vec::new()
    };

    let y_overflow = detect_y_overflow(state, &curves, bounds, &param_values, m);
    let suggested_y = compute_auto_fit_y(&curves, bounds);

    GraphAnalysis {
        domain,
        curves,
        intersections,
        y_overflow,
        suggested_y,
        visible_count: visible_slot,
        param_values,
    }
}

/// Samples all curves and evaluates plot diagnostics using [`Locale::Vi`].
#[allow(dead_code)]
#[must_use]
pub(crate) fn analyze_graph(state: &GraphState) -> GraphAnalysis {
    analyze_graph_for(state, Locale::Vi)
}

struct SampledGeometry {
    segments: Vec<Vec<(f64, f64)>>,
    points: Vec<(f64, f64)>,
    asymptotes: Vec<f64>,
    discontinuity_note: Option<String>,
}

fn sample_parsed_curve(
    parsed: &ParsedCurve,
    bounds: PlotBounds,
    params: &HashMap<String, f64>,
    m: &'static Messages,
) -> SampledGeometry {
    match parsed {
        ParsedCurve::Explicit(expr) => {
            let (segments, asymptotes) = sample_function_curve(expr, bounds, params);
            let discontinuity_note = build_discontinuity_note(expr, &asymptotes, m);
            SampledGeometry {
                segments,
                points: Vec::new(),
                asymptotes,
                discontinuity_note,
            }
        }
        ParsedCurve::Implicit(expr) => SampledGeometry {
            segments: sample_implicit_curve(expr, bounds, params),
            points: Vec::new(),
            asymptotes: Vec::new(),
            discontinuity_note: None,
        },
        ParsedCurve::Parametric(x_expr, y_expr) => SampledGeometry {
            segments: sample_parametric_curve(x_expr, y_expr, bounds, params),
            points: Vec::new(),
            asymptotes: Vec::new(),
            discontinuity_note: None,
        },
        ParsedCurve::Polar(r_expr) => SampledGeometry {
            segments: sample_polar_curve(r_expr, bounds, params),
            points: Vec::new(),
            asymptotes: Vec::new(),
            discontinuity_note: None,
        },
        ParsedCurve::Points(points) => SampledGeometry {
            segments: Vec::new(),
            points: points.clone(),
            asymptotes: Vec::new(),
            discontinuity_note: None,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum EdgeKey {
    Horizontal(usize, usize),
    Vertical(usize, usize),
}

struct ImplicitCellSegment {
    key_a: EdgeKey,
    pt_a: (f64, f64),
    key_b: EdgeKey,
    pt_b: (f64, f64),
}

/// Extracts zero-level contours of `F(x, y) = 0` over `bounds` using Marching Squares
/// with saddle disambiguation, bisection edge refinement, pole rejection, and topological
/// polyline chaining.
#[allow(clippy::too_many_lines)]
fn sample_implicit_curve(
    expr: &Expr,
    bounds: PlotBounds,
    params: &HashMap<String, f64>,
) -> Vec<Vec<(f64, f64)>> {
    let cols = IMPLICIT_GRID_COLS;
    let rows = IMPLICIT_GRID_ROWS;
    let stride = cols + 1;
    let x_span = bounds.x_span();
    let y_span = bounds.y_span();
    #[allow(clippy::cast_precision_loss)]
    let dx = x_span / cols as f64;
    #[allow(clippy::cast_precision_loss)]
    let dy = y_span / rows as f64;

    let mut xs = Vec::with_capacity(cols + 1);
    for col in 0..=cols {
        #[allow(clippy::cast_precision_loss)]
        xs.push(bounds.x_min + dx * col as f64);
    }
    let mut ys = Vec::with_capacity(rows + 1);
    for row in 0..=rows {
        #[allow(clippy::cast_precision_loss)]
        ys.push(bounds.y_min + dy * row as f64);
    }

    let mut values = Vec::with_capacity((cols + 1) * (rows + 1));
    for &y in &ys {
        for &x in &xs {
            values.push(expr.eval_xy_with_params(x, y, params));
        }
    }

    let mut edge_cache: HashMap<EdgeKey, Option<(f64, f64)>> = HashMap::new();
    let mut raw_segments: Vec<ImplicitCellSegment> = Vec::new();

    for row in 0..rows {
        let row0 = row * stride;
        let row1 = (row + 1) * stride;
        let y0 = ys[row];
        let y1 = ys[row + 1];

        for col in 0..cols {
            let v00 = values[row0 + col];
            let v10 = values[row0 + col + 1];
            let v11 = values[row1 + col + 1];
            let v01 = values[row1 + col];

            if !v00.is_finite() || !v10.is_finite() || !v11.is_finite() || !v01.is_finite() {
                continue;
            }

            let mut mask = 0u8;
            if v00 >= 0.0 {
                mask |= 1;
            }
            if v10 >= 0.0 {
                mask |= 2;
            }
            if v11 >= 0.0 {
                mask |= 4;
            }
            if v01 >= 0.0 {
                mask |= 8;
            }
            if mask == 0 || mask == 15 {
                continue;
            }

            let x0 = xs[col];
            let x1 = xs[col + 1];

            let mut edge_pairs = [(0u8, 0u8); 2];
            let pair_count: usize = match mask {
                1 => {
                    edge_pairs[0] = (3, 0);
                    1
                }
                2 => {
                    edge_pairs[0] = (0, 1);
                    1
                }
                3 => {
                    edge_pairs[0] = (3, 1);
                    1
                }
                4 => {
                    edge_pairs[0] = (1, 2);
                    1
                }
                5 => {
                    let vc = expr.eval_xy_with_params(
                        f64::midpoint(x0, x1),
                        f64::midpoint(y0, y1),
                        params,
                    );
                    if !vc.is_finite() {
                        continue;
                    }
                    if vc >= 0.0 {
                        edge_pairs[0] = (0, 1);
                        edge_pairs[1] = (2, 3);
                    } else {
                        edge_pairs[0] = (3, 0);
                        edge_pairs[1] = (1, 2);
                    }
                    2
                }
                6 => {
                    edge_pairs[0] = (0, 2);
                    1
                }
                7 => {
                    edge_pairs[0] = (3, 2);
                    1
                }
                8 => {
                    edge_pairs[0] = (2, 3);
                    1
                }
                9 => {
                    edge_pairs[0] = (2, 0);
                    1
                }
                10 => {
                    let vc = expr.eval_xy_with_params(
                        f64::midpoint(x0, x1),
                        f64::midpoint(y0, y1),
                        params,
                    );
                    if !vc.is_finite() {
                        continue;
                    }
                    if vc >= 0.0 {
                        edge_pairs[0] = (3, 0);
                        edge_pairs[1] = (1, 2);
                    } else {
                        edge_pairs[0] = (0, 1);
                        edge_pairs[1] = (2, 3);
                    }
                    2
                }
                11 => {
                    edge_pairs[0] = (2, 1);
                    1
                }
                12 => {
                    edge_pairs[0] = (1, 3);
                    1
                }
                13 => {
                    edge_pairs[0] = (1, 0);
                    1
                }
                14 => {
                    edge_pairs[0] = (0, 3);
                    1
                }
                _ => 0,
            };

            let corners = [(x0, y0, v00), (x1, y0, v10), (x1, y1, v11), (x0, y1, v01)];

            for &(ea, eb) in &edge_pairs[..pair_count] {
                let Some((key_a, pt_a)) =
                    resolve_cell_edge(expr, params, col, row, ea, &corners, &mut edge_cache)
                else {
                    continue;
                };
                let Some((key_b, pt_b)) =
                    resolve_cell_edge(expr, params, col, row, eb, &corners, &mut edge_cache)
                else {
                    continue;
                };
                if key_a != key_b {
                    raw_segments.push(ImplicitCellSegment {
                        key_a,
                        pt_a,
                        key_b,
                        pt_b,
                    });
                }
            }
        }
    }

    chain_implicit_segments(&raw_segments)
}

#[allow(clippy::too_many_arguments)]
fn resolve_cell_edge(
    expr: &Expr,
    params: &HashMap<String, f64>,
    col: usize,
    row: usize,
    edge: u8,
    corners: &[(f64, f64, f64); 4],
    cache: &mut HashMap<EdgeKey, Option<(f64, f64)>>,
) -> Option<(EdgeKey, (f64, f64))> {
    let (key, c0, c1) = match edge {
        0 => (EdgeKey::Horizontal(col, row), corners[0], corners[1]),
        1 => (EdgeKey::Vertical(col + 1, row), corners[1], corners[2]),
        2 => (EdgeKey::Horizontal(col, row + 1), corners[2], corners[3]),
        _ => (EdgeKey::Vertical(col, row), corners[3], corners[0]),
    };

    let pt = *cache.entry(key).or_insert_with(|| {
        refine_implicit_edge(expr, params, (c0.0, c0.1), c0.2, (c1.0, c1.1), c1.2)
    });
    pt.map(|p| (key, p))
}

/// Refines a zero crossing along a cell edge using bisection + secant interpolation while
/// rejecting discontinuous poles where `|F|` diverges instead of converging to zero.
fn refine_implicit_edge(
    expr: &Expr,
    params: &HashMap<String, f64>,
    p0: (f64, f64),
    v0: f64,
    p1: (f64, f64),
    v1: f64,
) -> Option<(f64, f64)> {
    if v0 == 0.0 {
        return Some(p0);
    }
    if v1 == 0.0 {
        return Some(p1);
    }
    let initial_scale = v0.abs().max(v1.abs());
    let (mut ax, mut ay, mut va) = (p0.0, p0.1, v0);
    let (mut bx, mut by, mut vb) = (p1.0, p1.1, v1);

    for _ in 0..IMPLICIT_BISECT_ITERS {
        let mx = f64::midpoint(ax, bx);
        let my = f64::midpoint(ay, by);
        let vm = expr.eval_xy_with_params(mx, my, params);
        if !vm.is_finite() {
            return None;
        }
        if vm == 0.0 {
            return Some((mx, my));
        }
        if (va > 0.0) == (vm > 0.0) {
            ax = mx;
            ay = my;
            va = vm;
        } else {
            bx = mx;
            by = my;
            vb = vm;
        }
    }

    let denom = va - vb;
    let t = if denom.abs() > 1e-18 {
        (va / denom).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let rx = ax + (bx - ax) * t;
    let ry = ay + (by - ay) * t;
    let vr = expr.eval_xy_with_params(rx, ry, params);
    if !vr.is_finite() {
        return None;
    }

    // Reject discontinuous sign flips across poles (e.g. `y - 1/x = 0` at `x = 0`).
    if initial_scale > 1.0 && va.abs().min(vb.abs()) > initial_scale * 1.5 {
        return None;
    }
    if initial_scale > 2.0 && vr.abs() > initial_scale * 0.85 {
        return None;
    }

    Some((rx, ry))
}

fn chain_implicit_segments(raw_segments: &[ImplicitCellSegment]) -> Vec<Vec<(f64, f64)>> {
    if raw_segments.is_empty() {
        return Vec::new();
    }

    let mut adj: HashMap<EdgeKey, Vec<usize>> = HashMap::with_capacity(raw_segments.len() * 2);
    for (idx, seg) in raw_segments.iter().enumerate() {
        adj.entry(seg.key_a).or_default().push(idx);
        adj.entry(seg.key_b).or_default().push(idx);
    }

    let mut used = vec![false; raw_segments.len()];
    let mut polylines: Vec<Vec<(f64, f64)>> = Vec::new();

    for start_idx in 0..raw_segments.len() {
        if used[start_idx] {
            continue;
        }
        used[start_idx] = true;
        let first = &raw_segments[start_idx];
        let mut chain: VecDeque<(f64, f64)> = VecDeque::with_capacity(16);
        chain.push_back(first.pt_a);
        chain.push_back(first.pt_b);
        let mut front_key = first.key_a;
        let mut back_key = first.key_b;

        // Extend forward from back_key.
        while let Some(next_idx) = adj
            .get(&back_key)
            .and_then(|list| list.iter().copied().find(|&i| !used[i]))
        {
            used[next_idx] = true;
            let seg = &raw_segments[next_idx];
            if seg.key_a == back_key {
                chain.push_back(seg.pt_b);
                back_key = seg.key_b;
            } else {
                chain.push_back(seg.pt_a);
                back_key = seg.key_a;
            }
            if back_key == front_key {
                break;
            }
        }

        // Extend backward from front_key if not already a closed loop.
        if back_key != front_key {
            while let Some(next_idx) = adj
                .get(&front_key)
                .and_then(|list| list.iter().copied().find(|&i| !used[i]))
            {
                used[next_idx] = true;
                let seg = &raw_segments[next_idx];
                if seg.key_a == front_key {
                    chain.push_front(seg.pt_b);
                    front_key = seg.key_b;
                } else {
                    chain.push_front(seg.pt_a);
                    front_key = seg.key_a;
                }
                if front_key == back_key {
                    break;
                }
            }
        }

        if chain.len() >= 2 {
            polylines.push(chain.into_iter().collect());
        }
    }

    polylines
}

fn sample_function_curve(
    expr: &Expr,
    bounds: PlotBounds,
    params: &HashMap<String, f64>,
) -> (Vec<Vec<(f64, f64)>>, Vec<f64>) {
    let x_span = bounds.x_span();
    let y_span = bounds.y_span();
    let y_limit = y_span * 14.0 + 60.0;
    let jump_threshold = y_span * 1.4;

    let mut segments: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut current: Vec<(f64, f64)> = Vec::new();
    let mut raw_asymptotes: Vec<f64> = Vec::new();
    let mut prev: Option<(f64, f64)> = None;

    #[allow(clippy::cast_precision_loss)]
    let denom = FUNCTION_SAMPLES as f64;
    for step in 0..=FUNCTION_SAMPLES {
        #[allow(clippy::cast_precision_loss)]
        let x = bounds.x_min + x_span * (step as f64 / denom);
        let y = expr.eval_x_with_params(x, params);

        if !y.is_finite() || y.abs() > y_limit {
            if !current.is_empty() {
                if current.len() >= 2 {
                    segments.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
            }
            // Check whether this is a genuine vertical asymptote (blowup on either side)
            // rather than a domain boundary like `ln(x)` for `x <= 0`.
            let eps = x_span / (denom * 4.0);
            let left_y = expr.eval_x_with_params(x - eps, params);
            let right_y = expr.eval_x_with_params(x + eps, params);
            let has_large_neighbor = (left_y.is_finite() && left_y.abs() > y_span * 1.2)
                || (right_y.is_finite() && right_y.abs() > y_span * 1.2);
            if has_large_neighbor && x > bounds.x_min + eps && x < bounds.x_max - eps {
                raw_asymptotes.push(x);
            }
            prev = None;
            continue;
        }

        if let Some((px, py)) = prev {
            let dy = (y - py).abs();
            let sign_flip = (py > 0.0 && y < 0.0) || (py < 0.0 && y > 0.0);
            let is_pole = if sign_flip && dy > jump_threshold {
                let mid = f64::midpoint(px, x);
                let my = expr.eval_x_with_params(mid, params);
                !my.is_finite() || my.abs() > py.abs().max(y.abs()) * 0.85 || dy > y_span * 2.5
            } else if dy > y_span * 3.0 {
                let mid = f64::midpoint(px, x);
                let my = expr.eval_x_with_params(mid, params);
                !my.is_finite() || my.abs() > py.abs().max(y.abs()) * 1.2
            } else {
                false
            };

            if is_pole {
                let pole_x = refine_pole(expr, params, px, x);
                if pole_x > bounds.x_min && pole_x < bounds.x_max {
                    raw_asymptotes.push(pole_x);
                }
                if current.len() >= 2 {
                    segments.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
            }
        }

        current.push((x, y));
        prev = Some((x, y));
    }

    if current.len() >= 2 {
        segments.push(current);
    }

    // A value leaving the view is not a pole: `x^3` passes `y_limit` near the edges of a short
    // `y` range. Keep only points where `|f|` really blows up.
    let step = x_span / denom;
    for x in &mut raw_asymptotes {
        *x = exact_pole(expr, params, *x, step * 1.5);
    }
    raw_asymptotes.retain(|&x| is_vertical_asymptote(expr, params, x, step * 1.5));
    let asymptotes = deduplicate_sorted(raw_asymptotes, x_span * 0.015);
    (segments, asymptotes)
}

/// Whether `f` is unbounded near `x`: infinite inside `[x - reach, x + reach]`, or at least ten
/// times larger there than at the finite ends of that window.
fn is_vertical_asymptote(expr: &Expr, params: &HashMap<String, f64>, x: f64, reach: f64) -> bool {
    const SUBDIV: usize = 400;
    let edge = [x - reach, x + reach]
        .iter()
        .map(|&e| expr.eval_x_with_params(e, params).abs())
        .filter(|v| v.is_finite())
        .fold(0.0_f64, f64::max);
    let mut peak = 0.0_f64;
    for i in 0..=SUBDIV {
        #[allow(clippy::cast_precision_loss)]
        let t = x - reach + 2.0 * reach * (i as f64 / SUBDIV as f64);
        let v = expr.eval_x_with_params(t, params);
        if v.is_infinite() {
            return true;
        }
        if v.is_finite() {
            peak = peak.max(v.abs());
        }
    }
    peak > 10.0 * edge.max(1.0)
}

/// The pole near sample position `x`: refined inside `[x - reach, x + reach]`, then moved onto
/// a simple value (`2`, `−1/2`, `π/2`) when `f` is really undefined there, so the asymptote is
/// drawn and labelled at `x = 2`, not at the sample `2,01`.
fn exact_pole(expr: &Expr, params: &HashMap<String, f64>, x: f64, reach: f64) -> f64 {
    let refined = refine_pole(expr, params, x - reach, x + reach);
    let blows_up = |c: f64| {
        let v = expr.eval_x_with_params(c, params);
        !v.is_finite() || v.abs() > 1e8
    };
    for den in 1..=12_i32 {
        let d = f64::from(den);
        for unit in [1.0, std::f64::consts::PI] {
            let c = (refined / unit * d).round() / d * unit;
            if (c - refined).abs() <= reach && blows_up(c) {
                return c;
            }
        }
    }
    refined
}

fn refine_pole(expr: &Expr, params: &HashMap<String, f64>, mut lo: f64, mut hi: f64) -> f64 {
    let mut y_lo = expr.eval_x_with_params(lo, params);
    let mut y_hi = expr.eval_x_with_params(hi, params);
    for _ in 0..POLE_REFINE_ITERS {
        let mid = f64::midpoint(lo, hi);
        let y_mid = expr.eval_x_with_params(mid, params);
        if !y_mid.is_finite() {
            return mid;
        }
        if y_lo.is_finite() && y_hi.is_finite() && y_lo.signum() != y_hi.signum() {
            if y_mid.signum() == y_lo.signum() {
                lo = mid;
                y_lo = y_mid;
            } else {
                hi = mid;
                y_hi = y_mid;
            }
        } else {
            let q1 = f64::midpoint(lo, mid);
            let q3 = f64::midpoint(mid, hi);
            let v1 = expr.eval_x_with_params(q1, params).abs();
            let v3 = expr.eval_x_with_params(q3, params).abs();
            if v1.is_nan() || v1 >= v3 {
                hi = mid;
                y_hi = y_mid;
            } else {
                lo = mid;
                y_lo = y_mid;
            }
        }
    }
    let result = f64::midpoint(lo, hi);
    if result.abs() < 1e-4 { 0.0 } else { result }
}

fn deduplicate_sorted(mut values: Vec<f64>, min_gap: f64) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    let mut out: Vec<f64> = Vec::new();
    for v in values {
        let snapped = if v.abs() < 1e-3 { 0.0 } else { v };
        if out
            .last()
            .is_none_or(|&prev| (snapped - prev).abs() > min_gap)
        {
            out.push(snapped);
        }
    }
    out
}

fn build_discontinuity_note(
    expr: &Expr,
    asymptotes: &[f64],
    m: &'static Messages,
) -> Option<String> {
    if asymptotes.is_empty() {
        return None;
    }
    if expr.contains_tan_or_cot() && asymptotes.len() >= 2 {
        // Check if asymptotes align with π/2 + kπ (tan / sec).
        let is_half_pi = asymptotes.iter().all(|&x| {
            let k = (x - PI * 0.5) / PI;
            (k - k.round()).abs() < 0.08
        });
        if is_half_pi {
            return Some(m.graph.note_asymptotes_half_pi.clone());
        }
        return Some(m.graph.note_asymptotes_pi.clone());
    }
    if asymptotes.len() == 1 {
        let x0 = format_vi_compact(asymptotes[0]);
        return Some(fmt(&m.graph.note_pole_fmt, &[("x0", &x0)]));
    }
    let list = asymptotes
        .iter()
        .take(4)
        .map(|&v| format_vi_compact(v))
        .collect::<Vec<_>>()
        .join(", ");
    Some(fmt(&m.graph.note_asymptotes_list_fmt, &[("list", &list)]))
}

fn sample_parametric_curve(
    x_expr: &Expr,
    y_expr: &Expr,
    bounds: PlotBounds,
    params: &HashMap<String, f64>,
) -> Vec<Vec<(f64, f64)>> {
    let t_min = -TAU;
    let t_max = TAU;
    let limit = (bounds.x_span().max(bounds.y_span())) * 20.0 + 100.0;
    let mut segments: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut current: Vec<(f64, f64)> = Vec::new();
    #[allow(clippy::cast_precision_loss)]
    let denom = PARAMETRIC_SAMPLES as f64;

    for i in 0..=PARAMETRIC_SAMPLES {
        #[allow(clippy::cast_precision_loss)]
        let t = t_min + (t_max - t_min) * (i as f64 / denom);
        let x = x_expr.eval_with_params(t, 0.0, t, t, params);
        let y = y_expr.eval_with_params(t, 0.0, t, t, params);
        if !x.is_finite() || !y.is_finite() || x.abs() > limit || y.abs() > limit {
            if current.len() >= 2 {
                segments.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
            continue;
        }
        if let Some(&(px, py)) = current.last()
            && ((x - px).hypot(y - py) > bounds.x_span().max(bounds.y_span()) * 2.5)
        {
            if current.len() >= 2 {
                segments.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
        }
        current.push((x, y));
    }
    if current.len() >= 2 {
        segments.push(current);
    }
    segments
}

fn sample_polar_curve(
    r_expr: &Expr,
    bounds: PlotBounds,
    params: &HashMap<String, f64>,
) -> Vec<Vec<(f64, f64)>> {
    let limit = (bounds.x_span().max(bounds.y_span())) * 20.0 + 100.0;
    let mut segments: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut current: Vec<(f64, f64)> = Vec::new();
    #[allow(clippy::cast_precision_loss)]
    let denom = POLAR_SAMPLES as f64;

    for i in 0..=POLAR_SAMPLES {
        #[allow(clippy::cast_precision_loss)]
        let theta = TAU * (i as f64 / denom);
        let r = r_expr.eval_with_params(theta, 0.0, theta, theta, params);
        if !r.is_finite() || r.abs() > limit {
            if current.len() >= 2 {
                segments.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
            continue;
        }
        let x = r * theta.cos();
        let y = r * theta.sin();
        current.push((x, y));
    }
    if current.len() >= 2 {
        segments.push(current);
    }
    segments
}

fn find_intersections(
    curves: &[SampledCurve],
    bounds: PlotBounds,
    params: &HashMap<String, f64>,
) -> Vec<GraphIntersection> {
    let visible_fns: Vec<(usize, &Expr, &[f64])> = curves
        .iter()
        .filter_map(|c| {
            c.color_slot?;
            match c.parsed.as_ref() {
                Some(ParsedCurve::Explicit(expr)) => {
                    Some((c.curve_idx, expr, c.asymptotes.as_slice()))
                }
                _ => None,
            }
        })
        .collect();

    let mut found: Vec<GraphIntersection> = Vec::new();
    let x_span = bounds.x_span();
    let y_span = bounds.y_span();
    let dedup_x = x_span * 0.02;
    let dedup_y = y_span * 0.03;
    #[allow(clippy::cast_precision_loss)]
    let denom = FUNCTION_SAMPLES as f64;

    for a_i in 0..visible_fns.len() {
        for b_i in (a_i + 1)..visible_fns.len() {
            let (idx_a, expr_a, asym_a) = visible_fns[a_i];
            let (idx_b, expr_b, asym_b) = visible_fns[b_i];

            let mut prev_x = bounds.x_min;
            let mut prev_d = expr_a.eval_x_with_params(prev_x, params)
                - expr_b.eval_x_with_params(prev_x, params);

            for step in 1..=FUNCTION_SAMPLES {
                #[allow(clippy::cast_precision_loss)]
                let x = bounds.x_min + x_span * (step as f64 / denom);
                let d = expr_a.eval_x_with_params(x, params) - expr_b.eval_x_with_params(x, params);

                let near_asym = asym_a
                    .iter()
                    .chain(asym_b.iter())
                    .any(|&ax| ax >= prev_x - x_span * 0.01 && ax <= x + x_span * 0.01);

                if !near_asym && prev_d.is_finite() && d.is_finite() {
                    let bracketed = prev_d == 0.0
                        || d == 0.0
                        || (prev_d * d < 0.0 && (d - prev_d).abs() < y_span * 2.5);
                    if bracketed
                        && let Some((rx, ry)) =
                            refine_intersection(expr_a, expr_b, params, prev_x, x)
                        && ry >= bounds.y_min
                        && ry <= bounds.y_max
                    {
                        let dup = found
                            .iter()
                            .any(|p| (p.x - rx).abs() < dedup_x && (p.y - ry).abs() < dedup_y);
                        if !dup && found.len() < 12 {
                            found.push(GraphIntersection {
                                x: rx,
                                y: ry,
                                curve_a: idx_a,
                                curve_b: idx_b,
                                label: format_vi_coord(rx, ry),
                            });
                        }
                    }
                }
                prev_x = x;
                prev_d = d;
            }
        }
    }
    found
}

fn refine_intersection(
    expr_a: &Expr,
    expr_b: &Expr,
    params: &HashMap<String, f64>,
    mut lo: f64,
    mut hi: f64,
) -> Option<(f64, f64)> {
    let mut d_lo = expr_a.eval_x_with_params(lo, params) - expr_b.eval_x_with_params(lo, params);
    if !d_lo.is_finite() {
        return None;
    }
    if d_lo.abs() < 1e-9 {
        let y = expr_a.eval_x_with_params(lo, params);
        return y.is_finite().then_some((lo, y));
    }
    let d_hi = expr_a.eval_x_with_params(hi, params) - expr_b.eval_x_with_params(hi, params);
    if !d_hi.is_finite() {
        return None;
    }
    if d_hi.abs() < 1e-9 {
        let y = expr_a.eval_x_with_params(hi, params);
        return y.is_finite().then_some((hi, y));
    }

    for _ in 0..BISECTION_ITERS {
        let mid = f64::midpoint(lo, hi);
        let d_mid = expr_a.eval_x_with_params(mid, params) - expr_b.eval_x_with_params(mid, params);
        if !d_mid.is_finite() {
            return None;
        }
        if d_mid.abs() < 1e-9 {
            lo = mid;
            hi = mid;
            break;
        }
        if d_lo.signum() == d_mid.signum() {
            lo = mid;
            d_lo = d_mid;
        } else {
            hi = mid;
        }
    }

    let rx = f64::midpoint(lo, hi);
    let ya = expr_a.eval_x_with_params(rx, params);
    let yb = expr_b.eval_x_with_params(rx, params);
    if ya.is_finite() && yb.is_finite() && (ya - yb).abs() < 1e-2 {
        let clean_x = if rx.abs() < 1e-5 { 0.0 } else { rx };
        let avg_y = f64::midpoint(ya, yb);
        let clean_y = if avg_y.abs() < 1e-5 { 0.0 } else { avg_y };
        Some((clean_x, clean_y))
    } else {
        None
    }
}

fn detect_y_overflow(
    state: &GraphState,
    curves: &[SampledCurve],
    bounds: PlotBounds,
    params: &HashMap<String, f64>,
    m: &'static Messages,
) -> Option<OverflowInfo> {
    if state.mode != GraphMode::Function {
        return None;
    }
    let y_margin = bounds.y_span() * 0.12;

    // Prefer checking the selected curve first, then remaining visible smooth curves.
    let mut order: Vec<usize> = Vec::with_capacity(curves.len());
    if state.selected_idx < curves.len() {
        order.push(state.selected_idx);
    }
    for i in 0..curves.len() {
        if i != state.selected_idx {
            order.push(i);
        }
    }

    for idx in order {
        let sampled = &curves[idx];
        if sampled.color_slot.is_none() || !sampled.asymptotes.is_empty() {
            continue;
        }
        let Some(ParsedCurve::Explicit(expr)) = sampled.parsed.as_ref() else {
            continue;
        };
        let curve_expr = state.curves.get(idx).map_or("", |c| c.expr.as_str()).trim();

        let mut max_y = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut first_upper_cross: Option<f64> = None;
        let mut first_lower_cross: Option<f64> = None;

        for seg in &sampled.segments {
            for win in seg.windows(2) {
                let (x0, y0) = win[0];
                let (x1, y1) = win[1];
                max_y = max_y.max(y0).max(y1);
                min_y = min_y.min(y0).min(y1);

                if first_upper_cross.is_none() && y0 <= bounds.y_max && y1 > bounds.y_max {
                    first_upper_cross = Some(refine_threshold(expr, params, x0, x1, bounds.y_max));
                }
                if first_lower_cross.is_none() && y0 >= bounds.y_min && y1 < bounds.y_min {
                    first_lower_cross = Some(refine_threshold(expr, params, x0, x1, bounds.y_min));
                }
            }
        }

        if max_y > bounds.y_max + y_margin {
            let cross_x = first_upper_cross.unwrap_or(bounds.x_min);
            let bound_str = format_vi_compact(bounds.y_max);
            let x_str = format_vi_fixed(cross_x, 1);
            let subtitle = fmt(
                &m.graph.warn_overflow_upper_fmt,
                &[("expr", curve_expr), ("bound", &bound_str), ("x", &x_str)],
            );
            return Some(OverflowInfo {
                expr_display: curve_expr.to_owned(),
                bound_y: bounds.y_max,
                cross_x,
                is_upper: true,
                subtitle,
            });
        }

        if min_y < bounds.y_min - y_margin {
            let cross_x = first_lower_cross.unwrap_or(bounds.x_min);
            let bound_str = format_vi_compact(bounds.y_min);
            let x_str = format_vi_fixed(cross_x, 1);
            let subtitle = fmt(
                &m.graph.warn_overflow_lower_fmt,
                &[("expr", curve_expr), ("bound", &bound_str), ("x", &x_str)],
            );
            return Some(OverflowInfo {
                expr_display: curve_expr.to_owned(),
                bound_y: bounds.y_min,
                cross_x,
                is_upper: false,
                subtitle,
            });
        }
    }

    None
}

fn refine_threshold(
    expr: &Expr,
    params: &HashMap<String, f64>,
    mut lo: f64,
    mut hi: f64,
    target: f64,
) -> f64 {
    let mut f_lo = expr.eval_x_with_params(lo, params) - target;
    for _ in 0..20 {
        let mid = f64::midpoint(lo, hi);
        let f_mid = expr.eval_x_with_params(mid, params) - target;
        if !f_mid.is_finite() {
            break;
        }
        if f_lo.signum() == f_mid.signum() {
            lo = mid;
            f_lo = f_mid;
        } else {
            hi = mid;
        }
    }
    f64::midpoint(lo, hi)
}

/// Computes clean `y_min` / `y_max` bounds that frame all visible curves nicely.
#[must_use]
pub(crate) fn compute_auto_fit_y(curves: &[SampledCurve], current: PlotBounds) -> (f64, f64) {
    let mut ys: Vec<f64> = Vec::new();
    for c in curves {
        if c.color_slot.is_none() {
            continue;
        }
        let has_asym = !c.asymptotes.is_empty();
        for seg in &c.segments {
            for &(_, y) in seg {
                if y.is_finite() && (!has_asym || y.abs() <= 12.0) && y.abs() <= 1e5 {
                    ys.push(y);
                }
            }
        }
        for &(_, y) in &c.points {
            if y.is_finite() && y.abs() <= 1e5 {
                ys.push(y);
            }
        }
    }

    if ys.is_empty() {
        return (current.y_min, current.y_max);
    }

    ys.sort_by(f64::total_cmp);
    let lo = ys[0];
    let hi = ys[ys.len() - 1];
    let span = (hi - lo).max(2.0);
    let pad = span * 0.12;
    let raw_lo = lo - pad;
    let raw_hi = hi + pad;
    let step = nice_step(raw_hi - raw_lo, 6.0).clamp(0.5, 1.0);
    let snapped_lo = (raw_lo / step).floor() * step;
    let snapped_hi = (raw_hi / step).ceil() * step;
    if snapped_lo < snapped_hi {
        (snapped_lo, snapped_hi)
    } else {
        (current.y_min, current.y_max)
    }
}

/// Picks a clean grid/tick step for a numeric axis span.
#[must_use]
pub(crate) fn nice_step(span: f64, target_ticks: f64) -> f64 {
    if !span.is_finite() || span <= 0.0 {
        return 1.0;
    }
    let raw = span / target_ticks.max(2.0);
    let mag = 10.0_f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let nice = if norm <= 1.2 {
        1.0
    } else if norm <= 2.2 {
        2.0
    } else if norm <= 3.2 {
        2.5
    } else if norm <= 6.0 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

/// Generates clean tick positions within `[min, max]`.
#[must_use]
pub(crate) fn axis_ticks(min: f64, max: f64, target_ticks: f64) -> Vec<f64> {
    let step = nice_step(max - min, target_ticks);
    let mut ticks = Vec::new();
    let start_idx = (min / step).ceil();
    let end_idx = (max / step).floor();
    let mut idx = start_idx;
    let mut guard = 0usize;
    while idx <= end_idx + 1e-9 && guard < 64 {
        let v = idx * step;
        let clean = if v.abs() < step * 1e-4 { 0.0 } else { v };
        if clean >= min - 1e-9 && clean <= max + 1e-9 {
            ticks.push(clean);
        }
        idx += 1.0;
        guard += 1;
    }
    ticks
}

/// Formats a floating-point number using Unicode minus `−` and Vietnamese decimal comma `,`.
#[must_use]
pub(crate) fn format_vi_fixed(value: f64, decimals: usize) -> String {
    let clean = if value.abs() < 0.5 * 10.0_f64.powi(-i32::try_from(decimals).unwrap_or(2)) {
        0.0
    } else {
        value
    };
    let negative = clean < 0.0;
    let formatted = format!("{:.decimals$}", clean.abs());
    let with_comma = formatted.replace('.', ",");
    if negative {
        format!("−{with_comma}")
    } else {
        with_comma
    }
}

/// Formats a number compactly (no trailing zeros) with Unicode minus and Vietnamese decimal comma.
#[must_use]
pub(crate) fn format_vi_compact(value: f64) -> String {
    let clean = if value.abs() < 1e-6 { 0.0 } else { value };
    let negative = clean < 0.0;
    let abs = clean.abs();
    let raw = if (abs - abs.round()).abs() < 1e-6 {
        format!("{:.0}", abs.round())
    } else {
        let s = format!("{abs:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    let with_comma = raw.replace('.', ",");
    if negative {
        format!("−{with_comma}")
    } else {
        with_comma
    }
}

/// Formats an `(x, y)` coordinate pair in Vietnamese textbook notation: `(1,93; 0,93)`.
#[must_use]
pub(crate) fn format_vi_coord(x: f64, y: f64) -> String {
    format!("({}; {})", format_vi_fixed(x, 2), format_vi_fixed(y, 2))
}

/// Formats a curve expression neatly for math typography display in the function list.
#[must_use]
pub(crate) fn format_curve_display(curve: &GraphCurve, mode: GraphMode) -> String {
    let pretty = prettify_math_expr(&curve.expr);
    match mode {
        GraphMode::Function => {
            if curve.expr.contains('=') || is_implicit_curve_input(&curve.expr) {
                pretty
            } else {
                format!("{} = {pretty}", curve.label)
            }
        }
        GraphMode::Parametric => format!("({pretty})"),
        GraphMode::Polar => {
            if curve.expr.contains('=') {
                pretty
            } else {
                format!("r(θ) = {pretty}")
            }
        }
        GraphMode::Points => pretty,
    }
}

fn prettify_math_expr(expr: &str) -> String {
    expr.trim()
        .replace('-', "−")
        .replace('*', "·")
        .replace("^{2}", "²")
        .replace("^{3}", "³")
        .replace("^2", "²")
        .replace("^3", "³")
        .replace("theta", "θ")
        .replace("pi", "π")
        .replace(r"\sin", "sin")
        .replace(r"\cos", "cos")
        .replace(r"\tan", "tan")
        .replace(r"\ln", "ln")
        .replace(r"\pi", "π")
        .replace(r"\theta", "θ")
}

/// Returns the plot color for a curve slot (`0 -> c1`, `1 -> c2`, `2 -> c3`).
#[must_use]
#[allow(clippy::large_types_passed_by_value)]
pub(crate) const fn curve_color(design: Design, slot: Option<usize>) -> gpui_kit::Rgba {
    match slot {
        Some(0) => design.c1,
        Some(1) => design.c2,
        Some(_) => design.c3,
        None => design.text3,
    }
}

/// Generates a standalone `680x300` SVG document representing the current graph state
/// using [`Locale::Vi`] for metadata.
#[must_use]
#[allow(clippy::large_types_passed_by_value, dead_code)]
pub(crate) fn export_graph_svg(state: &GraphState, design: Design) -> String {
    export_graph_svg_for(state, design, Locale::Vi)
}

/// Generates a standalone `680x300` SVG document representing the current graph state
/// localized for `locale`.
#[must_use]
#[allow(clippy::large_types_passed_by_value, clippy::too_many_lines)]
pub(crate) fn export_graph_svg_for(state: &GraphState, design: Design, locale: Locale) -> String {
    const W: f64 = 680.0;
    const H: f64 = 300.0;
    const PAD_L: f64 = 36.0;
    const PAD_R: f64 = 16.0;
    const PAD_T: f64 = 14.0;
    const PAD_B: f64 = 24.0;
    let plot_w = W - PAD_L - PAD_R;
    let plot_h = H - PAD_T - PAD_B;

    let m = tr_for(locale);
    let analysis = analyze_graph_for(state, locale);
    let bounds = if state.equal_aspect {
        analysis.domain.bounds.with_equal_aspect(plot_w, plot_h)
    } else {
        analysis.domain.bounds
    };

    let map_x = |x: f64| PAD_L + ((x - bounds.x_min) / bounds.x_span()) * plot_w;
    let map_y = |y: f64| PAD_T + ((bounds.y_max - y) / bounds.y_span()) * plot_h;

    let bg_hex = rgba_to_hex(design.paper);
    let grid_hex = rgba_to_hex(design.grid);
    let axis_hex = rgba_to_hex(design.axis);
    let label_hex = rgba_to_hex(design.text3);
    let text2_hex = rgba_to_hex(design.text2);
    let warn_hex = rgba_to_hex(design.warn);

    let x_ticks = axis_ticks(bounds.x_min, bounds.x_max, 10.0);
    let y_ticks = axis_ticks(bounds.y_min, bounds.y_max, 6.0);

    let mut svg = String::with_capacity(4096);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 680 300" width="680" height="300" font-family="Segoe UI, system-ui, sans-serif">"#
    );
    let _ = writeln!(
        svg,
        r#"  <defs><clipPath id="graph-clip"><rect x="{PAD_L:.1}" y="{PAD_T:.1}" width="{plot_w:.1}" height="{plot_h:.1}" /></clipPath></defs>"#
    );
    let _ = writeln!(
        svg,
        r#"  <rect x="0" y="0" width="680" height="300" fill="{bg_hex}" />"#
    );

    // Gridlines.
    if state.show_grid {
        let _ = writeln!(svg, r#"  <g stroke="{grid_hex}" stroke-width="1">"#);
        for &tx in &x_ticks {
            let sx = map_x(tx);
            let _ = writeln!(
                svg,
                r#"    <line x1="{sx:.1}" y1="{PAD_T:.1}" x2="{sx:.1}" y2="{:.1}" />"#,
                PAD_T + plot_h
            );
        }
        for &ty in &y_ticks {
            let sy = map_y(ty);
            let _ = writeln!(
                svg,
                r#"    <line x1="{PAD_L:.1}" y1="{sy:.1}" x2="{:.1}" y2="{sy:.1}" />"#,
                PAD_L + plot_w
            );
        }
        let _ = writeln!(svg, "  </g>");
    }

    // Coordinate axes.
    let x_axis_y = if bounds.y_min <= 0.0 && bounds.y_max >= 0.0 {
        map_y(0.0)
    } else {
        PAD_T + plot_h
    };
    let y_axis_x = if bounds.x_min <= 0.0 && bounds.x_max >= 0.0 {
        map_x(0.0)
    } else {
        PAD_L
    };
    let _ = writeln!(svg, r#"  <g stroke="{axis_hex}" stroke-width="1.2">"#);
    if bounds.y_min <= 0.0 && bounds.y_max >= 0.0 {
        let _ = writeln!(
            svg,
            r#"    <line x1="{PAD_L:.1}" y1="{x_axis_y:.1}" x2="{:.1}" y2="{x_axis_y:.1}" />"#,
            PAD_L + plot_w
        );
    }
    if bounds.x_min <= 0.0 && bounds.x_max >= 0.0 {
        let _ = writeln!(
            svg,
            r#"    <line x1="{y_axis_x:.1}" y1="{PAD_T:.1}" x2="{y_axis_x:.1}" y2="{:.1}" />"#,
            PAD_T + plot_h
        );
    }
    let _ = writeln!(svg, "  </g>");

    // Clipped plot group: asymptotes + curves.
    let _ = writeln!(svg, r#"  <g clip-path="url(#graph-clip)">"#);

    for sampled in &analysis.curves {
        for &ax in &sampled.asymptotes {
            let sx = map_x(ax);
            let _ = writeln!(
                svg,
                r#"    <line x1="{sx:.1}" y1="{PAD_T:.1}" x2="{sx:.1}" y2="{:.1}" stroke="{warn_hex}" stroke-width="1.5" stroke-dasharray="5 4" />"#,
                PAD_T + plot_h
            );
        }
    }

    for sampled in &analysis.curves {
        if sampled.color_slot.is_none() {
            continue;
        }
        let curve = &state.curves[sampled.curve_idx];
        let color_hex = rgba_to_hex(curve_color(design, sampled.color_slot));
        let stroke_w = if sampled.curve_idx == state.selected_idx {
            3.0
        } else {
            2.2
        };
        let dash_attr = if curve.dashed {
            r#" stroke-dasharray="6 4""#
        } else {
            ""
        };

        if !sampled.segments.is_empty() {
            let mut d = String::new();
            for seg in &sampled.segments {
                for (i, &(x, y)) in seg.iter().enumerate() {
                    let sx = map_x(x);
                    let sy = map_y(y).clamp(PAD_T - 40.0, PAD_T + plot_h + 40.0);
                    let cmd = if i == 0 { 'M' } else { 'L' };
                    let _ = write!(d, "{cmd}{sx:.1} {sy:.1}");
                }
            }
            if !d.is_empty() {
                let _ = writeln!(
                    svg,
                    r#"    <path d="{d}" fill="none" stroke="{color_hex}" stroke-width="{stroke_w:.1}" stroke-linejoin="round" stroke-linecap="round"{dash_attr} />"#
                );
            }
        }

        for &(px, py) in &sampled.points {
            let sx = map_x(px);
            let sy = map_y(py);
            let _ = writeln!(
                svg,
                r#"    <circle cx="{sx:.1}" cy="{sy:.1}" r="4" fill="{color_hex}" stroke="{bg_hex}" stroke-width="1.5" />"#
            );
        }
    }
    let _ = writeln!(svg, "  </g>");

    // Intersections.
    for pt in &analysis.intersections {
        let sx = map_x(pt.x);
        let sy = map_y(pt.y);
        let label = escape_xml(&pt.label);
        let _ = writeln!(
            svg,
            r#"  <circle cx="{sx:.1}" cy="{sy:.1}" r="4" fill="{bg_hex}" stroke="{text2_hex}" stroke-width="1.5" />"#
        );
        let _ = writeln!(
            svg,
            r#"  <text x="{:.1}" y="{:.1}" fill="{text2_hex}" font-size="11">{label}</text>"#,
            sx + 7.0,
            (sy - 7.0).max(PAD_T + 11.0)
        );
    }

    // Tick labels.
    let _ = writeln!(svg, r#"  <g fill="{label_hex}" font-size="11">"#);
    let x_label_y = (PAD_T + plot_h + 15.0).min(H - 4.0);
    for &tx in &x_ticks {
        if tx.abs() < 1e-6 && bounds.x_min < 0.0 && bounds.x_max > 0.0 {
            continue;
        }
        let sx = map_x(tx);
        let txt = escape_xml(&format_vi_compact(tx));
        let _ = writeln!(
            svg,
            r#"    <text x="{sx:.1}" y="{x_label_y:.1}" text-anchor="middle">{txt}</text>"#
        );
    }
    for &ty in &y_ticks {
        if ty.abs() < 1e-6 && bounds.y_min < 0.0 && bounds.y_max > 0.0 {
            continue;
        }
        let sy = map_y(ty);
        let txt = escape_xml(&format_vi_compact(ty));
        let _ = writeln!(
            svg,
            r#"    <text x="{:.1}" y="{:.1}" text-anchor="end">{txt}</text>"#,
            PAD_L - 6.0,
            sy + 4.0
        );
    }
    let _ = writeln!(svg, "  </g>");

    // Axis names x and y.
    let _ = writeln!(
        svg,
        r#"  <text x="{:.1}" y="{:.1}" fill="{label_hex}" font-family="STIX Two Text, Cambria Math, serif" font-size="14" font-style="italic" text-anchor="end">x</text>"#,
        PAD_L + plot_w - 2.0,
        (x_axis_y - 6.0).clamp(PAD_T + 14.0, PAD_T + plot_h - 4.0)
    );
    let _ = writeln!(
        svg,
        r#"  <text x="{:.1}" y="{:.1}" fill="{label_hex}" font-family="STIX Two Text, Cambria Math, serif" font-size="14" font-style="italic">y</text>"#,
        (y_axis_x + 8.0).clamp(PAD_L + 6.0, PAD_L + plot_w - 14.0),
        PAD_T + 14.0
    );
    let title = escape_xml(&fmt(
        &m.graph.svg_title_fmt,
        &[("count", &analysis.visible_count.to_string())],
    ));
    let _ = writeln!(svg, "  <title>{title}</title>");
    let _ = write!(svg, "</svg>");
    svg
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rgba_to_hex(color: gpui_kit::Rgba) -> String {
    let r = (color.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (color.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (color.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use crate::design::{Design, ThemeMode};
    use crate::i18n::Locale;

    use super::{
        GRAPH_EXAMPLES, GraphCurve, GraphMode, GraphState, ParsedCurve, analyze_graph,
        analyze_graph_for, export_graph_svg, export_graph_svg_for, format_vi_coord,
        normalize_math_input, parse_curve, parse_expr, parse_expr_for,
    };

    fn assert_close(actual: f64, expected: f64, tol: f64) {
        assert!(
            (actual - expected).abs() <= tol,
            "expected {expected} ± {tol}, got {actual}"
        );
    }

    #[test]
    fn polynomial_leaving_the_view_has_no_vertical_asymptote() {
        let mut state = GraphState {
            curves: vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: "x^3-3x+1".to_owned(),
                visible: true,
                dashed: false,
            }],
            ..GraphState::default()
        };
        let a = analyze_graph(&state);
        assert!(
            a.curves[0].asymptotes.is_empty(),
            "{:?}",
            a.curves[0].asymptotes
        );
        state.curves[0].expr = "(2x+1)/(x-1)".to_owned();
        let a = analyze_graph(&state);
        assert_eq!(a.curves[0].asymptotes.len(), 1);
        assert_close(a.curves[0].asymptotes[0], 1.0, 0.05);
        state.curves[0].expr = "ln(x)".to_owned();
        let a = analyze_graph(&state);
        assert!(a.curves[0].asymptotes.len() <= 1);
    }

    #[test]
    fn parses_implicit_multiplication_and_vietnamese_decimals() {
        let e1 = match parse_expr("0,5x + 2(x + 1)") {
            Ok(e) => e,
            Err(err) => panic!("unexpected parse error: {}", err.message),
        };
        assert_close(e1.eval_x(2.0), 7.0, 1e-9);

        let e2 = match parse_expr("2x^3 - x^2") {
            Ok(e) => e,
            Err(err) => panic!("unexpected parse error: {}", err.message),
        };
        assert_close(e2.eval_x(2.0), 12.0, 1e-9);

        let e3 = match parse_expr("x sin(x)") {
            Ok(e) => e,
            Err(err) => panic!("unexpected parse error: {}", err.message),
        };
        assert_close(e3.eval_x(PI * 0.5), PI * 0.5, 1e-9);

        let e4 = match parse_expr("cos 2x") {
            Ok(e) => e,
            Err(err) => panic!("unexpected parse error: {}", err.message),
        };
        assert_close(e4.eval_x(PI * 0.5), -1.0, 1e-9);

        let e5 = match parse_expr("sin x + ln x") {
            Ok(e) => e,
            Err(err) => panic!("unexpected parse error: {}", err.message),
        };
        assert_close(e5.eval_x(1.0), 1.0_f64.sin(), 1e-9);
    }

    #[test]
    fn parses_latex_expressions_and_lhs_stripping() {
        let e1 = match parse_expr(r"f(x) = \frac{1}{1 + x^{2}}") {
            Ok(e) => e,
            Err(err) => panic!("unexpected parse error: {}", err.message),
        };
        assert_close(e1.eval_x(1.0), 0.5, 1e-9);

        let e2 = match parse_expr(r"y = \sqrt{x^{2} + 9} + \sin(\pi/2)") {
            Ok(e) => e,
            Err(err) => panic!("unexpected parse error: {}", err.message),
        };
        assert_close(e2.eval_x(4.0), 6.0, 1e-9);

        let e3 = match parse_expr("g(x) = −x² + 3") {
            Ok(e) => e,
            Err(err) => panic!("unexpected parse error: {}", err.message),
        };
        assert_close(e3.eval_x(2.0), -1.0, 1e-9);
    }

    #[test]
    fn reports_vietnamese_syntax_error_with_position() {
        let Err(err) = parse_expr("sin(x") else {
            panic!("expected syntax error for unclosed paren");
        };
        assert!(err.message.contains("Thiếu dấu đóng ngoặc"));
        assert!(err.position >= 5);
    }

    #[test]
    fn splits_discontinuity_and_detects_asymptote_for_one_over_x() {
        let mut state = GraphState {
            curves: vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: "1 / x".to_owned(),
                visible: true,
                dashed: false,
            }],
            x_min: "-5".to_owned(),
            x_max: "5".to_owned(),
            y_min: "-4".to_owned(),
            y_max: "4".to_owned(),
            ..GraphState::default()
        };
        state.selected_idx = 0;

        let analysis = analyze_graph(&state);
        let curve = &analysis.curves[0];
        assert!(curve.error.is_none());
        assert_eq!(curve.segments.len(), 2);
        assert_eq!(curve.asymptotes.len(), 1);
        assert_close(curve.asymptotes[0], 0.0, 0.05);
        assert_eq!(
            curve.discontinuity_note.as_deref(),
            Some("Không xác định tại x = 0, đồ thị tách thành hai nhánh.")
        );
    }

    #[test]
    fn detects_multiple_asymptotes_for_tan_x() {
        let state = GraphState {
            curves: vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: "tan(x)".to_owned(),
                visible: true,
                dashed: false,
            }],
            selected_idx: 0,
            x_min: "-5".to_owned(),
            x_max: "5".to_owned(),
            y_min: "-4".to_owned(),
            y_max: "4".to_owned(),
            ..GraphState::default()
        };

        let analysis = analyze_graph(&state);
        let curve = &analysis.curves[0];
        assert!(curve.asymptotes.len() >= 4);
        assert!(curve.segments.len() >= 5);
        assert_eq!(
            curve.discontinuity_note.as_deref(),
            Some("Các đường đứt là tiệm cận đứng tại x = π/2 + kπ.")
        );
    }

    #[test]
    fn finds_intersections_between_sin_x_and_x_squared_over_four() {
        let state = GraphState {
            curves: vec![
                GraphCurve {
                    id: 1,
                    label: "f(x)".to_owned(),
                    expr: "sin(x)".to_owned(),
                    visible: true,
                    dashed: false,
                },
                GraphCurve {
                    id: 2,
                    label: "g(x)".to_owned(),
                    expr: "x^2/4".to_owned(),
                    visible: true,
                    dashed: false,
                },
            ],
            selected_idx: 0,
            show_intersections: true,
            ..GraphState::default()
        };

        let analysis = analyze_graph(&state);
        assert!(
            analysis
                .intersections
                .iter()
                .any(|p| p.x.abs() < 0.02 && p.y.abs() < 0.02),
            "expected intersection near (0, 0), got {:?}",
            analysis.intersections
        );
        assert!(
            analysis
                .intersections
                .iter()
                .any(|p| (p.x - 1.93375).abs() < 0.02 && (p.y - 0.93485).abs() < 0.02),
            "expected intersection near (1.93, 0.93), got {:?}",
            analysis.intersections
        );
        assert_eq!(format_vi_coord(1.93375, 0.93485), "(1,93; 0,93)");
    }

    #[test]
    fn detects_y_overflow_and_computes_auto_fit_y() {
        let state = GraphState {
            curves: vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: "e^x".to_owned(),
                visible: true,
                dashed: false,
            }],
            selected_idx: 0,
            x_min: "-5".to_owned(),
            x_max: "5".to_owned(),
            y_min: "-4".to_owned(),
            y_max: "4".to_owned(),
            ..GraphState::default()
        };

        let analysis = analyze_graph(&state);
        let Some(overflow) = analysis.y_overflow else {
            panic!("expected y overflow for e^x on [-5, 5] x [-4, 4]");
        };
        assert!(overflow.is_upper);
        assert_close(overflow.cross_x, 4.0_f64.ln(), 0.05);
        assert_eq!(overflow.subtitle, "e^x vượt y = 4 từ x ≈ 1,4.");
        assert!(analysis.suggested_y.1 > 100.0);
    }

    #[test]
    fn validates_inverted_domain_bounds() {
        let state = GraphState {
            x_min: "5".to_owned(),
            x_max: "-5".to_owned(),
            ..GraphState::default()
        };
        let analysis = analyze_graph(&state);
        assert!(!analysis.domain.is_valid());
        assert_eq!(
            analysis.domain.x_error.as_deref(),
            Some("x nhỏ nhất phải nhỏ hơn x lớn nhất.")
        );
    }

    #[test]
    fn parses_parametric_polar_and_points_modes() {
        let param = parse_curve(GraphMode::Parametric, "cos(t), sin(t)");
        assert!(matches!(param, Ok(ParsedCurve::Parametric(_, _))));

        let polar = parse_curve(GraphMode::Polar, "1 + cos(theta)");
        assert!(matches!(polar, Ok(ParsedCurve::Polar(_))));

        let pts = match parse_curve(GraphMode::Points, "(-1,5; 2); (3; 4,5)") {
            Ok(ParsedCurve::Points(v)) => v,
            other => panic!("expected points list, got {other:?}"),
        };
        assert_eq!(pts.len(), 2);
        assert_close(pts[0].0, -1.5, 1e-9);
        assert_close(pts[1].1, 4.5, 1e-9);
    }

    #[test]
    fn default_graph_state_starts_empty() {
        let state = GraphState::default();
        assert!(state.curves.is_empty());
        assert_eq!(state.selected_idx, 0);
        assert_eq!(state.next_curve_id, 1);
        assert!(state.hover_x.is_none());
        assert!(state.hover_y.is_none());
        let analysis = analyze_graph(&state);
        assert!(analysis.curves.is_empty());
        assert_eq!(analysis.visible_count, 0);
        assert!(analysis.y_overflow.is_none());
    }

    #[test]
    fn exports_complete_standalone_svg() {
        let state = GraphState {
            curves: vec![
                GraphCurve {
                    id: 1,
                    label: "f(x)".to_owned(),
                    expr: "sin(x)".to_owned(),
                    visible: true,
                    dashed: false,
                },
                GraphCurve {
                    id: 2,
                    label: "g(x)".to_owned(),
                    expr: "x^2/4".to_owned(),
                    visible: true,
                    dashed: false,
                },
                GraphCurve {
                    id: 3,
                    label: "h(x)".to_owned(),
                    expr: "1/(1+x^2)".to_owned(),
                    visible: true,
                    dashed: true,
                },
            ],
            selected_idx: 0,
            next_curve_id: 4,
            ..GraphState::default()
        };
        let svg = export_graph_svg(&state, Design::for_mode(ThemeMode::Light));
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains(r#"viewBox="0 0 680 300""#));
        assert!(svg.contains("<clipPath id=\"graph-clip\">"));
        assert!(svg.contains("#0F6CBD"));
        assert!(svg.contains("#B5470C"));
        assert!(svg.contains("#7653A8"));
        assert!(svg.contains(r#"stroke-dasharray="6 4""#));
        assert!(svg.contains("<circle"));
        assert!(svg.contains("<title>Đồ thị hàm số (3 hàm đang hiện)</title>"));
        assert!(svg.ends_with("</svg>"));

        let en_svg = export_graph_svg_for(&state, Design::for_mode(ThemeMode::Light), Locale::En);
        assert!(en_svg.contains("<title>Function graph (3 visible curves)</title>"));
    }

    #[test]
    fn parses_implicit_heart_curve_and_extracts_closed_contour() {
        let raw = "(x^{2}+y^{2}-1)^{3}-x^{2}y^{3}=0";
        let parsed = match parse_curve(GraphMode::Function, raw) {
            Ok(p) => p,
            Err(err) => panic!("heart curve failed to parse: {}", err.message),
        };
        assert!(matches!(parsed, ParsedCurve::Implicit(_)));

        let state = GraphState {
            curves: vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: raw.to_owned(),
                visible: true,
                dashed: false,
            }],
            selected_idx: 0,
            x_min: "-1.8".to_owned(),
            x_max: "1.8".to_owned(),
            y_min: "-1.4".to_owned(),
            y_max: "1.5".to_owned(),
            equal_aspect: true,
            ..GraphState::default()
        };
        let analysis = analyze_graph(&state);
        assert!(analysis.y_overflow.is_none());
        let sampled = &analysis.curves[0];
        assert!(sampled.error.is_none());
        assert!(
            !sampled.segments.is_empty(),
            "expected non-empty heart contours"
        );

        let total_pts: usize = sampled.segments.iter().map(Vec::len).sum();
        assert!(
            total_pts >= 40,
            "expected smooth heart contour, got {total_pts} pts"
        );
        for seg in &sampled.segments {
            for &(x, y) in seg {
                assert!(
                    (-1.5..=1.5).contains(&x) && (-1.5..=1.5).contains(&y),
                    "heart point ({x}, {y}) outside [-1.5, 1.5]^2"
                );
                let residual = (x * x + y * y - 1.0).powi(3) - x * x * y.powi(3);
                assert!(
                    residual.abs() < 0.05,
                    "heart residual too large at ({x}, {y}): {residual}"
                );
            }
        }

        // Verify SVG export renders the implicit heart curve cleanly.
        let svg = export_graph_svg_for(&state, Design::for_mode(ThemeMode::Light), Locale::En);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("<path d=\"M"));
        assert!(svg.contains("#0F6CBD"));
        assert!(svg.ends_with("</svg>"));
    }

    #[test]
    fn plots_implicit_circle_with_high_accuracy() {
        let state = GraphState {
            curves: vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: "x^2 + y^2 = 4".to_owned(),
                visible: true,
                dashed: false,
            }],
            selected_idx: 0,
            x_min: "-4".to_owned(),
            x_max: "4".to_owned(),
            y_min: "-3".to_owned(),
            y_max: "3".to_owned(),
            ..GraphState::default()
        };
        let analysis = analyze_graph(&state);
        let sampled = &analysis.curves[0];
        assert!(matches!(sampled.parsed, Some(ParsedCurve::Implicit(_))));
        assert_eq!(
            sampled.segments.len(),
            1,
            "circle should chain into one closed polyline"
        );
        assert!(sampled.segments[0].len() >= 50);
        for &(x, y) in &sampled.segments[0] {
            let err = (x * x + y * y - 4.0).abs();
            assert!(
                err < 0.05,
                "circle point ({x}, {y}) has |x^2+y^2-4| = {err}"
            );
        }
    }

    #[test]
    fn plots_vertical_line_as_implicit_equation() {
        let state = GraphState {
            curves: vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: "x = 2".to_owned(),
                visible: true,
                dashed: false,
            }],
            selected_idx: 0,
            x_min: "-4".to_owned(),
            x_max: "4".to_owned(),
            y_min: "-3".to_owned(),
            y_max: "3".to_owned(),
            ..GraphState::default()
        };
        let analysis = analyze_graph(&state);
        let sampled = &analysis.curves[0];
        assert!(matches!(sampled.parsed, Some(ParsedCurve::Implicit(_))));
        assert!(!sampled.segments.is_empty());
        for seg in &sampled.segments {
            for &(x, _) in seg {
                assert_close(x, 2.0, 0.02);
            }
        }
    }

    #[test]
    fn keeps_explicit_functions_explicit_and_parses_implicit_variants() {
        assert!(matches!(
            parse_curve(GraphMode::Function, "y = sin(x)"),
            Ok(ParsedCurve::Explicit(_))
        ));
        assert!(matches!(
            parse_curve(GraphMode::Function, "f(x) = x^2/4"),
            Ok(ParsedCurve::Explicit(_))
        ));
        assert!(matches!(
            parse_curve(GraphMode::Function, "sin(x)"),
            Ok(ParsedCurve::Explicit(_))
        ));

        // Implicit equations with juxtaposed variables and mixed forms.
        for expr in [
            "x^2/9 + y^2/4 = 1",
            "x^3 + y^3 = 3xy",
            "y^2 = x^3 - x",
            "sin(x) + cos(y) = 1",
            "x = y^2",
            "y = sin(y) + x",
            "2y = x + 1",
            "y(x+1) = 1",
            "x^2 + y^2 - 4",
        ] {
            let parsed = parse_curve(GraphMode::Function, expr);
            assert!(
                matches!(parsed, Ok(ParsedCurve::Implicit(_))),
                "expected '{expr}' to parse as Implicit, got {parsed:?}"
            );
        }

        // Verify `normalize_math_input` preserves implicit equations while stripping explicit LHS.
        assert_eq!(normalize_math_input(r"y = \sin(x)", true), "sin(x)");
        assert_eq!(normalize_math_input("x = 2", true), "x = 2");
        assert_eq!(
            normalize_math_input("(x^{2}+y^{2}-1)^{3}-x^{2}y^{3}=0", true),
            "(x^2+y^2-1)^3-x^2y^3=0"
        );
    }

    #[test]
    fn implicit_pole_guard_suppresses_spurious_asymptote_line() {
        let state = GraphState {
            curves: vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: "y - 1/x = 0".to_owned(),
                visible: true,
                dashed: false,
            }],
            selected_idx: 0,
            x_min: "-4".to_owned(),
            x_max: "4".to_owned(),
            y_min: "-3".to_owned(),
            y_max: "3".to_owned(),
            ..GraphState::default()
        };
        let analysis = analyze_graph(&state);
        let sampled = &analysis.curves[0];
        assert!(sampled.segments.len() >= 2);
        // No segment point should lie right on the vertical asymptote x = 0 with |y| < 2.5.
        for seg in &sampled.segments {
            for &(x, y) in seg {
                assert!(
                    !(x.abs() < 0.05 && y.abs() < 2.5),
                    "unexpected spurious pole point near ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn all_curated_graph_examples_load_and_render_cleanly() {
        assert_eq!(GRAPH_EXAMPLES.len(), 11);
        for example in &GRAPH_EXAMPLES {
            let mut state = GraphState::default();
            state.apply_example(example);
            assert!(!state.curves.is_empty());
            let analysis = analyze_graph(&state);
            assert!(analysis.domain.is_valid());
            assert_eq!(analysis.visible_count, example.curves.len());
            for sampled in &analysis.curves {
                assert!(
                    sampled.error.is_none(),
                    "example {:?} had error {:?}",
                    example.id,
                    sampled.error
                );
                assert!(
                    !sampled.segments.is_empty() || !sampled.points.is_empty(),
                    "example {:?} produced empty geometry",
                    example.id
                );
            }
        }
    }

    #[test]
    fn localizes_graph_diagnostics_in_english() {
        let Err(err) = parse_expr_for("sin(x", Locale::En) else {
            panic!("expected syntax error for unclosed paren");
        };
        assert!(err.message.contains("Missing closing parenthesis"));

        let domain_state = GraphState {
            x_min: "5".to_owned(),
            x_max: "-5".to_owned(),
            ..GraphState::default()
        };
        let domain_analysis = analyze_graph_for(&domain_state, Locale::En);
        assert_eq!(
            domain_analysis.domain.x_error.as_deref(),
            Some("Minimum x must be less than maximum x.")
        );

        let pole_state = GraphState {
            curves: vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: "1 / x".to_owned(),
                visible: true,
                dashed: false,
            }],
            selected_idx: 0,
            ..GraphState::default()
        };
        let pole_analysis = analyze_graph_for(&pole_state, Locale::En);
        assert_eq!(
            pole_analysis.curves[0].discontinuity_note.as_deref(),
            Some("Undefined at x = 0; graph splits into two branches.")
        );
    }

    #[test]
    fn detects_and_evaluates_parameter_sliders_across_modes() {
        let mut state = GraphState {
            curves: vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: "a*sin(b*x + c) + d".to_owned(),
                visible: true,
                dashed: false,
            }],
            selected_idx: 0,
            ..GraphState::default()
        };
        state.sync_parameters(Locale::En);
        let names: Vec<&str> = state.parameters.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["a", "b", "c", "d"]);

        state.parameters[0].value = 2.0;
        state.parameters[1].value = 3.0;
        state.parameters[2].value = 0.0;
        state.parameters[3].value = 1.5;

        let analysis = analyze_graph_for(&state, Locale::En);
        let sampled = &analysis.curves[0];
        assert!(sampled.error.is_none());
        let Some(ParsedCurve::Explicit(expr)) = sampled.parsed.as_ref() else {
            panic!("expected explicit curve");
        };
        assert_close(
            expr.eval_x_with_params(PI / 6.0, &analysis.param_values),
            3.5,
            1e-9,
        );

        // Updating expression keeps existing slider values for retained params and drops unused ones.
        state.curves[0].expr = "ax^2 + k".to_owned();
        state.sync_parameters(Locale::En);
        let next_names: Vec<&str> = state.parameters.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(next_names, vec!["a", "k"]);
        assert_close(state.parameters[0].value, 2.0, 1e-9);
        assert_close(state.parameters[1].value, 1.0, 1e-9);

        // Multi-letter unknown identifiers still fail cleanly instead of splitting into fake sliders.
        assert!(parse_expr("foo(x)").is_err());
        assert!(parse_expr("foo + x").is_err());

        // Built-in constants `phi` and math functions `asin` stay intact.
        let Ok(phi_expr) = parse_expr("phi") else {
            panic!("expected phi constant to parse");
        };
        assert_close(phi_expr.eval_x(0.0), (1.0 + 5.0_f64.sqrt()) * 0.5, 1e-9);
        assert!(parse_expr("asin(x)").is_ok());
    }
}

/// Axis names for the Function-mode plot: `("t", "v")` when the first curve is written as
/// `v(t) = …`, `("t", "y")` when it only uses `t`, otherwise `("x", "y")`.
#[must_use]
pub(crate) fn function_axis_names(curves: &[GraphCurve]) -> (String, String) {
    let Some(curve) = curves
        .iter()
        .find(|c| c.visible && !c.expr.trim().is_empty())
    else {
        return ("x".to_owned(), "y".to_owned());
    };
    let expr = curve.expr.trim();
    // Physics examples keep the name in the curve label (`v(t)`) and only the body in `expr`.
    if let Some(name) = curve.label.trim().strip_suffix("(t)")
        && !name.is_empty()
        && !expr.contains('=')
    {
        return ("t".to_owned(), name.to_owned());
    }
    if let Some(eq) = find_top_level_delim(expr, '=') {
        let lhs: String = expr[..eq].chars().filter(|c| !c.is_whitespace()).collect();
        if let Some(name) = lhs.strip_suffix("(t)")
            && !name.is_empty()
            && is_explicit_function_lhs(&lhs)
        {
            return ("t".to_owned(), name.to_owned());
        }
        if lhs.eq_ignore_ascii_case("y") || lhs.ends_with("(x)") {
            return ("x".to_owned(), "y".to_owned());
        }
    }
    let uses_t = expr.chars().any(|c| c == 't') && !expr.chars().any(|c| c == 'x' || c == 'y');
    if uses_t {
        ("t".to_owned(), "y".to_owned())
    } else {
        ("x".to_owned(), "y".to_owned())
    }
}

#[cfg(test)]
mod physics_axis_tests {
    use super::{GraphCurve, function_axis_names};

    fn curve(expr: &str) -> GraphCurve {
        GraphCurve {
            id: 0,
            label: String::new(),
            expr: expr.to_owned(),
            visible: true,
            dashed: false,
        }
    }

    #[test]
    fn names_axes_after_physics_function_declarations() {
        assert_eq!(
            function_axis_names(&[curve("v(t) = 2 + 1,5t")]),
            ("t".into(), "v".into())
        );
        assert_eq!(
            function_axis_names(&[curve("sin(x)")]),
            ("x".into(), "y".into())
        );
        assert_eq!(
            function_axis_names(&[curve("y = x^2")]),
            ("x".into(), "y".into())
        );
        let mut labelled = curve("4cos(2t)");
        labelled.label = "x(t)".to_owned();
        assert_eq!(function_axis_names(&[labelled]), ("t".into(), "x".into()));
    }
}
