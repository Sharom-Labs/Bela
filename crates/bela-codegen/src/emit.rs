//! C++ and Python source emitters for [`Program`]s.

use std::collections::BTreeSet;
use std::fmt::Write;

use bela_core::{Func, Node};

use crate::program::{Code, Program};

const PREC_SUM: u8 = 1;
const PREC_PRODUCT: u8 = 2;
const PREC_NEG: u8 = 3;
const PREC_ATOM: u8 = 4;

/// Options for [`to_cpp`].
#[derive(Clone, Debug)]
pub struct CppOptions {
    pub function_name: String,
    /// Scalar type. `None` emits a function template over `T`, which works
    /// with `double`, `float`, SIMD types and automatic-differentiation types.
    pub scalar: Option<String>,
}

impl Default for CppOptions {
    fn default() -> Self {
        CppOptions {
            function_name: "evaluate".into(),
            scalar: None,
        }
    }
}

/// Which math library emitted Python calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PyModule {
    /// The standard `math` module (scalars).
    #[default]
    Math,
    /// NumPy (works elementwise on arrays).
    Numpy,
}

/// Options for [`to_python`].
#[derive(Clone, Debug)]
pub struct PythonOptions {
    pub function_name: String,
    pub module: PyModule,
}

impl Default for PythonOptions {
    fn default() -> Self {
        PythonOptions {
            function_name: "evaluate".into(),
            module: PyModule::Math,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    Cpp { template: bool },
    Python(PyModule),
}

const CPP_KEYWORDS: &[&str] = &[
    "alignas",
    "alignof",
    "and",
    "asm",
    "auto",
    "bool",
    "break",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "constexpr",
    "continue",
    "default",
    "delete",
    "do",
    "double",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "mutable",
    "namespace",
    "new",
    "not",
    "nullptr",
    "operator",
    "or",
    "private",
    "protected",
    "public",
    "register",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "struct",
    "switch",
    "template",
    "this",
    "throw",
    "true",
    "try",
    "typedef",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "while",
    "xor",
];

const PY_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// Names that generated code itself uses.
const RESERVED: &[&str] = &[
    "in", "out", "inputs", "T", "np", "std", "math", "sqrt", "pow", "abs",
];

/// Identifier for each input: its symbol name when that's a usable
/// identifier, else `in_<i>`.
fn input_names(p: &Program) -> Vec<String> {
    let mut used = BTreeSet::new();
    p.inputs
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let Node::Symbol(s) = x.node() else {
                unreachable!("inputs are symbols")
            };
            let name = s.name();
            let valid = name
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !CPP_KEYWORDS.contains(&name)
                && !PY_KEYWORDS.contains(&name)
                && !RESERVED.contains(&name)
                && Func::from_name(name).is_none()
                && !is_temp_name(name);
            let chosen = if valid && !used.contains(name) {
                name.to_string()
            } else {
                format!("in_{i}")
            };
            used.insert(chosen.clone());
            chosen
        })
        .collect()
}

fn is_temp_name(s: &str) -> bool {
    s.strip_prefix('t')
        .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
        || s.strip_prefix("in_").is_some()
}

struct Emitter<'a> {
    lang: Lang,
    inputs: &'a [String],
    funcs: BTreeSet<&'static str>,
    /// Functions without a library equivalent, defined in the output.
    helpers: BTreeSet<&'static str>,
}

