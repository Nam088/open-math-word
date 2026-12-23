//! Standalone internationalization (`i18n`) catalog crate for `OpenMathWord`.
//!
//! All user-facing strings live in external JSON locale files (`locales/vi.json`
//! and `locales/en.json`), embedded at compile time and deserialized once into
//! strongly typed [`Messages`] structs via `serde_json` and [`OnceLock`].
//!
//! Default locale is Vietnamese ([`Locale::Vi`]).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const VI_JSON: &str = include_str!("../locales/vi.json");
const EN_JSON: &str = include_str!("../locales/en.json");

static VI_MESSAGES: OnceLock<Messages> = OnceLock::new();
static EN_MESSAGES: OnceLock<Messages> = OnceLock::new();
static VI_FLAT: OnceLock<BTreeMap<String, String>> = OnceLock::new();
static EN_FLAT: OnceLock<BTreeMap<String, String>> = OnceLock::new();

/// Supported UI locales. Vietnamese ([`Locale::Vi`]) is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    /// Vietnamese (default).
    #[default]
    Vi,
    /// English.
    En,
}

impl Locale {
    /// All supported locales in display order.
    pub const ALL: [Self; 2] = [Self::Vi, Self::En];

    /// BCP-47 short language code (`"vi"` or `"en"`).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Vi => "vi",
            Self::En => "en",
        }
    }

    /// Compact uppercase badge label (`"VI"` or `"EN"`).
    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Vi => "VI",
            Self::En => "EN",
        }
    }

    /// Autonym for display in language pickers (`"Tiếng Việt"` or `"English"`).
    #[must_use]
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::Vi => "Tiếng Việt",
            Self::En => "English",
        }
    }

    /// Toggles between Vietnamese and English.
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::Vi => Self::En,
            Self::En => Self::Vi,
        }
    }

    /// Parses a locale code case-insensitively (e.g. `"vi"`, `"vi-VN"`, `"en"`, `"en-US"`).
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        let normalized = code.trim().to_ascii_lowercase();
        if normalized == "vi" || normalized.starts_with("vi-") || normalized.starts_with("vi_") {
            Some(Self::Vi)
        } else if normalized == "en"
            || normalized.starts_with("en-")
            || normalized.starts_with("en_")
        {
            Some(Self::En)
        } else {
            None
        }
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// Complete strongly typed translation catalog deserialized from `locales/<lang>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Messages {
    pub common: CommonMessages,
    pub chrome: ChromeMessages,
    pub ribbon: RibbonMessages,
    pub preview: PreviewMessages,
    pub editor: EditorMessages,
    pub actions: ActionsMessages,
    pub snippets: SnippetsMessages,
    pub graph: GraphMessages,
    pub table: TableMessages,
    pub tools: ToolsMessages,
    pub dialogs: DialogsMessages,
    pub breadcrumbs: BreadcrumbsMessages,
    pub status: StatusMessages,
}

/// Shared UI button and generic labels.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommonMessages {
    pub close: String,
    pub cancel: String,
    pub save: String,
    pub delete: String,
    pub apply: String,
    pub retry: String,
    pub undo: String,
    pub use_btn: String,
    pub restore: String,
    pub insert: String,
    pub copy: String,
    pub export: String,
    pub import: String,
    pub search: String,
    pub ready: String,
    pub loading: String,
    pub offline: String,
    pub word: String,
    pub powerpoint: String,
    pub inline_mode: String,
    pub display_mode: String,
    pub more_options: String,
    pub latex: String,
}

/// Title bar, status bar, window controls, and narrow header strings.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChromeMessages {
    pub app_title: String,
    pub target_app: String,
    pub eq_style: String,
    pub status_connected_word: String,
    pub status_connected_word_fmt: String,
    pub status_connected_ppt: String,
    pub status_connected_ppt_fmt: String,
    pub status_disconnected: String,
    pub status_disconnected_fmt: String,
    pub status_offline: String,
    pub status_offline_fmt: String,
    pub status_probing: String,
    pub status_probing_fmt: String,
    pub office_refresh_tooltip: String,
    pub theme_light: String,
    pub theme_dark: String,
    pub theme_hc: String,
    pub theme_tooltip_fmt: String,
    pub toggle_sidebar: String,
    pub hide_sidebar: String,
    pub show_sidebar: String,
    pub lang_tooltip: String,
    pub lang_switch_fmt: String,
    pub win_min: String,
    pub win_max: String,
    pub win_restore: String,
    pub win_close: String,
    pub status_chars_fmt: String,
    pub status_zoom_fmt: String,
    pub status_render_ms_fmt: String,
    pub status_insert_hint: String,
    pub narrow_host_toggle_fmt: String,
    pub narrow_theme_switch_fmt: String,
    pub narrow_shortcuts_tooltip: String,
    pub narrow_symbol_aria_fmt: String,
}

