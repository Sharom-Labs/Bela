//! Admission matrix for checker reuse. Producer names and structural types alone are
//! not evidence: approval binds the operation, adapter, ordered inputs and output.
use crate::core_typed::Ty::{self, *};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checker {
    ExactRewrite,
    ScalarGcd,
    Sylvester,
    MatrixRank,
    LinearRank,
    ScalarRootSet,
    IntegerEnumeration,
    PolynomialScalar,
    RationalIdentity,
    RationalRoot,
    MatrixStructure,
    ArithmeticText,
    ScalarObligation,
}

impl Checker {
    pub fn scope(self) -> &'static str {
        match self {
            Self::MatrixStructure => "exact typed matrix structure or canonical row space",
            Self::ArithmeticText => "exact structural arithmetic text round-trip",
            Self::ScalarObligation => "exact bounded scalar obligation",
            Self::IntegerEnumeration => "exact bounded integer value",
            Self::PolynomialScalar => "exact scalar polynomial claim",
            Self::RationalIdentity => "exact rational equivalence on the original domain",
            Self::RationalRoot => "exact rational root with prescribed branch",
            Self::ExactRewrite => "exact semantic equivalence",
            Self::ScalarGcd => "exact nonnegative integer GCD",
            Self::Sylvester => "exact signed scalar resultant",
            Self::MatrixRank => "unique exact solution for every right-hand column",
            Self::LinearRank => "complete singleton rational solution set",
            Self::ScalarRootSet => "complete finite scalar root set",
        }
    }
    pub fn side_conditions(self) -> &'static str {
        match self {
            Self::MatrixStructure => {
                "Exact rational matrices through 6×6. Cell predicates for constructors; RREF requires canonical pivots and equal row spaces via independent rank tests."
            }
            Self::ArithmeticText => {
                "Audited explicit scalar arithmetic notation with small integers, single lowercase symbols, and syntax-specific operators/layout. Structural equality after decoding; no execution, machine arithmetic, or claims outside the grammar."
            }
            Self::ScalarObligation => {
                "Bounded ordinary commutative arithmetic. LCM for small integers; discriminant for degrees 1–2; count for nonnegative integer polynomial syntax; replacement by an atom; rational identity or polynomial equivalence with collected/separated shape where applicable."
            }
            Self::IntegerEnumeration => {
                "Exact positive integer inputs from 1 through 256, result an exact integer. First-n-prime product limited to n ≤ 32. A previous prime or modular inverse must exist."
            }
            Self::PolynomialScalar => {
                "Bounded QQ[x] degree at most 16 in the supplied symbol. Division requires nonzero divisor; exact variants require zero remainder. Inverse requires a nonconstant modulus and reduced degree; square-free part admits monic nonzero input."
            }
            Self::RationalIdentity => {
                "Bounded univariate QQ rational expressions. Exact re-expansion after cross multiplication; no new denominator zeros on the admitted input domain. Cancel checks coprimality, together checks a single fraction, and apart checks a proper linear-pole expansion. Factor-terms certifies semantic equivalence only, not factor maximality. No historical poles erased before admission are certified."
            }
            Self::RationalRoot => {
                "Exact rational radicand and returned root with ≤256-bit numerator and denominator. Positive integer root degree ≤16; negative inputs only for odd real_root or degree 1; principal roots otherwise nonnegative."
            }
            Self::ExactRewrite => {
                "Only exact identity or exact normalization of admitted total arithmetic and entire functions. Point agreement does not certify the rewrite. No canonical form or historical poles erased before admission are certified."
            }
            Self::ScalarGcd => "Two positive exact integers at most 256; exact integer candidate.",
            Self::Sylvester => {
                "Rational univariate polynomials in the supplied symbol, with combined degree at most 12 for nonzero inputs and bounded exact coefficients and elimination."
            }
            Self::MatrixRank => {
                "Square rational coefficient matrix of size 1 through 6, matching rational RHS; same output shape as RHS, exact rank and substitution for every column within budget."
            }
            Self::LinearRank => {
                "At most four exact rational linear residuals and variables; independent exact reconstruction of the augmented system, full column rank and one complete ordered rational tuple."
            }
            Self::ScalarRootSet => {
                "One equation and one ordinary solving symbol, complete finite rational root list over the complex polynomial domain; only an exhaustive root certificate is accepted."
            }
        }
    }
    fn native_audit(self) -> (&'static str, &'static str) {
        match self {
            Self::MatrixStructure
            | Self::ArithmeticText
            | Self::ScalarObligation
            | Self::IntegerEnumeration
            | Self::PolynomialScalar
            | Self::RationalIdentity
            | Self::RationalRoot => unreachable!("typed-only audit"),
            Self::ExactRewrite => ("simplify.check_equivalence", "exact_rewrite_mutation_audit"),
            Self::ScalarGcd => ("polys.gcd", "scalar_gcd_mutation_audit"),
            Self::Sylvester => ("polys.resultant", "signed_resultant_mutation_audit"),
            Self::MatrixRank => ("solvers.linear_solve", "matrix_solution_mutation_audit"),
            Self::LinearRank => ("solvers.linear_solve", "linear_tuple_mutation_audit"),
            Self::ScalarRootSet => ("solvers.solveset", "scalar_root_list_mutation_audit"),
        }
    }
    pub fn provenance(self) -> Value {
        let typed = match self {
            Self::MatrixStructure => {
                Some(("typed_matrix::tests::typed_matrix_mutation_audit", "25/25"))
            }
            Self::ArithmeticText => Some(("typed_text::tests::typed_text_mutation_audit", "34/34")),
            Self::ScalarObligation => {
                Some(("typed_scalar::tests::typed_scalar_mutation_audit", "32/32"))
            }
            Self::IntegerEnumeration => Some((
                "typed_integer::tests::integer_projection_mutation_audit",
                "70/70",
            )),
            Self::PolynomialScalar => Some((
                "typed_poly::tests::polynomial_projection_mutation_audit",
                "40/40",
            )),
            Self::RationalIdentity => Some((
                "typed_rational::tests::rational_projection_mutation_audit",
                "20/20",
            )),
            Self::RationalRoot => {
                Some(("typed_root::tests::root_projection_mutation_audit", "25/25"))
            }
            _ => None,
        };
        if let Some((test, rejected)) = typed {
            return json!({"output_shape_audit":format!("bela_result_checkers::{test}"),"mutants_rejected":rejected});
        }
        let (source, audit) = self.native_audit();
        json!({"checker_audit": crate::checker_audit::provenance(source).expect("linked checker audit"),
            "output_shape_audit":format!("bela::typed_core::audit::{audit}")})
    }
}