/// Definitions of the helper functions, for C++ and Python.
fn helper_source(lang: Lang, name: &str) -> &'static str {
    match (lang, name) {
        (Lang::Cpp { .. }, "bela_conjugate") => {
            "template <typename T> inline T bela_conjugate(T x) { return x; }\n"
        }
        (Lang::Cpp { .. }, "bela_cot") => {
            "template <typename T> inline T bela_cot(T x) { using std::tan; return T(1) / tan(x); }\n"
        }
        (Lang::Cpp { .. }, "bela_coth") => {
            "template <typename T> inline T bela_coth(T x) { using std::tanh; return T(1) / tanh(x); }\n"
        }
        // `acot(0)` is `pi/2`, also where the 0 is a -0.0, which `+ 0` makes a 0.
        (Lang::Cpp { .. }, "bela_acot") => {
            "template <typename T> inline T bela_acot(T x) { using std::atan; return atan(T(1) / (x + T(0))); }\n"
        }
        (Lang::Cpp { .. }, "bela_acoth") => {
            "template <typename T> inline T bela_acoth(T x) { using std::atanh; return atanh(T(1) / x); }\n"
        }
        (Lang::Cpp { .. }, "bela_sec") => {
            "template <typename T> inline T bela_sec(T x) { using std::cos; return T(1) / cos(x); }\n"
        }
        (Lang::Cpp { .. }, "bela_csc") => {
            "template <typename T> inline T bela_csc(T x) { using std::sin; return T(1) / sin(x); }\n"
        }
        (Lang::Cpp { .. }, "bela_sech") => {
            "template <typename T> inline T bela_sech(T x) { using std::cosh; return T(1) / cosh(x); }\n"
        }
        (Lang::Cpp { .. }, "bela_csch") => {
            "template <typename T> inline T bela_csch(T x) { using std::sinh; return T(1) / sinh(x); }\n"
        }
        (Lang::Cpp { .. }, "bela_asec") => {
            "template <typename T> inline T bela_asec(T x) { using std::acos; return acos(T(1) / x); }\n"
        }
        (Lang::Cpp { .. }, "bela_acsc") => {
            "template <typename T> inline T bela_acsc(T x) { using std::asin; return asin(T(1) / x); }\n"
        }
        (Lang::Cpp { .. }, "bela_asech") => {
            "template <typename T> inline T bela_asech(T x) { using std::acosh; return acosh(T(1) / x); }\n"
        }
        (Lang::Cpp { .. }, "bela_acsch") => {
            "template <typename T> inline T bela_acsch(T x) { using std::asinh; return asinh(T(1) / x); }\n"
        }
        (_, "_sec") => "def _sec(x):\n    return 1 / cos(x)\n",
        (_, "_csc") => "def _csc(x):\n    return 1 / sin(x)\n",
        (_, "_sech") => "def _sech(x):\n    return 1 / cosh(x)\n",
        (_, "_csch") => "def _csch(x):\n    return 1 / sinh(x)\n",
        (_, "_asec") => "def _asec(x):\n    return acos(1 / x)\n",
        (_, "_acsc") => "def _acsc(x):\n    return asin(1 / x)\n",
        (_, "_asech") => "def _asech(x):\n    return acosh(1 / x)\n",
        (_, "_acsch") => "def _acsch(x):\n    return asinh(1 / x)\n",
        (_, "_cot") => "def _cot(x):\n    return 1 / tan(x)\n",
        (_, "_acot") => "def _acot(x):\n    return atan(1 / x) if x else 2 * atan(1)\n",
        (_, "_acoth") => "def _acoth(x):\n    return atanh(1 / x)\n",
        (_, "_coth") => "def _coth(x):\n    return 1 / tanh(x)\n",
        (Lang::Cpp { .. }, "bela_frac") => {
            "template <typename T> inline T bela_frac(T x) { using std::floor; return x - floor(x); }\n"
        }
        (Lang::Cpp { .. }, "bela_mod") => {
            "template <typename T> inline T bela_mod(T x, T y) { using std::floor; return x - y * floor(x / y); }\n"
        }
        (_, "_frac") => "def _frac(x):\n    return x - floor(x)\n",
        (_, "_mod") => "def _mod(x, y):\n    return x % y\n",
        (Lang::Cpp { .. }, _) => {
            "template <typename T> inline T bela_sign(T x) { return T((T(0) < x) - (x < T(0))); }\n"
        }
        (_, "_re") => "def _re(x):\n    return x.real\n",
        (_, "_im") => "def _im(x):\n    return x.imag\n",
        (_, "_conjugate") => "def _conjugate(x):\n    return x.conjugate()\n",
        (_, "_arg") => "def _arg(x):\n    return atan2(x.imag, x.real)\n",
        _ => "def _sign(x):\n    return (x > 0) - (x < 0)\n",
    }
}