/// Ribbon tabs, search bar, group captions, and button labels/tooltips across all 10 tabs.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RibbonMessages {
    pub tab_basic: String,
    pub tab_calc: String,
    pub tab_matrix: String,
    pub tab_func: String,
    pub tab_greek: String,
    pub tab_rel: String,
    pub tab_delim: String,
    pub tab_sci: String,
    pub tab_preset: String,
    pub tab_tools: String,
    pub short_basic: String,
    pub short_calc: String,
    pub short_matrix: String,
    pub short_func: String,
    pub short_greek: String,
    pub short_rel: String,
    pub short_delim: String,
    pub short_sci: String,
    pub short_preset: String,
    pub short_tools: String,
    pub tabs_aria: String,
    pub narrow_tabs_aria: String,
    pub search_placeholder: String,
    pub search_results_aria: String,
    pub collapse_ribbon: String,
    pub expand_ribbon: String,
    pub search_section_symbols: String,
    pub search_section_presets: String,
    pub search_empty_title: String,
    pub search_empty_desc: String,
    pub search_insert_chip_fmt: String,
    pub group_recent: String,
    pub group_graph: String,
    pub btn_plot_graph: String,
    pub tooltip_plot_graph: String,
    pub tooltip_plot_graph_fmt: String,
    pub recent_integral: String,
    pub recent_sqrt: String,
    pub recent_infinity: String,
    pub recent_sum: String,
    pub recent_arrow_right: String,
    pub recent_le: String,
    pub recent_ne: String,
    pub recent_partial: String,
    pub recent_nabla: String,
    pub grp_structures: String,
    pub grp_operators: String,
    pub grp_format: String,
    pub struct_frac: String,
    pub struct_frac_tip: String,
    pub struct_sfrac: String,
    pub struct_sfrac_tip: String,
    pub struct_binom: String,
    pub struct_binom_tip: String,
    pub struct_scripts: String,
    pub struct_scripts_tip: String,
    pub struct_sqrt: String,
    pub struct_sqrt_tip: String,
    pub struct_nthroot: String,
    pub struct_nthroot_tip: String,
    pub op_plus: String,
    pub op_minus: String,
    pub op_times: String,
    pub op_div: String,
    pub op_pm: String,
    pub op_cdot: String,
    pub op_mp: String,
    pub op_eq: String,
    pub op_ne: String,
    pub op_approx: String,
    pub op_percent: String,
    pub op_degree: String,
    pub fmt_text: String,
    pub fmt_bf: String,
    pub fmt_rm: String,
    pub fmt_thin: String,
    pub fmt_quad: String,
    pub fmt_bb: String,
    pub grp_integrals: String,
    pub grp_big_ops: String,
    pub grp_differentials: String,
    pub grp_infinity: String,
    pub calc_int: String,
    pub calc_int_tip: String,
    pub calc_sum: String,
    pub calc_sum_tip: String,
    pub calc_lim: String,
    pub calc_lim_tip: String,
    pub calc_deriv: String,
    pub calc_deriv_tip: String,
    pub int_single: String,
    pub int_double: String,
    pub int_triple: String,
    pub int_contour: String,
    pub int_surface: String,
    pub int_definite: String,
    pub big_sum: String,
    pub big_prod: String,
    pub big_coprod: String,
    pub big_cup: String,
    pub big_cap: String,
    pub big_oplus: String,
    pub diff_partial: String,
    pub diff_nabla: String,
    pub diff_delta: String,
    pub diff_prime: String,
    pub diff_dx: String,
    pub diff_dotx: String,
    pub inf_infinity: String,
    pub inf_to: String,
    pub inf_nearrow: String,
    pub grp_brackets: String,
    pub grp_dimensions: String,
    pub grp_systems: String,
    pub grp_elements: String,
    pub mat_plain: String,
    pub mat_paren: String,
    pub mat_bracket: String,
    pub mat_det: String,
    pub mat_brace: String,
    pub mat_norm: String,
    pub mat_cases: String,
    pub btn_insert_matrix: String,
    pub tip_insert_matrix_fmt: String,
    pub sys_linear: String,
    pub sys_piecewise: String,
    pub sys_aligned: String,
    pub el_cdots: String,
    pub el_vdots: String,
    pub el_ddots: String,
    pub el_transpose: String,
    pub el_identity: String,
    pub el_det: String,
    pub grp_functions: String,
    pub grp_accents: String,
    pub grp_box_cancel: String,
    pub grp_over_under: String,
    pub acc_vec: String,
    pub acc_hat: String,
    pub acc_widehat: String,
    pub acc_overarc: String,
    pub acc_bar: String,
    pub acc_tilde: String,
    pub acc_dot: String,
    pub acc_ddot: String,
    pub grp_geometry: String,
    pub geom_triangle: String,
    pub geom_angle: String,
    pub geom_perp: String,
    pub geom_parallel: String,
    pub geom_measuredangle: String,
    pub geom_sphericalangle: String,
    pub fn_boxed: String,
    pub fn_cancel: String,
    pub fn_overbrace: String,
    pub fn_underbrace: String,
    pub fn_overset: String,
    pub fn_underset: String,
    pub grp_lowercase: String,
    pub grp_uppercase: String,
    pub grp_variants: String,
    pub grp_letterlike: String,
    pub sym_real_part: String,
    pub sym_imag_part: String,
    pub grp_compare: String,
    pub grp_sets: String,
    pub grp_numbers: String,
    pub grp_logic: String,
    pub grp_arrows: String,
    pub rel_lt: String,
    pub rel_gt: String,
    pub rel_le: String,
    pub rel_ge: String,
    pub rel_ll: String,
    pub rel_gg: String,
    pub rel_equiv: String,
    pub rel_cong: String,
    pub rel_sim: String,
    pub rel_propto: String,
    pub rel_triangleq: String,
    pub rel_prec: String,
    pub set_in: String,
    pub set_notin: String,
    pub set_subset: String,
    pub set_subseteq: String,
    pub set_cup: String,
    pub set_ni: String,
    pub set_supset: String,
    pub set_supseteq: String,
    pub set_cap: String,
    pub set_empty: String,
    pub num_natural: String,
    pub num_integer: String,
    pub num_rational: String,
    pub num_real: String,
    pub num_complex: String,
    pub num_prime: String,
    pub log_forall: String,
    pub log_exists: String,
    pub log_nexists: String,
    pub log_neg: String,
    pub log_and: String,
    pub log_or: String,
    pub log_implies: String,
    pub log_iff: String,
    pub log_vdash: String,
    pub log_models: String,
    pub log_true: String,
    pub log_false: String,
    pub arr_right: String,
    pub arr_left: String,
    pub arr_leftright: String,
    pub arr_mapsto: String,
    pub arr_longright: String,
    pub arr_up: String,
    pub arr_down: String,
    pub arr_doubleleft: String,
    pub grp_labeled_arrows: String,
    pub arr_xright: String,
    pub arr_xleft: String,
    pub arr_xleftright: String,
    pub arr_xrightarrow_double: String,
    pub grp_auto_scale: String,
    pub grp_pairs: String,
    pub grp_one_sided: String,
    pub grp_enclosures: String,
    pub delim_auto_scale: String,
    pub delim_paren: String,
    pub delim_bracket: String,
    pub delim_brace: String,
    pub delim_angle: String,
    pub delim_abs: String,
    pub delim_norm: String,
    pub delim_floor: String,
    pub delim_ceil: String,
    pub delim_eval_bar: String,
    pub delim_left_only: String,
    pub delim_right_only: String,
    pub enc_rect: String,
    pub enc_circle: String,
    pub enc_overline: String,
    pub enc_underline: String,
    pub enc_strike: String,
    pub enc_bra: String,
    pub grp_chemistry: String,
    pub grp_reactions: String,
    pub grp_particles: String,
    pub grp_physics: String,
    pub chem_ce_label: String,
    pub chem_ce_tip: String,
    pub chem_si_label: String,
    pub chem_redox_label: String,
    pub chem_redox_tip: String,
    pub rxn_oneway: String,
    pub rxn_reversible: String,
    pub rxn_condition: String,
    pub rxn_gas: String,
    pub rxn_precipitate: String,
    pub rxn_hydrate: String,
    pub part_h_plus: String,
    pub part_oh_minus: String,
    pub part_electron: String,
    pub part_isotope: String,
    pub part_sulfate: String,
    pub part_neutrino: String,
    pub phys_hbar: String,
    pub phys_angstrom: String,
    pub phys_celsius: String,
    pub phys_ohm: String,
    pub phys_mu0: String,
    pub phys_eps0: String,
    pub phys_ket: String,
    pub phys_bra: String,
    pub phys_braket: String,
    pub phys_boltzmann: String,
    pub grp_preset_library: String,
    pub grp_my_presets: String,
    pub preset_quadratic: String,
    pub preset_pythagore: String,
    pub preset_derivative: String,
    pub preset_taylor: String,
    pub preset_gauss: String,
    pub preset_aria_fmt: String,
    pub btn_more_presets: String,
    pub btn_save_preset: String,
    pub tip_save_preset: String,
    pub btn_manage_presets: String,
    pub tip_manage_presets: String,
    pub btn_import_json: String,
    pub tip_import_json: String,
    pub grp_tables: String,
    pub grp_import: String,
    pub grp_document: String,
    pub grp_a11y: String,
    pub grp_help: String,
    pub tool_variation_table: String,
    pub tip_variation_table: String,
    pub tool_sign_table: String,
    pub tip_sign_table: String,
    pub tool_circuit: String,
    pub tip_circuit: String,
    pub tool_ocr_image: String,
    pub tip_ocr_image: String,
    pub tool_ocr_handwriting: String,
    pub tip_ocr_handwriting: String,
    pub tool_batch_convert: String,
    pub tip_batch_convert: String,
    pub tool_numbering: String,
    pub tip_numbering: String,
    pub tool_cross_ref: String,
    pub tip_cross_ref: String,
    pub tool_read_aloud: String,
    pub tip_read_aloud: String,
    pub tool_alt_text: String,
    pub tip_alt_text: String,
    pub tool_shortcuts: String,
    pub tip_shortcuts: String,
    pub tool_welcome: String,
    pub tip_welcome: String,
}

