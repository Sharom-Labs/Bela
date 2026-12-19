//! The code printers' settings, and the instance tables the printers read
//! (`known_functions`, `known_constants`, `reserved_words`).

use std::sync::Arc;

use crate::display::PrintOrder;
use crate::expr::Expr;

/// A table shared between copies of the settings until one changes it
/// (copy on write): the settings are copied for every printer call, and
/// their tables have hundreds of entries.
#[derive(Debug, PartialEq, Eq)]
pub struct Shared<T>(Arc<Vec<T>>);

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared(Arc::clone(&self.0))
    }
}

impl<T> Default for Shared<T> {
    fn default() -> Self {
        Shared(Arc::new(Vec::new()))
    }
}

impl<T> From<Vec<T>> for Shared<T> {
    fn from(v: Vec<T>) -> Self {
        Shared(Arc::new(v))
    }
}

impl<T> FromIterator<T> for Shared<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Shared(Arc::new(iter.into_iter().collect()))
    }
}

impl<T> std::ops::Deref for Shared<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T: Clone> std::ops::DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        Arc::make_mut(&mut self.0)
    }
}

/// An entry of `known_functions`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Known {
    /// The name the function prints as.
    Name(String),
    /// A list of `(condition, function)` pairs, which the bindings
    /// evaluate (see [`super::Ask::Known`]).
    Conditional,
}

/// A code printer's settings (`_settings`) and the instance attributes
/// that act as settings.
#[derive(Clone, Debug)]
pub struct CodeSettings {
    pub order: PrintOrder,
    /// `full_prec`: None is "auto".
    pub full_prec: Option<bool>,
    /// `precision`: the digits number symbols are evaluated to.
    pub precision: i64,
    pub inline: bool,
    pub human: bool,
    /// `strict`, resolved (None means `human`).
    pub strict: bool,
    pub allow_unknown_functions: bool,
    pub error_on_reserved: bool,
    pub reserved_word_suffix: String,
    pub fully_qualified_modules: bool,
    pub contract: bool,
    pub indexed_layouts: Vec<super::indexed::Layout>,
    /// The instance's `known_functions` (the class table updated with
    /// `user_functions`).
    pub known_functions: Shared<(String, Known)>,
    /// The instance's `known_constants`.
    pub known_constants: Shared<(String, String)>,
    /// The instance's `reserved_words`.
    pub reserved_words: Shared<String>,
    /// The instance's `language` (for the "Not supported in" comment).
    pub language: String,
    /// `dereference`: symbols printed as `(*name)`.
    pub dereference: Vec<Expr>,
    /// The C printers' namespace (`_ns`, `std::` in C++).
    pub ns: String,
    /// The C printers' `standard` (`C89`, `C++11`, ...).
    pub standard: String,
    /// The C printers' `math_macros`: expressions printed as macros.
    pub math_macros: Shared<(Expr, String)>,
    /// The suffixes of the type `real` is an alias of: of the math
    /// functions (`sinf`), of the literals (`1.0F`) and of the math macros
    /// (`M_PIl`).
    pub func_suffix: String,
    pub literal_suffix: String,
    pub macro_suffix: String,
    /// The `decimal_dig` of the type `real` is an alias of.
    pub decimal_dig: i64,
    /// The `type_macros` of the type `real` is an alias of, which printing
    /// a Float requires.
    pub float_macros: Vec<String>,
    /// The C and Fortran printers' type tables (`type_aliases`,
    /// `type_mappings`, ...).
    pub types: TypeTables,
    /// Fortran's `source_format` (`free`, else `fixed`), its `standard`
    /// and `name_mangling`.
    pub free_form: bool,
    pub fortran_standard: i64,
    pub name_mangling: bool,
    /// The GLSL printer's own settings.
    pub glsl: GlslSettings,
    /// The TensorFlow and PyTorch printers' own settings.
    pub tensor: TensorSettings,
}

/// A dict of the C and Fortran printers keyed by `Type`s, in order.
pub type TypeMap<V> = Vec<(Expr, V)>;

