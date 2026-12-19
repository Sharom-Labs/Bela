//! The settings of SymPy's `PrettyPrinter`.

use crate::display::settings::PrintOrder;

/// SymPy's `PrettyPrinter._default_settings`, resolved.
#[derive(Clone, Debug)]
pub struct PrettySettings {
    pub order: PrintOrder,
    /// `full_prec`: None is `"auto"` (full precision at the top level).
    pub full_prec: Option<bool>,
    /// `use_unicode`: None follows `pretty_use_unicode()`.
    pub use_unicode: Option<bool>,
    pub wrap_line: bool,
    /// `num_columns`: None reads the terminal width.
    pub num_columns: Option<i64>,
    pub use_unicode_sqrt_char: bool,
    pub root_notation: bool,
    /// `mat_symbol_style == "bold"`.
    pub mat_symbol_bold: bool,
    /// `imaginary_unit == "j"`.
    pub imaginary_unit_j: bool,
    pub perm_cyclic: bool,
}

impl Default for PrettySettings {
    fn default() -> PrettySettings {
        PrettySettings {
            order: PrintOrder::Default,
            full_prec: None,
            use_unicode: None,
            wrap_line: true,
            num_columns: None,
            use_unicode_sqrt_char: true,
            root_notation: true,
            mat_symbol_bold: false,
            imaginary_unit_j: false,
            perm_cyclic: true,
        }
    }
}