/// 2D visual canvas, XML preview, matrix toolbar, and inline command popover strings.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewMessages {
    pub tab_2d: String,
    pub tab_omml: String,
    pub tab_mathml: String,
    pub tab_graph: String,
    pub tab_variation_table: String,
    pub view_mode_aria: String,
    pub math_font_label: String,
    pub choose_math_font: String,
    pub zoom_out: String,
    pub zoom_in: String,
    pub zoom_fit: String,
    pub ppt_slide_badge: String,
    pub ppt_slide_badge_fmt: String,
    pub readonly_subtitle: String,
    pub copy_omml: String,
    pub copy_mathml: String,
    pub copy_latex: String,
    pub copy_svg: String,
    pub empty_code: String,
    pub empty_canvas_placeholder: String,
    pub matrix_toolbar_label: String,
    pub matrix_row_short: String,
    pub matrix_col_short: String,
    pub matrix_add_row: String,
    pub matrix_del_row: String,
    pub matrix_add_col: String,
    pub matrix_del_col: String,
    pub matrix_bracket_style: String,
    pub error_banner_prefix: String,
    pub error_auto_fix: String,
    pub dismiss_notice: String,
    pub hint_visual_focus: String,
    pub hint_inline_cmd: String,
    pub chemistry_input_aria: String,
    pub inline_cmd_menu_aria: String,
    pub inline_cmd_empty: String,
    pub cmd_frac: String,
    pub cmd_dfrac: String,
    pub cmd_sqrt: String,
    pub cmd_int: String,
    pub cmd_iint: String,
    pub cmd_oint: String,
    pub cmd_sum: String,
    pub cmd_prod: String,
    pub cmd_lim: String,
    pub cmd_boxed: String,
    pub cmd_cancel: String,
    pub cmd_overbrace: String,
    pub cmd_underbrace: String,
    pub cmd_overset: String,
    pub cmd_underset: String,
    pub cmd_substack: String,
    pub cmd_pmod: String,
    pub cmd_bmatrix: String,
    pub cmd_pmatrix: String,
    pub cmd_cases: String,
    pub cmd_array: String,
    pub cmd_ce: String,
    pub format_strip_aria: String,
    pub toggle_rail: String,
    pub align_group_aria: String,
    pub align_left: String,
    pub align_left_tip: String,
    pub align_center: String,
    pub align_center_tip: String,
    pub align_right: String,
    pub align_right_tip: String,
    pub valign_group_aria: String,
    pub valign_top: String,
    pub valign_top_tooltip: String,
    pub valign_middle: String,
    pub valign_middle_tooltip: String,
    pub valign_bottom: String,
    pub valign_bottom_tooltip: String,
    pub style_rm_tip: String,
    pub style_bf_tip: String,
    pub style_text_tip: String,
    pub color_group_aria: String,
    pub color_black_tip: String,
    pub color_red_tip: String,
    pub color_blue_tip: String,
    pub color_green_tip: String,
    pub color_orange_tip: String,
    pub color_purple_tip: String,
    pub new_line_btn: String,
    pub new_line_tip: String,
    pub toggle_eq_number_tip: String,
    pub hint_editor_strip: String,
    pub rail_aria: String,
    pub rail_frac: String,
    pub rail_sup: String,
    pub rail_sub: String,
    pub rail_sqrt: String,
    pub rail_delim: String,
    pub rail_int: String,
    pub rail_sum: String,
    pub rail_matrix: String,
    pub rail_newline: String,
}

