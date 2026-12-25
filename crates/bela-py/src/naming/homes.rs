//! Where SymPy defines each bela class: the `__module__` it gets.
//!
//! Most bela modules mirror SymPy's layout, so a class defined in public
//! module `sympy_bela.a.b` is SymPy's `sympy.a.b` class, and a native class of
//! `sympy_bela._sympy_bela.a.b` is SymPy's `sympy.a.b` one. `MOVED` lists the classes
//! bela defines somewhere else (a package `__init__`, a private module, the
//! extension's top level), checked against SymPy 1.14 by
//! `tests/py/core/_registry/test_class_names.py`.

/// `(bela __module__, __qualname__, SymPy __module__)`.
const MOVED: &[(&str, &str, &str)] = &[
    (
        "_sympy_bela",
        "BasePolynomialError",
        "sympy.polys.polyerrors",
    ),
    ("_sympy_bela", "CoercionFailed", "sympy.polys.polyerrors"),
    ("_sympy_bela", "DomainError", "sympy.polys.polyerrors"),
    (
        "_sympy_bela",
        "ExactQuotientFailed",
        "sympy.polys.polyerrors",
    ),
    ("_sympy_bela", "GeneratorsError", "sympy.polys.polyerrors"),
    ("_sympy_bela", "GeneratorsNeeded", "sympy.polys.polyerrors"),
    (
        "_sympy_bela",
        "MultivariatePolynomialError",
        "sympy.polys.polyerrors",
    ),
    (
        "_sympy_bela",
        "NonElementaryIntegralException",
        "sympy.integrals.risch",
    ),
    ("_sympy_bela", "NotAlgebraic", "sympy.polys.polyerrors"),
    ("_sympy_bela", "NotInvertible", "sympy.polys.polyerrors"),
    ("_sympy_bela", "OptionError", "sympy.polys.polyerrors"),
    ("_sympy_bela", "PoleError", "sympy.core.function"),
    ("_sympy_bela", "PolynomialError", "sympy.polys.polyerrors"),
    ("_sympy_bela", "RefinementFailed", "sympy.polys.polyerrors"),
    (
        "sympy_bela._print_helpers",
        "Printable",
        "sympy.printing.defaults",
    ),
    (
        "sympy_bela.assumptions._keys",
        "AssumptionKeys",
        "sympy.assumptions.ask",
    ),
    ("sympy_bela.containers", "Dict", "sympy.core.containers"),
    ("sympy_bela.core._boolalg", "And", "sympy.logic.boolalg"),
    ("sympy_bela.core._boolalg", "Boolean", "sympy.logic.boolalg"),
    (
        "sympy_bela.core._boolalg",
        "BooleanAtom",
        "sympy.logic.boolalg",
    ),
    (
        "sympy_bela.core._boolalg",
        "BooleanFalse",
        "sympy.logic.boolalg",
    ),
    (
        "sympy_bela.core._boolalg",
        "BooleanFunction",
        "sympy.logic.boolalg",
    ),
    (
        "sympy_bela.core._boolalg",
        "BooleanTrue",
        "sympy.logic.boolalg",
    ),
    (
        "sympy_bela.core._boolalg",
        "Equivalent",
        "sympy.logic.boolalg",
    ),
    ("sympy_bela.core._boolalg", "ITE", "sympy.logic.boolalg"),
    ("sympy_bela.core._boolalg", "Implies", "sympy.logic.boolalg"),
    ("sympy_bela.core._boolalg", "Not", "sympy.logic.boolalg"),
    ("sympy_bela.core._boolalg", "Or", "sympy.logic.boolalg"),
    ("sympy_bela.core._boolalg", "Xor", "sympy.logic.boolalg"),
    (
        "sympy_bela.core.facts",
        "StdFactKB",
        "sympy.core.assumptions",
    ),
    (
        "sympy_bela.crypto.alphabet",
        "NonInvertibleCipherWarning",
        "sympy.crypto.crypto",
    ),
    (
        "sympy_bela.diffgeom.fields",
        "BaseCovarDerivativeOp",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.fields",
        "BaseScalarField",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.fields",
        "BaseVectorField",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.fields",
        "Commutator",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.fields",
        "CovarDerivativeOp",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.fields",
        "Differential",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.fields",
        "LieDerivative",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.fields",
        "TensorProduct",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.fields",
        "WedgeProduct",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.manifold",
        "CoordSystem",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.manifold",
        "CoordinateSymbol",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.manifold",
        "Manifold",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.manifold",
        "Patch",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.diffgeom.manifold",
        "Point",
        "sympy.diffgeom.diffgeom",
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "divisor_sigma",
        NUMBERS,
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "jacobi_symbol",
        NUMBERS,
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "kronecker_symbol",
        NUMBERS,
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "legendre_symbol",
        NUMBERS,
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "mobius",
        NUMBERS,
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "primenu",
        NUMBERS,
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "primeomega",
        NUMBERS,
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "primepi",
        NUMBERS,
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "reduced_totient",
        NUMBERS,
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "totient",
        NUMBERS,
    ),
    (
        "sympy_bela.functions.combinatorial._number_theory",
        "udivisor_sigma",
        NUMBERS,
    ),
    ("sympy_bela.kind", "Kind", "sympy.core.kind"),
    ("sympy_bela.kind", "KindDispatcher", "sympy.core.kind"),
    ("sympy_bela.kind", "KindMeta", "sympy.core.kind"),
    ("sympy_bela.kind", "_BooleanKind", "sympy.core.kind"),
    ("sympy_bela.kind", "_NumberKind", "sympy.core.kind"),
    ("sympy_bela.kind", "_UndefinedKind", "sympy.core.kind"),
    (
        "sympy_bela.lambda_function",
        "BadArgumentsError",
        "sympy.core.function",
    ),
    (
        "sympy_bela.lambda_function",
        "BadSignatureError",
        "sympy.core.function",
    ),
    (
        "sympy_bela.lambda_function",
        "IdentityFunction",
        "sympy.functions.elementary.miscellaneous",
    ),
    (
        "sympy_bela.lambda_function",
        "Lambda",
        "sympy.core.function",
    ),
    (
        "sympy_bela.matrices.exceptions",
        "DMNonSquareMatrixError",
        "sympy.polys.matrices.exceptions",
    ),
    (
        "sympy_bela.polys",
        "ComputationFailed",
        "sympy.polys.polyerrors",
    ),
    ("sympy_bela.polys", "Poly", "sympy.polys.polytools"),
    ("sympy_bela.polys", "PurePoly", "sympy.polys.polytools"),
    (
        "sympy_bela.polys",
        "UnsolvableFactorError",
        "sympy.polys.polyerrors",
    ),
    // Instances reduce through the existing native ClassRef, so the public
    // canonical name must not force unpickling through the real oracle class.
    (
        "sympy_bela.polys.domains.pythonrational",
        "PythonMPQ",
        "sympy.external.pythonmpq",
    ),
    (
        "sympy_bela.polys.numberfields.algebraicnumber",
        "AlgebraicNumber",
        "sympy.core.numbers",
    ),
    ("sympy_bela.sets", "Complement", "sympy.sets.sets"),
    ("sympy_bela.sets", "DisjointUnion", "sympy.sets.sets"),
    ("sympy_bela.sets", "EmptySet", "sympy.sets.sets"),
    ("sympy_bela.sets", "FiniteSet", "sympy.sets.sets"),
    ("sympy_bela.sets", "Integers", "sympy.sets.fancysets"),
    ("sympy_bela.sets", "Intersection", "sympy.sets.sets"),
    ("sympy_bela.sets", "Interval", "sympy.sets.sets"),
    ("sympy_bela.sets", "Naturals", "sympy.sets.fancysets"),
    ("sympy_bela.sets", "Naturals0", "sympy.sets.fancysets"),
    ("sympy_bela.sets", "ProductSet", "sympy.sets.sets"),
    ("sympy_bela.sets", "Range", "sympy.sets.fancysets"),
    ("sympy_bela.sets", "Rationals", "sympy.sets.fancysets"),
    ("sympy_bela.sets", "Reals", "sympy.sets.fancysets"),
    ("sympy_bela.sets", "Set", "sympy.sets.sets"),
    ("sympy_bela.sets", "SymmetricDifference", "sympy.sets.sets"),
    ("sympy_bela.sets", "Union", "sympy.sets.sets"),
    ("sympy_bela.sets", "UniversalSet", "sympy.sets.sets"),
    ("sympy_bela.strings", "Str", "sympy.core.symbol"),
    (
        "sympy_bela.tensor.array.immutable_ndim_array",
        "ImmutableNDimArray",
        "sympy.tensor.array.ndim_array",
    ),
];

