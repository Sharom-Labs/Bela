//! Printed-form plotting translation, independent of a runtime or backend.
/// The string form split around function calls.
#[derive(Clone, Debug, PartialEq)]
pub enum Tree {
    /// Text without function calls.
    Str(String),
    /// `(name + '(', argument tree)`.
    Func(String, Box<Tree>),
    /// `(head, function, tail)`.
    Seq(String, Box<Tree>, Box<Tree>),
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The first `\w+\(` in `s`: (start, end) in chars.
pub fn first_call(s: &[char]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i < s.len() {
        if is_word(s[i]) {
            let start = i;
            while i < s.len() && is_word(s[i]) {
                i += 1;
            }
            if i < s.len() && s[i] == '(' {
                return Some((start, i + 1));
            }
        } else {
            i += 1;
        }
    }
    None
}

pub fn str2tree(s: &[char]) -> Tree {
    let Some((start, end)) = first_call(s) else {
        return Tree::Str(s.iter().collect());
    };
    let head: String = s[..start].iter().collect();
    let func: String = s[start..end].iter().collect();
    let tail = &s[end..];
    let mut count = 0i64;
    let mut idx = 0;
    for (i, &c) in tail.iter().enumerate() {
        idx = i;
        if c == '(' {
            count += 1;
        } else if c == ')' {
            count -= 1;
        }
        if count == -1 {
            break;
        }
    }
    let inner = str2tree(&tail[..idx]);
    let rest = str2tree(&tail[idx..]);
    Tree::Seq(
        head,
        Box::new(Tree::Func(func, Box::new(inner))),
        Box::new(rest),
    )
}

pub fn tree2str(t: &Tree) -> String {
    match t {
        Tree::Str(s) => s.clone(),
        Tree::Func(f, a) => format!("{f}{}", tree2str(a)),
        Tree::Seq(h, f, r) => format!("{h}{}{}", tree2str(f), tree2str(r)),
    }
}

/// An insertion-ordered string map with `dict.update` semantics.
#[derive(Clone, Default)]
pub struct Table(pub Vec<(String, String)>);

impl Table {
    pub fn set(&mut self, k: &str, v: &str) {
        match self.0.iter_mut().find(|(key, _)| key == k) {
            Some(e) => e.1 = v.to_owned(),
            None => self.0.push((k.to_owned(), v.to_owned())),
        }
    }
    pub fn get(&self, k: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
    }
}

pub const BUILTIN_FUNCTIONS_DIFFERENT: &[(&str, &str)] =
    &[("Min", "min"), ("Max", "max"), ("Abs", "abs")];
pub const BUILTIN_NOT_FUNCTIONS: &[(&str, &str)] = &[("I", "1j")];
pub const NUMPY_FUNCTIONS_SAME: &[&str] = &[
    "sin",
    "cos",
    "tan",
    "sinh",
    "cosh",
    "tanh",
    "exp",
    "log",
    "sqrt",
    "floor",
    "conjugate",
    "sign",
];
pub const NUMPY_FUNCTIONS_DIFFERENT: &[(&str, &str)] = &[
    ("acos", "arccos"),
    ("acosh", "arccosh"),
    ("arg", "angle"),
    ("asin", "arcsin"),
    ("asinh", "arcsinh"),
    ("atan", "arctan"),
    ("atan2", "arctan2"),
    ("atanh", "arctanh"),
    ("ceiling", "ceil"),
    ("im", "imag"),
    ("ln", "log"),
    ("Max", "amax"),
    ("Min", "amin"),
    ("re", "real"),
    ("Abs", "abs"),
];
pub const NUMPY_NOT_FUNCTIONS: &[(&str, &str)] =
    &[("pi", "np.pi"), ("oo", "np.inf"), ("E", "np.e")];
pub const MATH_FUNCTIONS_SAME: &[&str] = &[
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "atan2",
    "sinh",
    "cosh",
    "tanh",
    "asinh",
    "acosh",
    "atanh",
    "exp",
    "log",
    "erf",
    "sqrt",
    "floor",
    "factorial",
    "gamma",
];
pub const MATH_FUNCTIONS_DIFFERENT: &[(&str, &str)] =
    &[("ceiling", "ceil"), ("ln", "log"), ("loggamma", "lgamma")];
pub const MATH_NOT_FUNCTIONS: &[(&str, &str)] = &[("pi", "math.pi"), ("E", "math.e")];
pub const CMATH_FUNCTIONS_SAME: &[&str] = &[
    "sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh",
    "exp", "log", "sqrt",
];
pub const CMATH_FUNCTIONS_DIFFERENT: &[(&str, &str)] = &[("ln", "log"), ("arg", "phase")];
pub const CMATH_NOT_FUNCTIONS: &[(&str, &str)] = &[("pi", "cmath.pi"), ("E", "cmath.e")];
pub const INTERVAL_NOT_FUNCTIONS: &[(&str, &str)] = &[("pi", "math.pi"), ("E", "math.e")];
pub const INTERVAL_FUNCTIONS_SAME: &[&str] = &[
    "sin", "cos", "exp", "tan", "atan", "log", "sqrt", "cosh", "sinh", "tanh", "floor", "acos",
    "asin", "acosh", "asinh", "atanh", "Abs", "And", "Or",
];
pub const INTERVAL_FUNCTIONS_DIFFERENT: &[(&str, &str)] =
    &[("Min", "imin"), ("Max", "imax"), ("ceiling", "ceil")];

pub struct Translator<'a> {
    pub use_evalf: bool,
    pub float_wrap_evalf: bool,
    pub complex_wrap_evalf: bool,
    pub use_np: bool,
    pub use_python_math: bool,
    pub use_python_cmath: bool,
    pub use_interval: bool,
    pub dict_str: &'a Table,
    pub dict_fun: &'a Table,
}