/// LaTeX source editor pane toolbar and suggestion strings.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditorMessages {
    pub tab_title_fmt: String,
    pub tab_new: String,
    pub tab_duplicate: String,
    pub tab_close: String,
    pub tab_close_others: String,
    pub tab_close_right: String,
    pub ctx_undo: String,
    pub ctx_redo: String,
    pub ctx_cut: String,
    pub ctx_copy: String,
    pub ctx_paste: String,
    pub ctx_select_all: String,
    pub ctx_copy_as: String,
    pub ctx_insert_word: String,
    pub ctx_update_word: String,
    pub ctx_read_word: String,
    pub ctx_paste_clipboard: String,
    pub ctx_save_snippet: String,
    pub ctx_align: String,
    pub ctx_align_left: String,
    pub ctx_align_center: String,
    pub ctx_align_right: String,
    pub ctx_new_line: String,
    pub ctx_eq_number: String,
    pub ctx_graph: String,
    pub ctx_circuit: String,
    pub ctx_clear: String,
    pub title_latex: String,
    pub placeholder: String,
    pub collapse_latex: String,
    pub expand_latex: String,
    pub narrow_collapse_latex: String,
    pub narrow_expand_latex: String,
    pub sync_2d_active: String,
    pub sync_latex_active: String,
    pub sync_graph: String,
    pub sync_table: String,
    pub syncing: String,
    pub next_slot: String,
    pub wrap_label: String,
    pub wrap_paren: String,
    pub wrap_bracket: String,
    pub wrap_abs: String,
    pub suggestions_label: String,
    pub empty_code_hint: String,
    pub more_options_tooltip: String,
    pub more_restore_sample: String,
    pub more_clear: String,
}

/// Primary action bar, Office insert/read/copy/export menus, and status banners.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionsMessages {
    pub insert_into_fmt: String,
    pub insert_graph_into_fmt: String,
    pub insert_table_into_fmt: String,
    pub inserting_busy: String,
    pub sending_to_fmt: String,
    pub insert_options_aria: String,
    pub menu_insert_into_fmt: String,
    pub menu_update_selected: String,
    pub menu_read_office_fmt: String,
    pub menu_read_clipboard: String,
    pub menu_read_clipboard_hint: String,
    pub menu_vni_title: String,
    pub menu_vni_sub: String,
    pub menu_vni_aria: String,
    pub copy_prefix: String,
    pub copy_options_aria: String,
    pub copy_format_aria_fmt: String,
    pub export_prefix: String,
    pub export_options_aria: String,
    pub export_format_aria_fmt: String,
    pub export_group_visual: String,
    pub export_group_source: String,
    pub export_svg_label: String,
    pub export_png_label: String,
    pub export_png_transparent_label: String,
    pub export_pdf_label: String,
    pub export_latex_label: String,
    pub export_mathml_label: String,
    pub export_omml_label: String,
    pub export_short_svg: String,
    pub export_short_png: String,
    pub export_short_png_transparent: String,
    pub export_short_pdf: String,
    pub export_short_latex: String,
    pub export_short_mathml: String,
    pub export_short_omml: String,
    pub btn_reveal_folder: String,
    pub reveal_folder_tooltip_fmt: String,
    pub dismiss_export_notice: String,
    pub read_from_fmt: String,
    pub read_tooltip: String,
    pub disconnected_title_fmt: String,
    pub disconnected_desc_fmt: String,
    pub disconnected_desc: String,
    pub btn_reconnect: String,
    pub btn_work_offline: String,
    pub insert_locked_hint: String,
    pub inserted_title_fmt: String,
    pub inserted_sub: String,
    pub undo_in_host_fmt: String,
    pub btn_insert_more: String,
    pub export_err_title: String,
    pub export_err_desc: String,
    pub btn_choose_folder: String,
}

/// Library & History sidebar strings.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnippetsMessages {
    pub title: String,
    pub tab_templates: String,
    pub tab_history: String,
    pub search_templates: String,
    pub search_history: String,
    pub save_current: String,
    pub save_title_placeholder: String,
    pub save_confirm: String,
    pub more_tooltip: String,
    pub menu_aria: String,
    pub close_sidebar: String,
    pub menu_import_json: String,
    pub menu_export_json: String,
    pub menu_clear_history: String,
    pub empty_templates_title: String,
    pub empty_templates_desc: String,
    pub btn_import_file: String,
    pub empty_history_title: String,
    pub empty_history_desc: String,
    pub btn_open_presets: String,
    pub empty_search_templates: String,
    pub empty_search_history: String,
    pub group_today: String,
    pub group_yesterday: String,
    pub group_earlier: String,
    pub use_template_aria_fmt: String,
    pub delete_template: String,
}

