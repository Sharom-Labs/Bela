//! The settings of SymPy's MathML printers (`MathMLPrinterBase.
//! _default_settings`) that change what they print.

use crate::display::settings::PrintOrder;

/// The `mul_symbol` setting of the presentation printer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MulSymbol {
    /// None (or `'None'`): `&InvisibleTimes;`.
    #[default]
    Invisible,
    /// A string: `'times'`, `'dot'` and `'ldot'` name a symbol, any other
    /// is the symbol itself.
    Str(String),
    /// Not a string: `mathml_tag` of a product raises `TypeError`.
    Invalid,
}

/// The settings, resolved.
#[derive(Clone, Debug)]
pub struct MathmlSettings {
    pub order: PrintOrder,
    /// `order == 'old'`: the factors of a product print in `args` order.
    pub old_order: bool,
    pub fold_frac_powers: bool,
    /// `fold_short_frac` (None is false).
    pub fold_short_frac: bool,
    pub ln_notation: bool,
    /// `mat_delim`: `'['`, `''`, or anything else for parentheses.
    pub mat_delim: String,
    /// `mat_symbol_style == 'bold'`.
    pub mat_symbol_bold: bool,
    pub mul_symbol: MulSymbol,
    pub root_notation: bool,
    /// `mul_symbol_mathml_numbers`: between a float's mantissa and its
    /// power of ten.
    pub mul_symbol_numbers: String,
    pub disable_split_super_sub: bool,
}

impl Default for MathmlSettings {
    fn default() -> MathmlSettings {
        MathmlSettings {
            order: PrintOrder::Default,
            old_order: false,
            fold_frac_powers: false,
            fold_short_frac: false,
            ln_notation: false,
            mat_delim: "[".into(),
            mat_symbol_bold: false,
            mul_symbol: MulSymbol::Invisible,
            root_notation: true,
            mul_symbol_numbers: "&#xB7;".into(),
            disable_split_super_sub: false,
        }
    }
}
