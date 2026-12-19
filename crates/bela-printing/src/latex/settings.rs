//! The settings of SymPy's `LatexPrinter`, with the values its
//! `__init__` derives from them (`mul_symbol_latex`, `imaginary_unit_latex`,
//! ...).

use crate::display::settings::PrintOrder;
use crate::expr::Expr;

/// The `mode` setting: how the whole output is delimited.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Plain,
    Inline,
    Equation,
    EquationStar,
}

impl Mode {
    /// The mode named `name`, if it is one of SymPy's.
    pub fn from_name(name: &str) -> Option<Mode> {
        Some(match name {
            "plain" => Mode::Plain,
            "inline" => Mode::Inline,
            "equation" => Mode::Equation,
            "equation*" => Mode::EquationStar,
            _ => return None,
        })
    }
}

/// The `inv_trig_style` setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InvTrig {
    /// `asin` (and any value SymPy doesn't know).
    #[default]
    Abbreviated,
    /// `arcsin`.
    Full,
    /// `sin^{-1}`.
    Power,
}

/// The `decimal_separator` setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DecimalSeparator {
    #[default]
    Period,
    Comma,
    /// Another value: printing a list, tuple or set raises
    /// `ValueError('Unknown Decimal Separator')`.
    Unknown,
}

/// SymPy's `LatexPrinter._default_settings`, resolved as its `__init__`
/// resolves them.
#[derive(Clone, Debug)]
pub struct LatexSettings {
    pub order: PrintOrder,
    pub full_prec: bool,
    pub fold_frac_powers: bool,
    pub fold_func_brackets: bool,
    /// `fold_short_frac`, which defaults to true in inline mode.
    pub fold_short_frac: bool,
    pub inv_trig_style: InvTrig,
    pub itex: bool,
    pub ln_notation: bool,
    pub long_frac_ratio: Option<f64>,
    /// `mat_delim`: `[`, `(` or empty.
    pub mat_delim: String,
    pub mat_str: Option<String>,
    pub mode: Mode,
    /// `mul_symbol_latex`: the product separator.
    pub mul_symbol: String,
    /// `mul_symbol_latex_numbers`: the separator between two numbers.
    pub mul_symbol_numbers: String,
    /// `symbol_names`: symbols printed as the given strings.
    pub symbol_names: Vec<(Expr, String)>,
    pub root_notation: bool,
    /// `mat_symbol_style`: `plain` or `bold`.
    pub mat_symbol_style: String,
    /// `imaginary_unit_latex`.
    pub imaginary_unit: String,
    pub gothic_re_im: bool,
    pub decimal_separator: DecimalSeparator,
    pub perm_cyclic: bool,
    pub parenthesize_super: bool,
    /// `min` and `max`: mpmath's `min_fixed` and `max_fixed`.
    pub min_fixed: Option<i64>,
    pub max_fixed: Option<i64>,
    /// `diff_operator_latex`.
    pub diff_operator: String,
    /// `adjoint_style`, as LaTeX (`\dagger`, `\ast`, `\mathsf{H}`).
    pub adjoint_style: String,
    pub disable_split_super_sub: bool,
}

impl Default for LatexSettings {
    fn default() -> LatexSettings {
        LatexSettings {
            order: PrintOrder::Default,
            full_prec: false,
            fold_frac_powers: false,
            fold_func_brackets: false,
            fold_short_frac: false,
            inv_trig_style: InvTrig::Abbreviated,
            itex: false,
            ln_notation: false,
            long_frac_ratio: None,
            mat_delim: "[".into(),
            mat_str: None,
            mode: Mode::Plain,
            mul_symbol: " ".into(),
            mul_symbol_numbers: r" \cdot ".into(),
            symbol_names: Vec::new(),
            root_notation: true,
            mat_symbol_style: "plain".into(),
            imaginary_unit: "i".into(),
            gothic_re_im: false,
            decimal_separator: DecimalSeparator::Period,
            perm_cyclic: true,
            parenthesize_super: true,
            min_fixed: None,
            max_fixed: None,
            diff_operator: "d".into(),
            adjoint_style: r"\dagger".into(),
            disable_split_super_sub: false,
        }
    }
}

/// The `mul_symbol` table of `LatexPrinter.__init__`.
fn mul_symbol_table(name: Option<&str>) -> Option<&'static str> {
    Some(match name {
        None => " ",
        Some("ldot") => r" \,.\, ",
        Some("dot") => r" \cdot ",
        Some("times") => r" \times ",
        _ => return None,
    })
}

/// `mul_symbol_latex` for the `mul_symbol` setting.
pub fn mul_symbol_latex(name: Option<&str>) -> String {
    match mul_symbol_table(name) {
        Some(s) => s.into(),
        None => name.unwrap_or_default().into(),
    }
}

/// `mul_symbol_latex_numbers` for the `mul_symbol` setting: a visible
/// separator between numbers, `\cdot` unless the symbol is one.
pub fn mul_symbol_latex_numbers(name: Option<&str>) -> String {
    let name = name.filter(|n| !n.is_empty()).unwrap_or("dot");
    if let Some(s) = mul_symbol_table(Some(name)) {
        return s.into();
    }
    // Python's str.strip(): whitespace at both ends.
    let stripped = name.trim_matches(|c: char| c.is_whitespace());
    if ["", " ", "\\", "\\,", "\\:", "\\;", "\\quad"].contains(&stripped) {
        r" \cdot ".into()
    } else {
        name.into()
    }
}

/// `imaginary_unit_latex` for the `imaginary_unit` setting.
pub fn imaginary_unit_latex(name: Option<&str>) -> String {
    match name {
        None | Some("i") => "i".into(),
        Some("ri") => r"\mathrm{i}".into(),
        Some("ti") => r"\text{i}".into(),
        Some("j") => "j".into(),
        Some("rj") => r"\mathrm{j}".into(),
        Some("tj") => r"\text{j}".into(),
        Some(s) => s.into(),
    }
}

/// `diff_operator_latex` for the `diff_operator` setting.
pub fn diff_operator_latex(name: Option<&str>) -> String {
    match name {
        None | Some("d") => "d".into(),
        Some("rd") => r"\mathrm{d}".into(),
        Some("td") => r"\text{d}".into(),
        Some(s) => s.into(),
    }
}

/// The LaTeX of the `adjoint_style` setting (`\dagger` for unknown
/// styles).
pub fn adjoint_style_latex(name: &str) -> String {
    match name {
        "star" => r"\ast".into(),
        "hermitian" => r"\mathsf{H}".into(),
        _ => r"\dagger".into(),
    }
}

/// The `inv_trig_style` named `name`.
pub fn inv_trig_style(name: Option<&str>) -> InvTrig {
    match name {
        Some("full") => InvTrig::Full,
        Some("power") => InvTrig::Power,
        _ => InvTrig::Abbreviated,
    }
}

/// The `decimal_separator` named `name`.
pub fn decimal_separator(name: Option<&str>) -> DecimalSeparator {
    match name {
        Some("period") => DecimalSeparator::Period,
        Some("comma") => DecimalSeparator::Comma,
        _ => DecimalSeparator::Unknown,
    }
}