impl Emitter<'_> {
    fn prec(c: &Code) -> u8 {
        match c {
            Code::Sum { .. } => PREC_SUM,
            Code::Product { .. } => PREC_PRODUCT,
            Code::Neg(_) => PREC_NEG,
            Code::Const(v) if *v < 0.0 => PREC_NEG,
            _ => PREC_ATOM,
        }
    }

    fn wrap(&mut self, c: &Code, min: u8) -> String {
        let s = self.code(c);
        if Self::prec(c) < min {
            format!("({s})")
        } else {
            s
        }
    }

    fn constant(&self, v: f64) -> String {
        let lit = if v.is_nan() {
            match self.lang {
                Lang::Cpp { .. } => "std::numeric_limits<double>::quiet_NaN()".to_string(),
                Lang::Python(_) => "float('nan')".to_string(),
            }
        } else if v.is_infinite() {
            let s = if v > 0.0 { "" } else { "-" };
            match self.lang {
                Lang::Cpp { .. } => format!("{s}std::numeric_limits<double>::infinity()"),
                Lang::Python(_) => format!("float('{s}inf')"),
            }
        } else {
            format!("{v:?}")
        };
        match self.lang {
            Lang::Cpp { template: true } => format!("T({lit})"),
            _ => lit,
        }
    }

    fn func_name(&mut self, f: Func) -> String {
        match self.lang {
            Lang::Cpp { .. } => {
                let n = match f {
                    Func::Abs => "abs",
                    Func::Re => "real",
                    Func::Im => "imag",
                    Func::Ceiling => "ceil",
                    Func::Frac | Func::Mod => {
                        let h = if f == Func::Frac {
                            "bela_frac"
                        } else {
                            "bela_mod"
                        };
                        self.helpers.insert(h);
                        return h.to_string();
                    }
                    Func::Conjugate
                    | Func::Sign
                    | Func::Cot
                    | Func::Coth
                    | Func::Acot
                    | Func::Acoth
                    | Func::Sec
                    | Func::Csc
                    | Func::Sech
                    | Func::Csch
                    | Func::Asec
                    | Func::Acsc
                    | Func::Asech
                    | Func::Acsch => {
                        let h = match f {
                            Func::Sec => "bela_sec",
                            Func::Csc => "bela_csc",
                            Func::Sech => "bela_sech",
                            Func::Csch => "bela_csch",
                            Func::Asec => "bela_asec",
                            Func::Acsc => "bela_acsc",
                            Func::Asech => "bela_asech",
                            Func::Acsch => "bela_acsch",
                            Func::Sign => "bela_sign",
                            Func::Cot => "bela_cot",
                            Func::Coth => "bela_coth",
                            Func::Acot => "bela_acot",
                            Func::Acoth => "bela_acoth",
                            _ => "bela_conjugate",
                        };
                        self.helpers.insert(h);
                        return h.to_string();
                    }
                    _ => f.name(),
                };
                self.funcs.insert(n);
                n.to_string()
            }
            Lang::Python(PyModule::Math) => {
                match f {
                    Func::Abs => return "abs".into(),
                    Func::Ceiling => {
                        self.funcs.insert("ceil");
                        return "ceil".into();
                    }
                    Func::Frac => {
                        self.funcs.insert("floor");
                        self.helpers.insert("_frac");
                        return "_frac".into();
                    }
                    Func::Mod => {
                        self.helpers.insert("_mod");
                        return "_mod".into();
                    }
                    Func::Re
                    | Func::Im
                    | Func::Conjugate
                    | Func::Arg
                    | Func::Sign
                    | Func::Cot
                    | Func::Coth
                    | Func::Acot
                    | Func::Acoth
                    | Func::Sec
                    | Func::Csc
                    | Func::Sech
                    | Func::Csch
                    | Func::Asec
                    | Func::Acsc
                    | Func::Asech
                    | Func::Acsch => {
                        let h = match f {
                            Func::Sec => {
                                self.funcs.insert("cos");
                                "_sec"
                            }
                            Func::Csc => {
                                self.funcs.insert("sin");
                                "_csc"
                            }
                            Func::Sech => {
                                self.funcs.insert("cosh");
                                "_sech"
                            }
                            Func::Csch => {
                                self.funcs.insert("sinh");
                                "_csch"
                            }
                            Func::Asec => {
                                self.funcs.insert("acos");
                                "_asec"
                            }
                            Func::Acsc => {
                                self.funcs.insert("asin");
                                "_acsc"
                            }
                            Func::Asech => {
                                self.funcs.insert("acosh");
                                "_asech"
                            }
                            Func::Acsch => {
                                self.funcs.insert("asinh");
                                "_acsch"
                            }
                            Func::Acot => {
                                self.funcs.insert("atan");
                                "_acot"
                            }
                            Func::Acoth => {
                                self.funcs.insert("atanh");
                                "_acoth"
                            }
                            Func::Cot => {
                                self.funcs.insert("tan");
                                "_cot"
                            }
                            Func::Coth => {
                                self.funcs.insert("tanh");
                                "_coth"
                            }
                            Func::Re => "_re",
                            Func::Im => "_im",
                            Func::Conjugate => "_conjugate",
                            Func::Arg => {
                                self.funcs.insert("atan2");
                                "_arg"
                            }
                            _ => "_sign",
                        };
                        self.helpers.insert(h);
                        return h.to_string();
                    }
                    _ => {}
                }
                self.funcs.insert(f.name());
                f.name().to_string()
            }
            Lang::Python(PyModule::Numpy) => {
                let n = match f {
                    Func::Asin => "arcsin",
                    Func::Acos => "arccos",
                    Func::Atan => "arctan",
                    Func::Atan2 => "arctan2",
                    Func::Asinh => "arcsinh",
                    Func::Acosh => "arccosh",
                    Func::Atanh => "arctanh",
                    Func::Abs => "abs",
                    Func::Re => "real",
                    Func::Im => "imag",
                    Func::Conjugate => "conj",
                    Func::Arg => "angle",
                    Func::Ceiling => "ceil",
                    Func::Mod => "mod",
                    Func::Frac => return "(lambda x: x - np.floor(x))".into(),
                    Func::Cot => return "1 / np.tan".into(),
                    Func::Coth => return "1 / np.tanh".into(),
                    Func::Acot => return "(lambda x: np.arctan(1 / (x + 0.0)))".into(),
                    Func::Acoth => return "(lambda x: np.arctanh(1 / x))".into(),
                    Func::Sec => return "1 / np.cos".into(),
                    Func::Csc => return "1 / np.sin".into(),
                    Func::Sech => return "1 / np.cosh".into(),
                    Func::Csch => return "1 / np.sinh".into(),
                    Func::Asec => return "(lambda x: np.arccos(1 / x))".into(),
                    Func::Acsc => return "(lambda x: np.arcsin(1 / x))".into(),
                    Func::Asech => return "(lambda x: np.arccosh(1 / x))".into(),
                    Func::Acsch => return "(lambda x: np.arcsinh(1 / x))".into(),

                    _ => f.name(),
                };
                format!("np.{n}")
            }
        }
    }

    fn sqrt_name(&mut self) -> &'static str {
        match self.lang {
            Lang::Cpp { .. } | Lang::Python(PyModule::Math) => {
                self.funcs.insert("sqrt");
                "sqrt"
            }
            Lang::Python(PyModule::Numpy) => "np.sqrt",
        }
    }

    fn code(&mut self, c: &Code) -> String {
        match c {
            Code::Input(i) => self.inputs[*i].clone(),
            Code::Temp(i) => format!("t{i}"),
            Code::Const(v) => self.constant(*v),
            Code::Sum { pos, neg } => {
                let mut out = String::new();
                for (i, t) in pos.iter().enumerate() {
                    if i > 0 {
                        out.push_str(" + ");
                    }
                    out.push_str(&self.wrap(t, PREC_SUM));
                }
                for (i, t) in neg.iter().enumerate() {
                    out.push_str(if i == 0 && pos.is_empty() { "-" } else { " - " });
                    out.push_str(&self.wrap(t, PREC_PRODUCT));
                }
                out
            }
            Code::Product { num, den } => {
                let factor = |e: &mut Self, f: &Code| {
                    let s = e.code(f);
                    if Self::prec(f) <= PREC_NEG {
                        format!("({s})")
                    } else {
                        s
                    }
                };
                let mut out = if num.is_empty() {
                    self.constant(1.0)
                } else {
                    num.iter()
                        .map(|f| factor(self, f))
                        .collect::<Vec<_>>()
                        .join("*")
                };
                match den.as_slice() {
                    [] => {}
                    [d] if Self::prec(d) == PREC_ATOM => {
                        out.push('/');
                        out.push_str(&self.code(d));
                    }
                    _ => {
                        let parts: Vec<String> = den.iter().map(|f| factor(self, f)).collect();
                        let _ = write!(out, "/({})", parts.join("*"));
                    }
                }
                out
            }
            Code::Neg(a) => format!("-{}", self.wrap(a, PREC_ATOM)),
            Code::Sqrt(a) => {
                let f = self.sqrt_name();
                format!("{f}({})", self.code(a))
            }
            Code::Pow(a, b) => match self.lang {
                Lang::Cpp { .. } => {
                    self.funcs.insert("pow");
                    format!("pow({}, {})", self.code(a), self.code(b))
                }
                Lang::Python(_) => {
                    format!("{}**{}", self.wrap(a, PREC_ATOM), self.wrap(b, PREC_ATOM))
                }
            },
            Code::Call(f, args) => {
                let name = self.func_name(*f);
                let args: Vec<String> = args.iter().map(|a| self.code(a)).collect();
                format!("{name}({})", args.join(", "))
            }
        }
    }
}