pub(super) fn approved(
    id: &str,
    adapter: &str,
    args: &[(&str, Ty)],
    result: Ty,
) -> Option<Checker> {
    use Checker::*;
    Some(match (id, adapter, args, result) {
        (
            "core.refine"
            | "core.expand_func"
            | "simplify.hyperexpand"
            | "simplify.powsimp"
            | "simplify.radsimp"
            | "simplify.gammasimp"
            | "simplify.powdenest"
            | "simplify.combsimp"
            | "simplify.logcombine"
            | "simplify.besselsimp"
            | "core.expand_mul"
            | "core.expand_power_base"
            | "core.expand_multinomial"
            | "core.expand_log"
            | "simplify.ratsimp"
            | "simplify.exptrigsimp"
            | "core.expand_trig"
            | "core.expand_power_exp",
            "scalar",
            [("a", Expr)],
            Expr,
        ) => ExactRewrite,
        ("number.igcd", "scalar", [("a", Expr), ("b", Expr)], Expr) => ScalarGcd,
        ("polys.resultant", "scalar", [("a", Expr), ("b", Expr), ("c", Expr)], Expr) => Sylvester,
        ("matrix.matrix_solve", "matrix_solve", [("a", Matrix), ("b", Matrix)], Matrix) => {
            MatrixRank
        }
        ("solvers.linsolve", "linsolve", [("equations", List), ("variables", List)], List) => {
            LinearRank
        }
        (
            "solvers.nonlinsolve",
            "nonlinsolve",
            [("equations", List), ("variables", List)],
            List,
        ) => ScalarRootSet,
        (
            "number.nextprime"
            | "number.prevprime"
            | "number.prime"
            | "number.primepi"
            | "number.primorial"
            | "number.divisor_count"
            | "number.trailing"
            | "number.mobius"
            | "number.reduced_totient"
            | "number.totient",
            "scalar",
            [("a", Expr)],
            Expr,
        ) => IntegerEnumeration,
        (
            "number.mod_inverse" | "number.multiplicity" | "number.ilcm",
            "scalar",
            [("a", Expr), ("b", Expr)],
            Expr,
        ) => IntegerEnumeration,
        (
            "polys.degree" | "polys.leading_coefficient" | "polys.sqf_part",
            "scalar",
            [("a", Expr), ("b", Expr)],
            Expr,
        ) => PolynomialScalar,
        (
            "polys.quo" | "polys.rem" | "polys.exquo" | "polys.pquo" | "polys.prem"
            | "polys.pexquo" | "polys.invert",
            "scalar",
            [("a", Expr), ("b", Expr), ("c", Expr)],
            Expr,
        ) => PolynomialScalar,
        (
            "polys.cancel" | "polys.together" | "core.factor_terms",
            "scalar",
            [("a", Expr)],
            Expr,
        ) => RationalIdentity,
        ("polys.apart", "scalar", [("a", Expr), ("b", Expr)], Expr) => RationalIdentity,
        ("core.sqrt" | "core.cbrt", "scalar", [("a", Expr)], Expr) => RationalRoot,
        ("core.root" | "simplify.real_root", "scalar", [("a", Expr), ("b", Expr)], Expr) => {
            RationalRoot
        }
        ("printing.latex", "print", [("expr", Expr)], Text) => ArithmeticText,
        ("matrix.eye", "eye", [("size", Size)], Matrix) => MatrixStructure,
        ("core.sympify", "parse", [("source", Text)], Expr) => ArithmeticText,
        ("printing.octave_code", "print", [("expr", Expr)], Text) => ArithmeticText,
        ("printing.fcode", "print", [("expr", Expr)], Text) => ArithmeticText,
        ("printing.ccode", "print", [("expr", Expr)], Text) => ArithmeticText,
        ("matrix.zeros", "matrix_fill", [("rows", Size), ("cols", Size)], Matrix) => {
            MatrixStructure
        }
        ("printing.julia_code", "print", [("expr", Expr)], Text) => ArithmeticText,
        ("printing.glsl_code", "print", [("expr", Expr)], Text) => ArithmeticText,
        ("matrix.ones", "matrix_fill", [("rows", Size), ("cols", Size)], Matrix) => MatrixStructure,
        ("core.parse_expr", "parse", [("source", Text)], Expr) => ArithmeticText,
        ("printing.mathematica_code", "print", [("expr", Expr)], Text) => ArithmeticText,
        ("printing.sstr", "print", [("expr", Expr)], Text) => ArithmeticText,
        ("printing.rust_code", "print", [("expr", Expr)], Text) => ArithmeticText,
        ("simplify.collect", "scalar", [("a", Expr), ("b", Expr)], Expr) => ScalarObligation,
        ("matrix.rref", "rref", [("a", Matrix)], Matrix) => MatrixStructure,
        ("simplify.nsimplify", "scalar", [("a", Expr)], Expr) => ScalarObligation,
        (
            "core.xreplace",
            "xreplace",
            [("expr", Expr), ("old", Expr), ("replacement", Expr)],
            Expr,
        ) => ScalarObligation,
        ("simplify.separatevars", "scalar", [("a", Expr)], Expr) => ScalarObligation,
        ("polys.lcm", "scalar", [("a", Expr), ("b", Expr)], Expr) => ScalarObligation,
        ("simplify.unpolarify", "scalar", [("a", Expr)], Expr) => ScalarObligation,
        ("core.count_ops", "scalar", [("a", Expr)], Expr) => ScalarObligation,
        ("polys.discriminant", "scalar", [("a", Expr), ("b", Expr)], Expr) => ScalarObligation,
        ("matrix.matrix", "matrix", [("a", Matrix)], Matrix) => MatrixStructure,
        _ => return None,
    })
}
