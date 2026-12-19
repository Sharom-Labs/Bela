//! SymPy's code printer classes, each with the `_print_<name>` methods it
//! defines itself, and the inheritance chains of the printers.
//!
//! `Printer._print` takes the first class of a node's MRO (see
//! [`super::mro`]) that some class of the printer's chain has a method
//! for; [`resolve`] finds that class. A method set to `None`
//! (`CodePrinter._print_Heaviside`) hides the inherited one, and dispatch
//! moves on to the next class of the MRO.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::names as n;

/// A SymPy printer class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// `StrPrinter`, which every code printer derives from.
    Str,
    /// `CodePrinter`.
    Code,
    AbstractPython,
    Python,
    Mpmath,
    Cmath,
    SymPy,
    Lambda,
    NumExpr,
    /// The `ArrayPrinter` mixin.
    Array,
    NumPy,
    SciPy,
    CuPy,
    Jax,
    /// `TensorflowPrinter(ArrayPrinter, AbstractPythonCodePrinter)`.
    Tensorflow,
    /// `TorchPrinter(ArrayPrinter, AbstractPythonCodePrinter)`.
    Torch,
    /// `IntervalPrinter(MpmathPrinter, LambdaPrinter)`.
    Interval,
    C89,
    C99,
    C11,
    /// The `_CXXCodePrinterBase` mixin.
    CxxBase,
    Cxx98,
    Cxx11,
    Cxx17,
    /// `FCodePrinter`.
    Fortran,
    Octave,
    Julia,
    Js,
    R,
    Rust,
    Glsl,
    Maple,
    Mathematica,
    /// `ReprPrinter`.
    Repr,
    /// `PythonPrinter(ReprPrinter, StrPrinter)` (`python`).
    PyPrinter,
}

/// The languages of the printers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// `StrPrinter` and `CodePrinter`.
    Base,
    Python,
    C,
    Fortran,
    /// Octave and Julia.
    Matlab,
    Js,
    R,
    Rust,
    Glsl,
    Maple,
    Mathematica,
    /// `ReprPrinter`.
    Repr,
    /// `PythonPrinter(ReprPrinter, StrPrinter)` (`python`).
    PyPrinter,
}

impl Class {
    /// The language the class's printers write.
    pub fn family(self) -> Family {
        use Class::*;
        match self {
            Str | Code => Family::Base,
            C89 | C99 | C11 | CxxBase | Cxx98 | Cxx11 | Cxx17 => Family::C,
            Fortran => Family::Fortran,
            Octave | Julia => Family::Matlab,
            Js => Family::Js,
            R => Family::R,
            Rust => Family::Rust,
            Glsl => Family::Glsl,
            Maple => Family::Maple,
            Mathematica => Family::Mathematica,
            Repr => Family::Repr,
            PyPrinter => Family::PyPrinter,
            _ => Family::Python,
        }
    }
}

/// Whether a class defines a method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Def {
    No,
    Yes,
    /// Set to `None`: hides an inherited method.
    Null,
}

type Table = (Vec<&'static str>, HashSet<&'static str>);

/// Each class's method names, as a list and as a set.
static TABLES: LazyLock<HashMap<Class, Table>> = LazyLock::new(|| {
    Class::ALL
        .iter()
        .map(|c| {
            let v: Vec<&'static str> = c.table().split_whitespace().collect();
            let set = v.iter().copied().collect();
            (*c, (v, set))
        })
        .collect()
});