const NUMBERS: &str = "sympy.functions.combinatorial.numbers";

/// Whether a constructor names an exact, compile-time known public home.
/// Reuse the generated home/alias tables for ALL packages, not a list of hot
/// classes. Joining module/path cannot make this unbounded: each fixed table
/// key admits only finitely many splits at its dots, and each split has exactly
/// two canonical escaped helper names (call/new). Unknown suffixes stay weak.
pub(super) fn known_constructor(module: &str, path: &str) -> bool {
    let Some(rest) = module.strip_prefix("sympy_bela.") else {
        return false;
    };
    let module = MOVED
        .iter()
        .find(|(m, q, _)| *m == module && *q == path)
        .map(|(_, _, target)| (*target).to_owned())
        .unwrap_or_else(|| format!("sympy.{rest}"));
    crate::sympy_docs::known_home(&format!("{module}.{path}"))
}

/// The underscored classes SymPy has too, in the same module (the other
/// underscored classes are bela's own helpers and keep their names).
const PRIVATE: &[(&str, &str)] = &[
    ("sympy_bela.core.parameters", "_global_parameters"),
    ("sympy_bela.core.relational", "_Greater"),
    ("sympy_bela.core.relational", "_Inequality"),
    ("sympy_bela.core.relational", "_Less"),
    (
        "sympy_bela.functions.combinatorial.numbers",
        "_MultisetHistogram",
    ),
    ("sympy_bela.functions.special.bessel", "_besseli"),
    ("sympy_bela.functions.special.bessel", "_besselk"),
    ("sympy_bela.functions.special.error_functions", "_eis"),
    ("sympy_bela.functions.special.error_functions", "_erfs"),
    ("sympy_bela.parsing.sympy_parser", "_T"),
    ("sympy_bela.polys.domains.groundtypes", "_GMPYInteger"),
    ("sympy_bela.polys.domains.groundtypes", "_GMPYRational"),
    ("sympy_bela.polys.rootoftools", "_pure_key_dict"),
    ("sympy_bela.printing.printer", "_PrintFunction"),
];

