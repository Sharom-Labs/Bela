//! The integration rules of `manualintegrate`: SymPy's `Rule` dataclasses
//! as one [`Rule`] struct (the `integrand` and `variable` every rule has)
//! with a [`Kind`] for the class and its fields.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::Expr;

/// A step of `integral_steps`: SymPy's `Rule(integrand, variable, ...)`.
///
/// `integrand` and `variable` are `None` only for the `PartsRule`s of a
/// `CyclicPartsRule`, which SymPy builds as `PartsRule(None, None, ...)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub integrand: Option<Expr>,
    pub variable: Option<Expr>,
    pub kind: Kind,
}

/// The class of a [`Rule`] and the fields after `integrand, variable`.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Constant,
    ConstantTimes {
        constant: Expr,
        other: Expr,
        substep: Box<Rule>,
    },
    Power {
        base: Expr,
        exp: Expr,
    },
    NestedPow {
        base: Expr,
        exp: Expr,
    },
    Add {
        substeps: Vec<Rule>,
    },
    U {
        u_var: Expr,
        u_func: Expr,
        substep: Box<Rule>,
    },
    Parts {
        u: Expr,
        dv: Expr,
        v_step: Box<Rule>,
        second_step: Option<Box<Rule>>,
    },
    CyclicParts {
        parts_rules: Vec<Rule>,
        coefficient: Expr,
    },
    Sin,
    Cos,
    SecTan,
    CscCot,
    Sec2,
    Csc2,
    Sinh,
    Cosh,
    Exp {
        base: Expr,
        exp: Expr,
    },
    Reciprocal {
        base: Expr,
    },
    Arcsin,
    Arcsinh,
    ReciprocalSqrtQuadratic {
        a: Expr,
        b: Expr,
        c: Expr,
    },
    SqrtQuadraticDenom {
        a: Expr,
        b: Expr,
        c: Expr,
        coeffs: Vec<Expr>,
    },
    SqrtQuadratic {
        a: Expr,
        b: Expr,
        c: Expr,
    },
    Alternative {
        alternatives: Vec<Rule>,
    },
    DontKnow,
    Derivative,
    Rewrite {
        rewritten: Expr,
        substep: Box<Rule>,
    },
    CompleteSquare {
        rewritten: Expr,
        substep: Box<Rule>,
    },
    Piecewise {
        subfunctions: Vec<(Rule, Expr)>,
    },
    Heaviside {
        harg: Expr,
        ibnd: Expr,
        substep: Box<Rule>,
    },
    DiracDelta {
        n: Expr,
        a: Expr,
        b: Expr,
    },
    TrigSubstitution {
        theta: Expr,
        func: Expr,
        rewritten: Expr,
        substep: Box<Rule>,
        restriction: Expr,
    },
    Arctan {
        a: Expr,
        b: Expr,
        c: Expr,
    },
    Jacobi {
        n: Expr,
        a: Expr,
        b: Expr,
    },
    Gegenbauer {
        n: Expr,
        a: Expr,
    },
    ChebyshevT {
        n: Expr,
    },
    ChebyshevU {
        n: Expr,
    },
    Legendre {
        n: Expr,
    },
    Hermite {
        n: Expr,
    },
    Laguerre {
        n: Expr,
    },
    AssocLaguerre {
        n: Expr,
        a: Expr,
    },
    /// `CiRule`, `ChiRule`, `EiRule`, `SiRule`, `ShiRule` and `LiRule`
    /// (SymPy's `IRule` subclasses), with fields `a, b`.
    I {
        which: IKind,
        a: Expr,
        b: Expr,
    },
    Erf {
        a: Expr,
        b: Expr,
        c: Expr,
    },
    FresnelC {
        a: Expr,
        b: Expr,
        c: Expr,
    },
    FresnelS {
        a: Expr,
        b: Expr,
        c: Expr,
    },
    Polylog {
        a: Expr,
        b: Expr,
    },
    UpperGamma {
        a: Expr,
        e: Expr,
    },
    EllipticF {
        a: Expr,
        d: Expr,
    },
    EllipticE {
        a: Expr,
        d: Expr,
    },
}