/// The type tables of the C and Fortran printers: SymPy's class
/// attributes `type_aliases`, `type_mappings`, ... updated with the
/// printer's settings.
#[derive(Clone, Debug, Default)]
pub struct TypeTables {
    pub aliases: TypeMap<Expr>,
    /// The type names (a `str` value, else its `str`).
    pub mappings: TypeMap<String>,
    pub headers: TypeMap<Vec<String>>,
    pub macros: TypeMap<Vec<String>>,
    pub func_suffixes: TypeMap<String>,
    pub literal_suffixes: TypeMap<String>,
    pub math_macro_suffixes: TypeMap<String>,
    /// Fortran's `type_modules`: `(module, name)` pairs.
    pub modules: TypeMap<Vec<(String, String)>>,
}

/// `d.get(key)`.
pub fn lookup<'a, V>(map: &'a TypeMap<V>, key: &Expr) -> Option<&'a V> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `dict(d, **update)`: `update`'s entries replace or follow `d`'s.
pub fn update<V>(map: &mut TypeMap<V>, items: impl IntoIterator<Item = (Expr, V)>) {
    for (k, v) in items {
        match map.iter_mut().find(|(k2, _)| *k2 == k) {
            Some(slot) => slot.1 = v,
            None => map.push((k, v)),
        }
    }
}

impl TypeTables {
    /// `type_aliases.get(t, t)`.
    pub fn alias(&self, t: &Expr) -> Expr {
        lookup(&self.aliases, t)
            .cloned()
            .unwrap_or_else(|| t.clone())
    }
}

/// The instance attributes of SymPy's `TensorflowPrinter` and
/// `TorchPrinter` that act as settings.
#[derive(Clone, Debug, Default)]
pub struct TensorSettings {
    /// `tensorflow_version` or `torch_version` (None when not given and
    /// the library isn't installed).
    pub version: Option<String>,
    /// `TorchPrinter.requires_grad`.
    pub requires_grad: bool,
    /// `TorchPrinter.dtype`.
    pub dtype: String,
}

/// The settings of SymPy's `GLSLPrinter`.
#[derive(Clone, Debug)]
pub struct GlslSettings {
    pub use_operators: bool,
    /// `zero`, as `self._print(zero)` prints it.
    pub zero: String,
    pub mat_nested: bool,
    pub mat_separator: String,
    pub mat_transpose: bool,
    pub array_type: String,
    pub glsl_types: bool,
}

impl Default for GlslSettings {
    fn default() -> Self {
        GlslSettings {
            use_operators: true,
            zero: "0.0".into(),
            mat_nested: false,
            mat_separator: ",\n".into(),
            mat_transpose: false,
            array_type: "float".into(),
            glsl_types: true,
        }
    }
}

impl Default for CodeSettings {
    fn default() -> Self {
        CodeSettings {
            order: PrintOrder::Default,
            full_prec: None,
            precision: 17,
            inline: false,
            human: true,
            strict: true,
            allow_unknown_functions: false,
            error_on_reserved: false,
            reserved_word_suffix: "_".into(),
            fully_qualified_modules: true,
            contract: true,
            indexed_layouts: Vec::new(),
            known_functions: Shared::default(),
            known_constants: Shared::default(),
            reserved_words: Shared::default(),
            language: String::new(),
            dereference: Vec::new(),
            ns: String::new(),
            standard: String::new(),
            math_macros: Shared::default(),
            func_suffix: String::new(),
            literal_suffix: String::new(),
            macro_suffix: String::new(),
            decimal_dig: 17,
            float_macros: Vec::new(),
            types: TypeTables::default(),
            free_form: false,
            fortran_standard: 77,
            name_mangling: true,
            glsl: GlslSettings::default(),
            tensor: TensorSettings::default(),
        }
    }
}

impl CodeSettings {
    /// `known_functions[name]`.
    pub fn known(&self, name: &str) -> Option<&Known> {
        self.known_functions
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    }

    /// `known_constants[name]`.
    pub fn constant(&self, name: &str) -> Option<&str> {
        self.known_constants
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// `dict.update` of `known_functions`.
    pub fn update_known(&mut self, items: impl IntoIterator<Item = (String, Known)>) {
        for (k, v) in items {
            match self.known_functions.iter_mut().find(|(k2, _)| *k2 == k) {
                Some(slot) => slot.1 = v,
                None => self.known_functions.push((k, v)),
            }
        }
    }

    /// `dict.update` of `known_constants`.
    pub fn update_constants(&mut self, items: impl IntoIterator<Item = (String, String)>) {
        for (k, v) in items {
            match self.known_constants.iter_mut().find(|(k2, _)| *k2 == k) {
                Some(slot) => slot.1 = v,
                None => self.known_constants.push((k, v)),
            }
        }
    }
}
