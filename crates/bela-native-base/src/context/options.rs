//! Evaluation parameters and sympification options.

use crate::value::Value;

/// SymPy's per-thread `global_parameters`, read from the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    pub distribute: bool,
    pub exp_is_pow: bool,
}

impl Params {
    pub fn current() -> Params {
        Params {
            distribute: bela_core::parameters::distribute(),
            exp_is_pow: bela_core::parameters::exp_is_pow(),
        }
    }
}

/// The options of `sympify` (`locals` as given; the flags by truth).
#[derive(Clone, Debug)]
pub struct SympifyOptions {
    pub locals: Value,
    pub convert_xor: bool,
    pub strict: bool,
    pub rational: bool,
    /// None: the thread's `evaluate` parameter.
    pub evaluate: Option<bool>,
}

impl Default for SympifyOptions {
    fn default() -> Self {
        SympifyOptions {
            locals: Value::None,
            convert_xor: true,
            strict: false,
            rational: false,
            evaluate: None,
        }
    }
}

// prep-N12: generic option-bag lookup shared by untouched readers.
/// The keyword `name` of an option bag.
pub fn option<'a>(kwargs: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    kwargs.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}