/// Emit a C++ function `void name(const T* in, T* out)`.
pub fn to_cpp(p: &Program, opts: &CppOptions) -> String {
    let inputs = input_names(p);
    let template = opts.scalar.is_none();
    let scalar = opts.scalar.as_deref().unwrap_or("T");
    let mut em = Emitter {
        lang: Lang::Cpp { template },
        inputs: &inputs,
        funcs: BTreeSet::new(),
        helpers: BTreeSet::new(),
    };
    let mut body = String::new();
    for (i, name) in inputs.iter().enumerate() {
        let _ = writeln!(body, "    const {scalar} {name} = in[{i}];");
    }
    for (i, t) in p.temps.iter().enumerate() {
        let _ = writeln!(body, "    const {scalar} t{i} = {};", em.code(t));
    }
    for (i, o) in p.outputs.iter().enumerate() {
        let _ = writeln!(body, "    out[{i}] = {};", em.code(o));
    }
    let mut out = String::new();
    let _ = writeln!(
        out,
        "// Generated by bela {}. {} inputs, {} outputs.",
        bela_core::VERSION,
        p.inputs.len(),
        p.outputs.len()
    );
    out.push_str("#include <cmath>\n#include <complex>\n#include <limits>\n\n");
    for h in &em.helpers {
        out.push_str(helper_source(em.lang, h));
    }
    if !em.helpers.is_empty() {
        out.push('\n');
    }
    if template {
        out.push_str("template <typename T>\n");
    }
    let _ = writeln!(
        out,
        "inline void {}(const {scalar}* in, {scalar}* out) {{",
        opts.function_name
    );
    // `using std::f` lets argument-dependent lookup find overloads for custom
    // scalar types (e.g. autodiff jets).
    for f in &em.funcs {
        let _ = writeln!(out, "    using std::{f};");
    }
    out.push_str(&body);
    out.push_str("}\n");
    out
}