/// The subclasses of SymPy's `IRule`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IKind {
    Ci,
    Chi,
    Ei,
    Si,
    Shi,
    Li,
}

/// A field value of a rule, for printing and the Python bindings.
#[derive(Clone, Debug)]
pub enum Field<'a> {
    Expr(&'a Expr),
    /// `None` (the `integrand` of a `CyclicPartsRule`'s parts, a missing
    /// `second_step`).
    None,
    Rule(&'a Rule),
    Rules(&'a [Rule]),
    Exprs(&'a [Expr]),
    Pairs(&'a [(Rule, Expr)]),
}

impl Rule {
    pub(crate) fn new(integrand: &Expr, variable: &Expr, kind: Kind) -> Rule {
        Rule {
            integrand: Some(integrand.clone()),
            variable: Some(variable.clone()),
            kind,
        }
    }

    /// The integrand (a rule built with `None` has none).
    pub(crate) fn integrand(&self) -> &Expr {
        self.integrand.as_ref().expect("a rule with an integrand")
    }

    pub(crate) fn variable(&self) -> &Expr {
        self.variable.as_ref().expect("a rule with a variable")
    }

    pub fn is_dont_know(&self) -> bool {
        matches!(self.kind, Kind::DontKnow)
    }

    /// `rule.contains_dont_know()`.
    pub fn contains_dont_know(&self) -> bool {
        match &self.kind {
            Kind::ConstantTimes { substep, .. }
            | Kind::U { substep, .. }
            | Kind::Rewrite { substep, .. }
            | Kind::CompleteSquare { substep, .. }
            | Kind::Heaviside { substep, .. }
            | Kind::TrigSubstitution { substep, .. } => substep.contains_dont_know(),
            Kind::Add { substeps: rs }
            | Kind::Alternative { alternatives: rs }
            | Kind::CyclicParts {
                parts_rules: rs, ..
            } => rs.iter().any(Rule::contains_dont_know),
            Kind::Parts {
                v_step,
                second_step,
                ..
            } => {
                v_step.contains_dont_know()
                    || second_step.as_ref().is_some_and(|s| s.contains_dont_know())
            }
            Kind::Piecewise { subfunctions } => {
                subfunctions.iter().any(|(r, _)| r.contains_dont_know())
            }
            Kind::DontKnow => true,
            _ => false,
        }
    }

    /// The class name, as `type(rule).__name__`.
    pub fn name(&self) -> &'static str {
        match &self.kind {
            Kind::Constant => "ConstantRule",
            Kind::ConstantTimes { .. } => "ConstantTimesRule",
            Kind::Power { .. } => "PowerRule",
            Kind::NestedPow { .. } => "NestedPowRule",
            Kind::Add { .. } => "AddRule",
            Kind::U { .. } => "URule",
            Kind::Parts { .. } => "PartsRule",
            Kind::CyclicParts { .. } => "CyclicPartsRule",
            Kind::Sin => "SinRule",
            Kind::Cos => "CosRule",
            Kind::SecTan => "SecTanRule",
            Kind::CscCot => "CscCotRule",
            Kind::Sec2 => "Sec2Rule",
            Kind::Csc2 => "Csc2Rule",
            Kind::Sinh => "SinhRule",
            Kind::Cosh => "CoshRule",
            Kind::Exp { .. } => "ExpRule",
            Kind::Reciprocal { .. } => "ReciprocalRule",
            Kind::Arcsin => "ArcsinRule",
            Kind::Arcsinh => "ArcsinhRule",
            Kind::ReciprocalSqrtQuadratic { .. } => "ReciprocalSqrtQuadraticRule",
            Kind::SqrtQuadraticDenom { .. } => "SqrtQuadraticDenomRule",
            Kind::SqrtQuadratic { .. } => "SqrtQuadraticRule",
            Kind::Alternative { .. } => "AlternativeRule",
            Kind::DontKnow => "DontKnowRule",
            Kind::Derivative => "DerivativeRule",
            Kind::Rewrite { .. } => "RewriteRule",
            Kind::CompleteSquare { .. } => "CompleteSquareRule",
            Kind::Piecewise { .. } => "PiecewiseRule",
            Kind::Heaviside { .. } => "HeavisideRule",
            Kind::DiracDelta { .. } => "DiracDeltaRule",
            Kind::TrigSubstitution { .. } => "TrigSubstitutionRule",
            Kind::Arctan { .. } => "ArctanRule",
            Kind::Jacobi { .. } => "JacobiRule",
            Kind::Gegenbauer { .. } => "GegenbauerRule",
            Kind::ChebyshevT { .. } => "ChebyshevTRule",
            Kind::ChebyshevU { .. } => "ChebyshevURule",
            Kind::Legendre { .. } => "LegendreRule",
            Kind::Hermite { .. } => "HermiteRule",
            Kind::Laguerre { .. } => "LaguerreRule",
            Kind::AssocLaguerre { .. } => "AssocLaguerreRule",
            Kind::I { which, .. } => match which {
                IKind::Ci => "CiRule",
                IKind::Chi => "ChiRule",
                IKind::Ei => "EiRule",
                IKind::Si => "SiRule",
                IKind::Shi => "ShiRule",
                IKind::Li => "LiRule",
            },
            Kind::Erf { .. } => "ErfRule",
            Kind::FresnelC { .. } => "FresnelCRule",
            Kind::FresnelS { .. } => "FresnelSRule",
            Kind::Polylog { .. } => "PolylogRule",
            Kind::UpperGamma { .. } => "UpperGammaRule",
            Kind::EllipticF { .. } => "EllipticFRule",
            Kind::EllipticE { .. } => "EllipticERule",
        }
    }

    /// The dataclass fields in order, `integrand` and `variable` first.
    pub fn fields<'a>(&'a self) -> Vec<(&'static str, Field<'a>)> {
        use Field as F;
        let mut v = vec![
            (
                "integrand",
                self.integrand.as_ref().map_or(F::None, F::Expr),
            ),
            ("variable", self.variable.as_ref().map_or(F::None, F::Expr)),
        ];
        let e = F::Expr;
        let r = |x: &'a Rule| F::Rule(x);
        match &self.kind {
            Kind::ConstantTimes {
                constant,
                other,
                substep,
            } => v.extend([
                ("constant", e(constant)),
                ("other", e(other)),
                ("substep", r(substep)),
            ]),
            Kind::Power { base, exp } | Kind::NestedPow { base, exp } | Kind::Exp { base, exp } => {
                v.extend([("base", e(base)), ("exp", e(exp))])
            }
            Kind::Add { substeps } => v.push(("substeps", F::Rules(substeps))),
            Kind::U {
                u_var,
                u_func,
                substep,
            } => v.extend([
                ("u_var", e(u_var)),
                ("u_func", e(u_func)),
                ("substep", r(substep)),
            ]),
            Kind::Parts {
                u,
                dv,
                v_step,
                second_step,
            } => v.extend([
                ("u", e(u)),
                ("dv", e(dv)),
                ("v_step", r(v_step)),
                (
                    "second_step",
                    second_step.as_deref().map_or(F::None, F::Rule),
                ),
            ]),
            Kind::CyclicParts {
                parts_rules,
                coefficient,
            } => v.extend([
                ("parts_rules", F::Rules(parts_rules)),
                ("coefficient", e(coefficient)),
            ]),
            Kind::Reciprocal { base } => v.push(("base", e(base))),
            Kind::ReciprocalSqrtQuadratic { a, b, c }
            | Kind::SqrtQuadratic { a, b, c }
            | Kind::Arctan { a, b, c }
            | Kind::Erf { a, b, c }
            | Kind::FresnelC { a, b, c }
            | Kind::FresnelS { a, b, c } => v.extend([("a", e(a)), ("b", e(b)), ("c", e(c))]),
            Kind::SqrtQuadraticDenom { a, b, c, coeffs } => v.extend([
                ("a", e(a)),
                ("b", e(b)),
                ("c", e(c)),
                ("coeffs", F::Exprs(coeffs)),
            ]),
            Kind::Alternative { alternatives } => v.push(("alternatives", F::Rules(alternatives))),
            Kind::Rewrite { rewritten, substep } | Kind::CompleteSquare { rewritten, substep } => {
                v.extend([("rewritten", e(rewritten)), ("substep", r(substep))])
            }
            Kind::Piecewise { subfunctions } => v.push(("subfunctions", F::Pairs(subfunctions))),
            Kind::Heaviside {
                harg,
                ibnd,
                substep,
            } => v.extend([
                ("harg", e(harg)),
                ("ibnd", e(ibnd)),
                ("substep", r(substep)),
            ]),
            Kind::DiracDelta { n, a, b } => v.extend([("n", e(n)), ("a", e(a)), ("b", e(b))]),
            Kind::TrigSubstitution {
                theta,
                func,
                rewritten,
                substep,
                restriction,
            } => v.extend([
                ("theta", e(theta)),
                ("func", e(func)),
                ("rewritten", e(rewritten)),
                ("substep", r(substep)),
                ("restriction", e(restriction)),
            ]),
            Kind::Jacobi { n, a, b } => v.extend([("n", e(n)), ("a", e(a)), ("b", e(b))]),
            Kind::Gegenbauer { n, a } | Kind::AssocLaguerre { n, a } => {
                v.extend([("n", e(n)), ("a", e(a))])
            }
            Kind::ChebyshevT { n }
            | Kind::ChebyshevU { n }
            | Kind::Legendre { n }
            | Kind::Hermite { n }
            | Kind::Laguerre { n } => v.push(("n", e(n))),
            Kind::I { a, b, .. } | Kind::Polylog { a, b } => v.extend([("a", e(a)), ("b", e(b))]),
            Kind::UpperGamma { a, e: ee } => v.extend([("a", e(a)), ("e", e(ee))]),
            Kind::EllipticF { a, d } | Kind::EllipticE { a, d } => {
                v.extend([("a", e(a)), ("d", e(d))])
            }
            Kind::Constant
            | Kind::Sin
            | Kind::Cos
            | Kind::SecTan
            | Kind::CscCot
            | Kind::Sec2
            | Kind::Csc2
            | Kind::Sinh
            | Kind::Cosh
            | Kind::Arcsin
            | Kind::Arcsinh
            | Kind::DontKnow
            | Kind::Derivative => {}
        }
        v
    }

    /// The dataclass `repr`: `URule(integrand=..., variable=x, ...)`, each
    /// expression printed with `expr` (SymPy's `repr` of an expression is
    /// its `str`).
    pub fn repr_with(&self, expr: &dyn Fn(&Expr) -> String) -> String {
        let fields: Vec<String> = self
            .fields()
            .into_iter()
            .map(|(k, f)| format!("{k}={}", field_repr(&f, expr)))
            .collect();
        format!("{}({})", self.name(), fields.join(", "))
    }
}

fn field_repr(f: &Field<'_>, expr: &dyn Fn(&Expr) -> String) -> String {
    match f {
        Field::Expr(e) => expr(e),
        Field::None => "None".into(),
        Field::Rule(r) => r.repr_with(expr),
        Field::Rules(rs) => {
            let v: Vec<String> = rs.iter().map(|r| r.repr_with(expr)).collect();
            format!("[{}]", v.join(", "))
        }
        Field::Exprs(es) => {
            let v: Vec<String> = es.iter().map(expr).collect();
            format!("[{}]", v.join(", "))
        }
        Field::Pairs(ps) => {
            let v: Vec<String> = ps
                .iter()
                .map(|(r, c)| format!("({}, {})", r.repr_with(expr), expr(c)))
                .collect();
            format!("[{}]", v.join(", "))
        }
    }
}
