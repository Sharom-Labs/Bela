//! Canonical module defaults, translations and import text (data only).
/// The modules `lambdify` knows: name, default namespace entries (`I` as
/// `1j`), name translations, and the import commands.
/// A module: name, whether `I` is `1j`, translations, imports.
pub type Module = (
    &'static str,
    bool,
    &'static [(&'static str, &'static str)],
    &'static [&'static str],
);

pub const MODULES: &[Module] = &[
    (
        "math",
        false,
        &[("ceiling", "ceil"), ("E", "e"), ("ln", "log")],
        &["from math import *"],
    ),
    ("cmath", false, &[], &["import cmath; from cmath import *"]),
    (
        "mpmath",
        false,
        &[
            ("Abs", "fabs"),
            ("elliptic_k", "ellipk"),
            ("elliptic_f", "ellipf"),
            ("elliptic_e", "ellipe"),
            ("elliptic_pi", "ellippi"),
            ("ceiling", "ceil"),
            ("chebyshevt", "chebyt"),
            ("chebyshevu", "chebyu"),
            ("assoc_legendre", "legenp"),
            ("E", "e"),
            ("I", "j"),
            ("ln", "log"),
            ("oo", "inf"),
            ("LambertW", "lambertw"),
            ("MutableDenseMatrix", "matrix"),
            ("ImmutableDenseMatrix", "matrix"),
            ("conjugate", "conj"),
            ("dirichlet_eta", "altzeta"),
            ("Ei", "ei"),
            ("Shi", "shi"),
            ("Chi", "chi"),
            ("Si", "si"),
            ("Ci", "ci"),
            ("RisingFactorial", "rf"),
            ("FallingFactorial", "ff"),
            ("betainc_regularized", "betainc"),
        ],
        &["from mpmath import *; from sympy_bela._numeric import mpmath_owens_t as owens_t"],
    ),
    (
        "numpy",
        true,
        &[("Heaviside", "heaviside")],
        &["import numpy; from numpy import *; from numpy.linalg import *"],
    ),
    (
        "scipy",
        true,
        &[("jn", "spherical_jn"), ("yn", "spherical_yn")],
        &[
            "import scipy; import numpy; from scipy.special import *; from sympy_bela._numeric import owens_t",
        ],
    ),
    ("cupy", true, &[], &["import cupy"]),
    ("jax", true, &[], &["import jax"]),
    ("tensorflow", false, &[], &["import tensorflow"]),
    ("torch", true, &[], &["import torch"]),
    (
        "sympy",
        false,
        &[],
        &[
            "from sympy_bela.sympy import *; from sympy_bela import owens_t",
            "from sympy_bela.sympy import pi, oo, nan, zoo, E, I",
        ],
    ),
    ("numexpr", false, &[], &["import_module('numexpr')"]),
];

/// Ordered backend selection for lambdify; each probe short-circuits before
/// the next candidate is inspected. Class construction stays in the adapter.
pub const PRINTER_PRIORITY: &[(&str, &str, &str)] = &[
    ("mpmath", "sympy.printing.pycode", "MpmathPrinter"),
    ("scipy", "sympy.printing.numpy", "SciPyPrinter"),
    ("numpy", "sympy.printing.numpy", "NumPyPrinter"),
    ("cupy", "sympy.printing.numpy", "CuPyPrinter"),
    ("jax", "sympy.printing.numpy", "JaxPrinter"),
    ("numexpr", "sympy.printing.lambdarepr", "NumExprPrinter"),
    (
        "tensorflow",
        "sympy.printing.tensorflow",
        "TensorflowPrinter",
    ),
    ("torch", "sympy.printing.pytorch", "TorchPrinter"),
    ("sympy", "sympy.printing.pycode", "SymPyPrinter"),
    ("cmath", "sympy.printing.pycode", "CmathPrinter"),
];