/// `(SymPy __module__, bela __qualname__, SymPy __qualname__)`: classes
/// SymPy nests in another.
const NESTED: &[(&str, &str, &str)] = &[(
    "sympy.polys.domains.expressiondomain",
    "Expression",
    "ExpressionDomain.Expression",
)];

/// SymPy's `__qualname__` for a class it puts in `module` (SymPy's).
pub(crate) fn sympy_qualname(module: &str, qualname: &str) -> Option<&'static str> {
    NESTED
        .iter()
        .find(|(m, q, _)| *m == module && *q == qualname)
        .map(|&(_, _, to)| to)
}

/// The SymPy `__module__` of a class with `__module__` `module` and
/// `__qualname__` `qualname`, found in the namespace of bela module
/// `found_in`; None for a class SymPy doesn't have (or one to look at
/// again from its own module).
pub(crate) fn sympy_module(module: &str, qualname: &str, found_in: &str) -> Option<String> {
    if let Some(&(_, _, to)) = MOVED
        .iter()
        .find(|(m, q, _)| *m == module && *q == qualname)
    {
        return Some(to.to_string());
    }
    if module == "polyerrors" {
        // the exceptions the Rust polys raise
        return Some("sympy.polys.polyerrors".to_string());
    }
    if qualname.starts_with('_') && !PRIVATE.contains(&(module, qualname)) {
        return None; // bela's own helper
    }
    if let Some(rest) = module.strip_prefix("sympy_bela._sympy_bela.") {
        // a native class, laid out like SymPy's packages
        return Some(format!("sympy.{rest}"));
    }
    let rest = module.strip_prefix("sympy_bela.")?;
    // Only from the class's own module (so it's renamed once it's
    // complete), and only for a module mirroring one of SymPy's.
    if module != found_in || rest.split('.').any(|p| p.starts_with('_')) {
        return None;
    }
    Some(format!("sympy.{rest}"))
}