impl Class {
    pub const ALL: &'static [Class] = &[
        Class::Str,
        Class::Code,
        Class::AbstractPython,
        Class::Python,
        Class::Mpmath,
        Class::Cmath,
        Class::SymPy,
        Class::Lambda,
        Class::NumExpr,
        Class::Array,
        Class::NumPy,
        Class::SciPy,
        Class::CuPy,
        Class::Jax,
        Class::Tensorflow,
        Class::Torch,
        Class::Interval,
        Class::C89,
        Class::C99,
        Class::C11,
        Class::CxxBase,
        Class::Cxx98,
        Class::Cxx11,
        Class::Cxx17,
        Class::Fortran,
        Class::Octave,
        Class::Julia,
        Class::Js,
        Class::R,
        Class::Rust,
        Class::Glsl,
        Class::Maple,
        Class::Mathematica,
        Class::Repr,
        Class::PyPrinter,
    ];

    /// The classes of the printer whose most derived class is `self`, in
    /// MRO order.
    pub fn chain(self) -> &'static [Class] {
        use Class::*;
        match self {
            Str => &[Str],
            Code => &[Code, Str],
            AbstractPython => &[AbstractPython, Code, Str],
            Python => &[Python, AbstractPython, Code, Str],
            Mpmath => &[Mpmath, Python, AbstractPython, Code, Str],
            Cmath => &[Cmath, Python, AbstractPython, Code, Str],
            SymPy => &[SymPy, AbstractPython, Code, Str],
            Lambda => &[Lambda, Python, AbstractPython, Code, Str],
            NumExpr => &[NumExpr, Lambda, Python, AbstractPython, Code, Str],
            Array => &[Array],
            NumPy => &[NumPy, Array, Python, AbstractPython, Code, Str],
            SciPy => &[SciPy, NumPy, Array, Python, AbstractPython, Code, Str],
            CuPy => &[CuPy, NumPy, Array, Python, AbstractPython, Code, Str],
            Jax => &[Jax, NumPy, Array, Python, AbstractPython, Code, Str],
            Tensorflow => &[Tensorflow, Array, AbstractPython, Code, Str],
            Torch => &[Torch, Array, AbstractPython, Code, Str],
            Interval => &[Interval, Mpmath, Lambda, Python, AbstractPython, Code, Str],
            C89 => &[C89, Code, Str],
            C99 => &[C99, C89, Code, Str],
            C11 => &[C11, C99, C89, Code, Str],
            CxxBase => &[CxxBase],
            Cxx98 => &[Cxx98, CxxBase, C89, Code, Str],
            Cxx11 => &[Cxx11, CxxBase, C99, C89, Code, Str],
            Cxx17 => &[Cxx17, CxxBase, C99, C89, Code, Str],
            Fortran => &[Fortran, Code, Str],
            Octave => &[Octave, Code, Str],
            Julia => &[Julia, Code, Str],
            Js => &[Js, Code, Str],
            R => &[R, Code, Str],
            Rust => &[Rust, Code, Str],
            Glsl => &[Glsl, Code, Str],
            Maple => &[Maple, Code, Str],
            Mathematica => &[Mathematica, Code, Str],
            Repr => &[Repr, Str],
            PyPrinter => &[PyPrinter, Repr, Str],
        }
    }

    /// Whether the class itself defines `_print_<name>`.
    pub fn own(self, name: &str) -> Def {
        if self == Class::Code && name == "Heaviside" {
            return Def::Null;
        }
        if TABLES[&self].1.contains(name) {
            Def::Yes
        } else {
            Def::No
        }
    }

    /// The `_print_<name>` methods the class defines itself.
    pub fn names(self) -> &'static [&'static str] {
        &TABLES[&self].0
    }

    fn table(self) -> &'static str {
        use Class::*;
        match self {
            Str => n::STR,
            Code => n::CODE,
            AbstractPython => n::ABSTRACT_PYTHON,
            Python => n::PYTHON,
            Mpmath => n::MPMATH,
            Cmath => n::CMATH,
            SymPy => n::SYMPY,
            Lambda => n::LAMBDA,
            NumExpr => n::NUMEXPR,
            Array => n::ARRAY,
            NumPy => n::NUMPY,
            SciPy => n::SCIPY,
            CuPy => n::CUPY,
            Jax => n::JAX,
            Tensorflow => n::TENSORFLOW,
            Torch => n::TORCH,
            Interval => "Half Integer Pow Rational",
            C89 => n::C89,
            C99 => n::C99,
            C11 => "alignof",
            CxxBase => n::CXX_BASE,
            Cxx98 => "",
            Cxx11 => "using",
            Cxx17 => "Ei beta zeta",
            Fortran => n::FORTRAN,
            Octave => n::OCTAVE,
            Julia => n::JULIA,
            Js => n::JS,
            R => n::R,
            Rust => n::RUST,
            Glsl => n::GLSL,
            Maple => n::MAPLE,
            Mathematica => n::MATHEMATICA,
            Repr => n::REPR,
            PyPrinter => n::PYTHON_PRINTER,
        }
    }

    /// Every method name a printer of this class has (for the bindings to
    /// install), without the hidden ones.
    pub fn all_names(self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for c in self.chain() {
            for name in c.names() {
                if !out.contains(name) && resolve(self, name) == Some(*c) {
                    out.push(name);
                }
            }
        }
        out
    }
}

/// The class of `printer`'s chain whose `_print_<name>` a lookup finds,
/// or None when there is none (or it is hidden).
pub fn resolve(printer: Class, name: &str) -> Option<Class> {
    for c in printer.chain() {
        match c.own(name) {
            Def::Yes => return Some(*c),
            Def::Null => return None,
            Def::No => {}
        }
    }
    None
}