impl Translator<'_> {
    pub fn make_dict_str(&self) -> Table {
        let mut t = Table::default();
        let mut add = |p: &[(&str, &str)]| p.iter().for_each(|(k, v)| t.set(k, v));
        add(BUILTIN_NOT_FUNCTIONS);
        if self.use_np {
            add(NUMPY_NOT_FUNCTIONS);
        }
        if self.use_python_math {
            add(MATH_NOT_FUNCTIONS);
        }
        if self.use_python_cmath {
            add(CMATH_NOT_FUNCTIONS);
        }
        if self.use_interval {
            add(INTERVAL_NOT_FUNCTIONS);
        }
        t
    }

    pub fn make_dict_fun(&self) -> Table {
        let mut t = Table::default();
        for (k, v) in BUILTIN_FUNCTIONS_DIFFERENT {
            t.set(k, v);
        }
        let mut module = |on: bool, prefix: &str, same: &[&str], diff: &[(&str, &str)]| {
            if on {
                for s in same {
                    t.set(s, &format!("{prefix}{s}"));
                }
                for (k, v) in diff {
                    t.set(k, &format!("{prefix}{v}"));
                }
            }
        };
        module(
            self.use_np,
            "np.",
            NUMPY_FUNCTIONS_SAME,
            NUMPY_FUNCTIONS_DIFFERENT,
        );
        module(
            self.use_python_math,
            "math.",
            MATH_FUNCTIONS_SAME,
            MATH_FUNCTIONS_DIFFERENT,
        );
        module(
            self.use_python_cmath,
            "cmath.",
            CMATH_FUNCTIONS_SAME,
            CMATH_FUNCTIONS_DIFFERENT,
        );
        module(
            self.use_interval,
            "imath.",
            INTERVAL_FUNCTIONS_SAME,
            INTERVAL_FUNCTIONS_DIFFERENT,
        );
        t
    }

    pub fn translate_str_(&self, s: &str) -> String {
        let mut s = s.to_owned();
        for (pattern, repl) in &self.dict_str.0 {
            s = s.replace(pattern.as_str(), repl);
        }
        s
    }

    pub fn translate(&mut self, t: &Tree) -> String {
        match t {
            Tree::Str(s) => self.translate_str_(s),
            Tree::Func(f, a) => self.translate_func_(&f[..f.len() - 1], a),
            Tree::Seq(h, f, r) => {
                let mut out = self.translate(&Tree::Str(h.clone()));
                out += &self.translate(f);
                out += &self.translate(r);
                out
            }
        }
    }

    pub fn translate_func_(&mut self, name: &str, args: &Tree) -> String {
        if let Some(new) = self.dict_fun.get(name).map(str::to_owned) {
            return format!("{new}({}", self.translate(args));
        }
        if name == "Eq" || name == "Ne" {
            let op = if name == "Eq" { "==" } else { "!=" };
            return format!("(lambda x, y: x {op} y)({}", self.translate(args));
        }
        let (fw, cw) = (self.float_wrap_evalf, self.complex_wrap_evalf);
        self.float_wrap_evalf = false;
        self.complex_wrap_evalf = false;
        let inner = self.translate(args);
        self.float_wrap_evalf = fw;
        self.complex_wrap_evalf = cw;
        let call = if self.use_evalf {
            format!("({name}({inner})).evalf(")
        } else {
            format!("{name}({inner}")
        };
        if fw {
            format!("float({call})")
        } else if cw {
            format!("complex({call})")
        } else {
            call
        }
    }
}

/// The source workaround for printed function and class names.
pub fn function_name(s: &str) -> String {
    if let Some(inner) = s
        .strip_prefix("<class '")
        .and_then(|r| r.strip_suffix("'>"))
    {
        return inner.rsplit('.').next().unwrap_or(inner).to_owned();
    }
    if let Some(rest) = s.strip_prefix("<function ")
        && let Some((name, _)) = rest.split_once(" at 0x")
    {
        return name.to_owned();
    }
    s.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_indices_and_round_trip() {
        assert_eq!(
            first_call(&"a + αβ(x)".chars().collect::<Vec<_>>()),
            Some((4, 7))
        );
        for s in ["sin(x)+f(y)", "Eq(x, Ne(y, 2))", "αβ(x)+f2(µ)", "f(", ""] {
            assert_eq!(tree2str(&str2tree(&s.chars().collect::<Vec<_>>())), s);
        }
    }

    #[test]
    fn printed_callable_names() {
        assert_eq!(
            function_name("<class 'sympy_bela.integrals.Integral'>"),
            "Integral"
        );
        assert_eq!(function_name("<function sqrt at 0x1234>"), "sqrt");
        assert_eq!(function_name("sin"), "sin");
    }
}