/// Interactive graphing view and expression parser messages.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphMessages {
    pub mode_function: String,
    pub mode_parametric: String,
    pub mode_polar: String,
    pub mode_points: String,
    pub hint_function: String,
    pub hint_parametric: String,
    pub hint_polar: String,
    pub hint_points: String,
    pub add_function: String,
    pub add_function_aria: String,
    pub max_curves_aria: String,
    pub max_visible_tip: String,
    pub plot_from_editor: String,
    pub hide_curve: String,
    pub hide_curve_fmt: String,
    pub show_curve: String,
    pub show_curve_fmt: String,
    pub delete_curve_fmt: String,
    pub swatch_dashed_tip: String,
    pub swatch_solid_tip: String,
    pub points_prefix: String,
    pub expr_input_aria: String,
    pub expr_placeholder: String,
    pub xmin_label: String,
    pub xmax_label: String,
    pub ymin_label: String,
    pub ymax_label: String,
    pub show_grid: String,
    pub keep_aspect: String,
    pub exam_style: String,
    pub find_intersections: String,
    pub fit_view: String,
    pub dismiss_warning: String,
    pub err_missing_paren_fmt: String,
    pub err_syntax_fmt: String,
    pub err_invalid_number_fmt: String,
    pub err_invalid_char_fmt: String,
    pub err_extra_paren_fmt: String,
    pub err_empty_paren_fmt: String,
    pub err_missing_abs_fmt: String,
    pub err_missing_arg_fmt: String,
    pub err_unknown_ident_fmt: String,
    pub err_incomplete_fmt: String,
    pub err_invalid_op_fmt: String,
    pub err_points_paren_fmt: String,
    pub err_no_points: String,
    pub err_point_coords_fmt: String,
    pub err_invalid_value_fmt: String,
    pub err_parametric_format: String,
    pub err_domain_x: String,
    pub err_domain_y: String,
    pub note_pole_fmt: String,
    pub note_asymptotes: String,
    pub note_asymptotes_half_pi: String,
    pub note_asymptotes_pi: String,
    pub note_asymptotes_list_fmt: String,
    pub warn_overflow_title: String,
    pub warn_overflow_sub_fmt: String,
    pub warn_overflow_upper_fmt: String,
    pub warn_overflow_lower_fmt: String,
    pub btn_auto_fit_y: String,
    pub max_curves_hint: String,
    pub svg_title_fmt: String,
    pub status_no_equation: String,
    pub status_plotted: String,
    pub empty_list_title: String,
    pub empty_list_subtitle: String,
    pub try_example: String,
    pub examples_btn: String,
    pub examples_btn_aria: String,
    pub clear_all: String,
    pub clear_all_aria: String,
    pub empty_canvas_title: String,
    pub empty_canvas_desc: String,
    pub implicit_prefix: String,
    pub example_heart: String,
    pub example_circle: String,
    pub example_sin_parabola: String,
    pub example_asymptotes: String,
    pub example_polar_rose: String,
    pub example_lissajous: String,
    pub example_harmonic: String,
    pub example_damped: String,
    pub example_velocity: String,
    pub example_ac: String,
    pub example_decay: String,
    pub status_example_loaded_fmt: String,
    pub status_cleared: String,
    pub err_implicit_empty_side_fmt: String,
    pub err_multiple_equals_fmt: String,
}

/// Variation table and sign table view messages.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableMessages {
    pub mode_variation: String,
    pub mode_sign: String,
    pub label_function: String,
    pub expr_placeholder: String,
    pub expr_aria: String,
    pub preset_aria_fmt: String,
    pub label_roots_fmt: String,
    pub roots_none: String,
    pub roots_all: String,
    pub roots_on_interval_fmt: String,
    pub label_domain_fmt: String,
    pub domain_all_real: String,
    pub domain_periodic: String,
    pub chk_auto_compute: String,
    pub chk_show_extrema: String,
    pub chk_sign_derivative: String,
    pub sign_fn_unsupported: String,
    pub btn_from_graph: String,
    pub auto_off_title: String,
    pub auto_off_desc: String,
    pub auto_off_canvas_desc: String,
    pub parse_err_prefix_fmt: String,
    pub supported_hint: String,
    pub canvas_err_title: String,
    pub canvas_err_examples_fmt: String,
    pub caption_increasing_fmt: String,
    pub caption_decreasing_fmt: String,
    pub caption_inc_dec_fmt: String,
    pub caption_extrema_fmt: String,
    pub caption_extrema_at_x_fmt: String,
    pub caption_no_extrema: String,
    pub caption_constant: String,
    pub caption_sign_pos_fmt: String,
    pub caption_sign_neg_fmt: String,
    pub caption_sign_zero: String,
    pub local_max: String,
    pub local_min: String,
    pub conjunction_and: String,
    pub latex_comment: String,
    pub status_imported_fmt: String,
    pub err_zero_den: String,
    pub err_div_zero: String,
    pub err_exp_range: String,
    pub err_neg_pow_zero: String,
    pub err_incomplete: String,
    pub manual_label: String,
    pub manual_hint: String,
    pub manual_aria: String,
    pub manual_err_title: String,
    pub err_manual_no_x: String,
    pub err_manual_line_fmt: String,
    pub err_manual_deriv_fmt: String,
    pub err_manual_mark_fmt: String,
    pub err_manual_values_fmt: String,
}

/// Right-hand tool panes: Batch Convert, Equation Numbering, and Accessibility.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolsMessages {
    pub back_to_library: String,
    pub convert_title: String,
    pub convert_desc: String,
    pub convert_stat_mathtype: String,
    pub convert_stat_eq3: String,
    pub convert_stat_images: String,
    pub convert_stat_latex: String,
    pub convert_stat_omml: String,
    pub convert_chk_vni: String,
    pub convert_chk_keep: String,
    pub convert_chk_dollar_latex: String,
    pub convert_chk_reverse_omml: String,
    pub convert_chk_ocr: String,
    pub convert_running: String,
    pub convert_paused: String,
    pub convert_done: String,
    pub convert_ready: String,
    pub convert_no_items: String,
    pub convert_status_done: String,
    pub convert_status_review: String,
    pub convert_status_pending: String,
    pub convert_btn_pause: String,
    pub convert_btn_start: String,
    pub convert_btn_restart: String,
    pub convert_btn_view_fmt: String,
    pub convert_btn_rescan: String,
    pub convert_rescan_tip: String,
    pub convert_empty_title: String,
    pub convert_empty_desc: String,
    pub convert_status_selected_fmt: String,
    pub convert_status_confirmed_fmt: String,
    pub convert_status_paused: String,
    pub convert_status_complete_fmt: String,
    pub convert_status_progress_fmt: String,
    pub convert_status_viewing_fmt: String,
    pub convert_status_rescan_empty: String,
    pub convert_status_rescan_found_fmt: String,
    pub convert_no_file: String,
    pub convert_path_placeholder: String,
    pub convert_path_aria: String,
    pub convert_btn_choose_file: String,
    pub convert_btn_scan: String,
    pub convert_btn_convert_omml: String,
    pub convert_btn_convert_latex: String,
    pub convert_btn_open_output: String,
    pub convert_btn_reveal_output: String,
    pub convert_btn_load_latex: String,
    pub convert_load_latex_tip: String,
    pub convert_picker_prompt: String,
    pub convert_empty_no_file_title: String,
    pub convert_empty_no_file_desc: String,
    pub convert_err_invalid_ext: String,
    pub convert_err_not_found_fmt: String,
    pub convert_err_nothing_eligible: String,
    pub convert_scanning: String,
    pub convert_converting: String,
    pub convert_converting_latex: String,
    pub convert_output_saved_fmt: String,
    pub convert_summary_fmt: String,
    pub convert_kind_mathtype: String,
    pub convert_kind_eq3: String,
    pub convert_kind_image: String,
    pub convert_kind_latex: String,
    pub numbers_title: String,
    pub numbers_format_label: String,
    pub numbers_tog_chapter: String,
    pub numbers_tog_right: String,
    pub numbers_tog_auto: String,
    pub numbers_doc_list: String,
    pub numbers_status_editing: String,
    pub numbers_page_fmt: String,
    pub numbers_insert_ref: String,
    pub numbers_eq_fmt: String,
    pub numbers_choose_ref_fmt: String,
    pub numbers_ref_list_aria: String,
    pub numbers_preview_before: String,
    pub numbers_preview_with: String,
    pub numbers_preview_after: String,
    pub a11y_title: String,
    pub a11y_read_aloud: String,
    pub a11y_play: String,
    pub a11y_pause: String,
    pub a11y_speed_aria_fmt: String,
    pub a11y_speed_tip_fmt: String,
    pub a11y_lang_aria: String,
    pub a11y_lang_vi: String,
    pub a11y_lang_en: String,
    pub a11y_alt_text: String,
    pub a11y_alt_placeholder: String,
    pub a11y_alt_input_aria: String,
    pub a11y_auto_gen_note: String,
    pub a11y_auto_gen_aria: String,
    pub a11y_chk_auto_attach: String,
    pub a11y_btn_apply_all: String,
    pub a11y_status_paused: String,
    pub a11y_status_empty: String,
    pub a11y_status_reading: String,
    pub a11y_status_finished: String,
    pub a11y_status_speed_fmt: String,
    pub a11y_status_regenerated: String,
    pub a11y_status_applied_all_fmt: String,
    pub a11y_status_saved: String,
}