/// Emit a Python function `name(inputs) -> list`.
pub fn to_python(p: &Program, opts: &PythonOptions) -> String {
    let inputs = input_names(p);
    let mut em = Emitter {
        lang: Lang::Python(opts.module),
        inputs: &inputs,
        funcs: BTreeSet::new(),
        helpers: BTreeSet::new(),
    };
    let mut body = String::new();
    match inputs.len() {
        0 => {}
        1 => {
            let _ = writeln!(body, "    ({},) = inputs", inputs[0]);
        }
        _ => {
            let _ = writeln!(body, "    {} = inputs", inputs.join(", "));
        }
    }
    for (i, t) in p.temps.iter().enumerate() {
        let _ = writeln!(body, "    t{i} = {}", em.code(t));
    }
    let outs: Vec<String> = p.outputs.iter().map(|o| em.code(o)).collect();
    let _ = writeln!(body, "    return [{}]", outs.join(", "));
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# Generated by bela {}. {} inputs, {} outputs.",
        bela_core::VERSION,
        p.inputs.len(),
        p.outputs.len()
    );
    match opts.module {
        PyModule::Numpy => out.push_str("import numpy as np\n"),
        PyModule::Math if !em.funcs.is_empty() => {
            let names: Vec<&str> = em.funcs.iter().copied().collect();
            let _ = writeln!(out, "from math import {}", names.join(", "));
        }
        PyModule::Math => {}
    }
    for h in &em.helpers {
        out.push_str("\n\n");
        out.push_str(helper_source(em.lang, h));
    }
    let _ = write!(out, "\n\ndef {}(inputs):\n{body}", opts.function_name);
    out
}

#[cfg(test)]
#[path = "emit/tests.rs"]
mod tests;