/// Template categories shown in the Save Template dialog.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveGroupsMessages {
    pub calculus: String,
    pub algebra: String,
    pub matrix: String,
    pub physics: String,
    pub chemistry: String,
    pub other: String,
}

impl SaveGroupsMessages {
    /// Returns all 6 localized category labels in display order.
    #[must_use]
    pub fn as_array(&self) -> [&str; 6] {
        [
            &self.calculus,
            &self.algebra,
            &self.matrix,
            &self.physics,
            &self.chemistry,
            &self.other,
        ]
    }
}

/// All 18 localized keyboard shortcut descriptions.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShortcutItemMessages {
    pub fraction: String,
    pub superscript: String,
    pub subscript: String,
    pub next_slot: String,
    pub prev_slot: String,
    pub command_suggestions: String,
    pub undo: String,
    pub insert_doc: String,
    pub update_eq: String,
    pub read_word: String,
    pub copy_omml: String,
    pub save_template: String,
    pub search_symbols: String,
    pub view_2d: String,
    pub view_omml: String,
    pub view_mathml: String,
    pub view_graph: String,
    pub collapse_ribbon: String,
}

/// Modal dialogs: Save Template, OCR / Handwriting, Welcome, and Shortcuts.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogsMessages {
    pub save_title: String,
    pub save_empty_preview: String,
    pub save_name_label: String,
    pub save_name_placeholder: String,
    pub save_group_label: String,
    pub save_group_aria: String,
    pub save_chk_latex: String,
    pub save_chk_pin: String,
    pub save_groups: SaveGroupsMessages,
    pub ocr_title: String,
    pub ocr_tab_image: String,
    pub ocr_tab_handwriting: String,
    pub ocr_hint: String,
    pub ocr_drop_hint: String,
    pub ocr_drop_sub: String,
    pub ocr_btn_scan_sample: String,
    pub ocr_btn_paste_clipboard: String,
    pub ocr_pad_hint: String,
    pub ocr_scanning_title: String,
    pub ocr_scanning_hint: String,
    pub ocr_tool_pen: String,
    pub ocr_tool_eraser: String,
    pub ocr_tool_undo: String,
    pub ocr_tool_select: String,
    pub ocr_clear_all: String,
    pub ocr_clear_all_aria: String,
    pub ocr_result_label: String,
    pub ocr_result_empty: String,
    pub ocr_latex_placeholder: String,
    pub ocr_confidence_high: String,
    pub ocr_confidence_medium: String,
    pub ocr_alternatives_label: String,
    pub ocr_btn_insert: String,
    pub ocr_status_inserted: String,
    pub welcome_title: String,
    pub welcome_subtitle: String,
    pub welcome_card1_title: String,
    pub welcome_card1_desc: String,
    pub welcome_card2_title: String,
    pub welcome_card2_desc: String,
    pub welcome_card3_title: String,
    pub welcome_card3_desc: String,
    pub welcome_default_app: String,
    pub welcome_typing_mode: String,
    pub welcome_language: String,
    pub welcome_btn_shortcuts: String,
    pub welcome_btn_start: String,
    pub shortcuts_title: String,
    pub circuit_title: String,
    pub circuit_copy: String,
    pub circuit_copied: String,
    pub circuit_hint: String,
    pub circuit_series: String,
    pub circuit_parallel: String,
    pub circuit_measure: String,
    pub circuit_rheostat: String,
    pub circuit_rlc: String,
    pub circuit_lc: String,
    pub mech_simple_pendulum: String,
    pub mech_hanging_spring: String,
    pub mech_horizontal_spring: String,
    pub mech_double_pendulum: String,
    pub mech_fixed_pulley: String,
    pub mech_movable_pulley: String,
    pub mech_atwood: String,
    pub mech_incline: String,
    pub subject_circuit: String,
    pub subject_mechanics: String,
    pub subject_optics: String,
    pub subject_waves: String,
    pub circuit_part_diode: String,
    pub circuit_part_led: String,
    pub circuit_part_fuse: String,
    pub circuit_part_motor: String,
    pub circuit_part_galvanometer: String,
    pub part_spring: String,
    pub part_force: String,
    pub part_ray: String,
    pub part_lens: String,
    pub part_diverging_lens: String,
    pub part_mirror: String,
    pub part_text: String,
    pub opt_converging: String,
    pub opt_diverging: String,
    pub opt_mirror: String,
    pub opt_refraction: String,
    pub wave_transverse: String,
    pub wave_standing: String,
    pub subject_fields: String,
    pub opt_prism: String,
    pub opt_concave: String,
    pub em_point_charges: String,
    pub em_dipole: String,
    pub em_uniform: String,
    pub em_wire: String,
    pub em_transformer: String,
    pub circuit_part_hop: String,
    pub fig_labels: String,
    pub fig_labels_tip: String,
    pub fig_angle: String,
    pub fig_mirror: String,
    pub text_label: String,
    pub circuit_part_resistor: String,
    pub circuit_part_rheostat: String,
    pub circuit_part_lamp: String,
    pub circuit_part_battery: String,
    pub circuit_part_ac: String,
    pub circuit_part_switch: String,
    pub circuit_part_ammeter: String,
    pub circuit_part_voltmeter: String,
    pub circuit_part_capacitor: String,
    pub circuit_part_inductor: String,
    pub circuit_dot: String,
    pub circuit_tools: String,
    pub circuit_tool_select: String,
    pub circuit_tool_wire: String,
    pub circuit_parts: String,
    pub circuit_templates: String,
    pub circuit_label: String,
    pub circuit_rotate: String,
    pub circuit_flip: String,
    pub circuit_longer: String,
    pub circuit_shorter: String,
    pub circuit_delete: String,
    pub circuit_undo: String,
    pub circuit_clear: String,
    pub circuit_new: String,
    pub circuit_copy_svg: String,
    pub circuit_no_selection: String,
    pub shortcuts_search_placeholder: String,
    pub shortcuts_empty_title: String,
    pub shortcuts_empty_desc_fmt: String,
    pub shortcuts_col_edit: String,
    pub shortcuts_col_insert: String,
    pub shortcuts_col_view: String,
    pub shortcuts_items: ShortcutItemMessages,
}

/// Visual AST cursor breadcrumb node/slot names.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BreadcrumbsMessages {
    pub root: String,
    pub fraction: String,
    pub numerator: String,
    pub denominator: String,
    pub radical: String,
    pub radical_index: String,
    pub superscript: String,
    pub subscript: String,
    pub integral: String,
    pub big_operator: String,
    pub lower_limit: String,
    pub upper_limit: String,
    pub body: String,
    pub delimiter: String,
    pub matrix: String,
    pub row: String,
    pub enclosure: String,
    pub stacked: String,
    pub colored: String,
    pub labeled_arrow: String,
    pub above: String,
    pub below: String,
}

/// Status bar and transient notification strings.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusMessages {
    pub ready: String,
    pub parsing: String,
    pub copied_fmt: String,
    pub copied_graph_svg: String,
    pub exported_fmt: String,
    pub exported_graph_fmt: String,
    pub saved_template: String,
    pub saved_template_fmt: String,
    pub deleted_template: String,
    pub cleared_history: String,
    pub inserted_ref_fmt: String,
    pub updated_alt_text: String,
    pub no_equations_converted: String,
    pub no_placeholder: String,
    pub vni_none: String,
    pub vni_converted: String,
    pub cleared_equation: String,
    pub graph_svg_prepared_fmt: String,
    pub inserting_omml_fmt: String,
    pub inserted_into_fmt: String,
    pub updating_office_fmt: String,
    pub updated_office_fmt: String,
    pub read_from_host_fmt: String,
    pub read_empty_selection_fmt: String,
    pub read_from_clipboard: String,
    pub read_clipboard_invalid: String,
    pub read_both_failed: String,
    pub exported_snippets_fmt: String,
    pub import_clipboard_empty: String,
    pub imported_snippets_fmt: String,
}

fn load_catalog(raw: &str) -> Messages {
    serde_json::from_str(raw).unwrap_or_default()
}

fn flatten_json_object(
    prefix: &str,
    value: &serde_json::Value,
    out: &mut BTreeMap<String, String>,
) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let next_key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_json_object(&next_key, v, out);
            }
        }
        serde_json::Value::String(text) => {
            out.insert(prefix.to_owned(), text.clone());
        }
        _ => {}
    }
}

fn load_flat_catalog(raw: &str) -> BTreeMap<String, String> {
    let mut flat = BTreeMap::new();
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) {
        flatten_json_object("", &value, &mut flat);
    }
    flat
}

fn flat_catalog(locale: Locale) -> &'static BTreeMap<String, String> {
    match locale {
        Locale::Vi => VI_FLAT.get_or_init(|| load_flat_catalog(VI_JSON)),
        Locale::En => EN_FLAT.get_or_init(|| load_flat_catalog(EN_JSON)),
    }
}

/// Returns the static strongly typed translation catalog for `locale`.
///
/// The embedded JSON catalog is deserialized once per locale and cached in a [`OnceLock`].
#[must_use]
pub fn messages(locale: Locale) -> &'static Messages {
    match locale {
        Locale::Vi => VI_MESSAGES.get_or_init(|| load_catalog(VI_JSON)),
        Locale::En => EN_MESSAGES.get_or_init(|| load_catalog(EN_JSON)),
    }
}

/// Dynamic dot-key lookup (e.g. `t(Locale::Vi, "common.save")`).
///
/// Returns the key itself as a safe fallback if `key` is not present in the catalog.
#[must_use]
pub fn t(locale: Locale, key: &str) -> &str {
    flat_catalog(locale).get(key).map_or(key, String::as_str)
}

/// Dynamic dot-key lookup with `{name}` placeholder substitution.
#[must_use]
pub fn tf(locale: Locale, key: &str, args: &[(&str, &str)]) -> String {
    fmt(t(locale, key), args)
}

/// Substitutes `{name}` placeholders in `template` using `args` in a single pass.
///
/// Unknown placeholders and literal LaTeX braces (such as `{}` or `\text{...}`) are
/// preserved verbatim.
#[must_use]
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    if args.is_empty() || !template.contains('{') {
        return template.to_owned();
    }

    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;

    while let Some(open_idx) = rest.find('{') {
        out.push_str(&rest[..open_idx]);
        let after_open = &rest[open_idx + 1..];

        if let Some(close_idx) = after_open.find('}') {
            let candidate = &after_open[..close_idx];
            if !candidate.contains('{')
                && let Some(&(_, value)) = args.iter().find(|&&(k, _)| k == candidate)
            {
                out.push_str(value);
                rest = &after_open[close_idx + 1..];
                continue;
            }
        }

        out.push('{');
        rest = after_open;
    }

    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::{EN_JSON, Locale, Messages, VI_JSON, flatten_json_object, fmt, messages, t, tf};

    fn extract_placeholders(text: &str) -> BTreeSet<String> {
        let mut placeholders = BTreeSet::new();
        let mut rest = text;
        while let Some(open_idx) = rest.find('{') {
            let after_open = &rest[open_idx + 1..];
            if let Some(close_idx) = after_open.find('}') {
                let candidate = &after_open[..close_idx];
                if !candidate.is_empty()
                    && candidate
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                {
                    placeholders.insert(candidate.to_owned());
                    rest = &after_open[close_idx + 1..];
                    continue;
                }
            }
            rest = after_open;
        }
        placeholders
    }

    fn parse_flat_strict(raw: &str) -> BTreeMap<String, String> {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
            panic!("locale JSON must be valid JSON");
        };
        let mut flat = BTreeMap::new();
        flatten_json_object("", &value, &mut flat);
        flat
    }

    #[test]
    fn default_locale_is_vietnamese() {
        assert_eq!(Locale::default(), Locale::Vi);
        assert_eq!(Locale::Vi.code(), "vi");
        assert_eq!(Locale::En.code(), "en");
        assert_eq!(Locale::Vi.short_label(), "VI");
        assert_eq!(Locale::En.short_label(), "EN");
        assert_eq!(Locale::Vi.native_name(), "Tiếng Việt");
        assert_eq!(Locale::En.native_name(), "English");
        assert_eq!(Locale::Vi.toggle(), Locale::En);
        assert_eq!(Locale::En.toggle(), Locale::Vi);
        assert_eq!(Locale::from_code("vi-VN"), Some(Locale::Vi));
        assert_eq!(Locale::from_code("EN_US"), Some(Locale::En));
        assert_eq!(Locale::from_code("fr"), None);
    }

    #[test]
    fn both_json_catalogs_deserialize_cleanly() {
        let vi = match serde_json::from_str::<Messages>(VI_JSON) {
            Ok(catalog) => catalog,
            Err(err) => panic!("vi.json failed to deserialize: {err}"),
        };
        let en = match serde_json::from_str::<Messages>(EN_JSON) {
            Ok(catalog) => catalog,
            Err(err) => panic!("en.json failed to deserialize: {err}"),
        };

        assert_eq!(messages(Locale::Vi), &vi);
        assert_eq!(messages(Locale::En), &en);
        assert_eq!(messages(Locale::Vi).common.save, "Lưu");
        assert_eq!(messages(Locale::En).common.save, "Save");
        assert_eq!(messages(Locale::Vi).dialogs.save_groups.as_array().len(), 6);
        assert_eq!(messages(Locale::En).dialogs.save_groups.as_array().len(), 6);
    }

    #[test]
    fn vi_and_en_have_identical_keys_and_placeholders_and_no_empty_strings() {
        let vi_map = parse_flat_strict(VI_JSON);
        let en_map = parse_flat_strict(EN_JSON);

        let vi_keys: BTreeSet<&String> = vi_map.keys().collect();
        let en_keys: BTreeSet<&String> = en_map.keys().collect();

        let missing_in_en: Vec<&String> = vi_keys.difference(&en_keys).copied().collect();
        let missing_in_vi: Vec<&String> = en_keys.difference(&vi_keys).copied().collect();
        assert!(
            missing_in_en.is_empty(),
            "keys present in vi.json but missing in en.json: {missing_in_en:?}"
        );
        assert!(
            missing_in_vi.is_empty(),
            "keys present in en.json but missing in vi.json: {missing_in_vi:?}"
        );
        assert!(
            vi_map.len() > 250,
            "expected comprehensive catalog, got {} keys",
            vi_map.len()
        );

        for (key, vi_val) in &vi_map {
            assert!(
                !vi_val.trim().is_empty(),
                "vi.json key '{key}' must not be empty"
            );
            let Some(en_val) = en_map.get(key) else {
                panic!("en.json missing key '{key}'");
            };
            assert!(
                !en_val.trim().is_empty(),
                "en.json key '{key}' must not be empty"
            );

            let vi_ph = extract_placeholders(vi_val);
            let en_ph = extract_placeholders(en_val);
            assert_eq!(
                vi_ph, en_ph,
                "placeholder mismatch for key '{key}': vi={vi_ph:?} vs en={en_ph:?}"
            );
        }
    }

    #[test]
    fn dynamic_lookup_and_formatting_work() {
        assert_eq!(t(Locale::Vi, "common.close"), "Đóng");
        assert_eq!(t(Locale::En, "common.close"), "Close");
        assert_eq!(t(Locale::Vi, "dialogs.shortcuts_items.fraction"), "Phân số");
        assert_eq!(
            t(Locale::En, "dialogs.shortcuts_items.fraction"),
            "Fraction"
        );
        assert_eq!(t(Locale::Vi, "nonexistent.key"), "nonexistent.key");

        assert_eq!(
            tf(Locale::Vi, "actions.insert_into_fmt", &[("host", "Word")]),
            "Chèn vào Word"
        );
        assert_eq!(
            tf(
                Locale::En,
                "actions.insert_into_fmt",
                &[("host", "PowerPoint")]
            ),
            "Insert into PowerPoint"
        );
        assert_eq!(
            fmt(
                &messages(Locale::Vi).chrome.theme_tooltip_fmt,
                &[
                    ("current", &messages(Locale::Vi).chrome.theme_light),
                    ("next", &messages(Locale::Vi).chrome.theme_dark),
                ],
            ),
            "Giao diện: Sáng (bấm để chuyển sang Tối)"
        );
        // Literal LaTeX braces are untouched by formatting.
        assert_eq!(
            fmt(r"Trong \text{...} cho {host}", &[("host", "Word")]),
            r"Trong \text{...} cho Word"
        );
        // Single-pass prevents double substitution if a value itself contains `{other}`.
        assert_eq!(
            fmt("{a} -> {b}", &[("a", "{b}"), ("b", "done")]),
            "{b} -> done"
        );
    }
}
