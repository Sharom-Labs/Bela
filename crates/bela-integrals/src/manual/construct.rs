//! Building a [`Rule`] from its class name and dataclass fields, as
//! SymPy's `URule(integrand, variable, u_var, u_func, substep)` does.
#[allow(unused_imports)]
use crate::prelude::*;

use super::rules::{IKind, Kind, Rule};
use crate::expr::Expr;

/// The type of a dataclass field after `integrand` and `variable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Expr,
    Rule,
    /// `Rule | None` (`PartsRule.second_step`).
    OptRule,
    Rules,
    Exprs,
    /// `[(Rule, condition), ...]` (`PiecewiseRule.subfunctions`).
    Pairs,
}

/// An owned field value of [`Rule::from_fields`].
#[derive(Clone, Debug)]
pub enum Value {
    Expr(Expr),
    None,
    Rule(Rule),
    Rules(Vec<Rule>),
    Exprs(Vec<Expr>),
    Pairs(Vec<(Rule, Expr)>),
}

use Slot as S;

/// The fields after `integrand, variable` of each concrete rule class.
const SCHEMAS: &[(&str, &[(&str, Slot)])] = &[
    ("ConstantRule", &[]),
    (
        "ConstantTimesRule",
        &[
            ("constant", S::Expr),
            ("other", S::Expr),
            ("substep", S::Rule),
        ],
    ),
    ("PowerRule", &[("base", S::Expr), ("exp", S::Expr)]),
    ("NestedPowRule", &[("base", S::Expr), ("exp", S::Expr)]),
    ("AddRule", &[("substeps", S::Rules)]),
    (
        "URule",
        &[
            ("u_var", S::Expr),
            ("u_func", S::Expr),
            ("substep", S::Rule),
        ],
    ),
    (
        "PartsRule",
        &[
            ("u", S::Expr),
            ("dv", S::Expr),
            ("v_step", S::Rule),
            ("second_step", S::OptRule),
        ],
    ),
    (
        "CyclicPartsRule",
        &[("parts_rules", S::Rules), ("coefficient", S::Expr)],
    ),
    ("SinRule", &[]),
    ("CosRule", &[]),
    ("SecTanRule", &[]),
    ("CscCotRule", &[]),
    ("Sec2Rule", &[]),
    ("Csc2Rule", &[]),
    ("SinhRule", &[]),
    ("CoshRule", &[]),
    ("ExpRule", &[("base", S::Expr), ("exp", S::Expr)]),
    ("ReciprocalRule", &[("base", S::Expr)]),
    ("ArcsinRule", &[]),
    ("ArcsinhRule", &[]),
    ("ReciprocalSqrtQuadraticRule", ABC),
    (
        "SqrtQuadraticDenomRule",
        &[
            ("a", S::Expr),
            ("b", S::Expr),
            ("c", S::Expr),
            ("coeffs", S::Exprs),
        ],
    ),
    ("SqrtQuadraticRule", ABC),
    ("AlternativeRule", &[("alternatives", S::Rules)]),
    ("DontKnowRule", &[]),
    ("DerivativeRule", &[]),
    (
        "RewriteRule",
        &[("rewritten", S::Expr), ("substep", S::Rule)],
    ),
    (
        "CompleteSquareRule",
        &[("rewritten", S::Expr), ("substep", S::Rule)],
    ),
    ("PiecewiseRule", &[("subfunctions", S::Pairs)]),
    (
        "HeavisideRule",
        &[("harg", S::Expr), ("ibnd", S::Expr), ("substep", S::Rule)],
    ),
    (
        "DiracDeltaRule",
        &[("n", S::Expr), ("a", S::Expr), ("b", S::Expr)],
    ),
    (
        "TrigSubstitutionRule",
        &[
            ("theta", S::Expr),
            ("func", S::Expr),
            ("rewritten", S::Expr),
            ("substep", S::Rule),
            ("restriction", S::Expr),
        ],
    ),
    ("ArctanRule", ABC),
    (
        "JacobiRule",
        &[("n", S::Expr), ("a", S::Expr), ("b", S::Expr)],
    ),
    ("GegenbauerRule", &[("n", S::Expr), ("a", S::Expr)]),
    ("ChebyshevTRule", N),
    ("ChebyshevURule", N),
    ("LegendreRule", N),
    ("HermiteRule", N),
    ("LaguerreRule", N),
    ("AssocLaguerreRule", &[("n", S::Expr), ("a", S::Expr)]),
    ("CiRule", AB),
    ("ChiRule", AB),
    ("EiRule", AB),
    ("SiRule", AB),
    ("ShiRule", AB),
    ("LiRule", AB),
    ("ErfRule", ABC),
    ("FresnelCRule", ABC),
    ("FresnelSRule", ABC),
    ("PolylogRule", AB),
    ("UpperGammaRule", &[("a", S::Expr), ("e", S::Expr)]),
    ("EllipticFRule", &[("a", S::Expr), ("d", S::Expr)]),
    ("EllipticERule", &[("a", S::Expr), ("d", S::Expr)]),
];

const N: &[(&str, Slot)] = &[("n", S::Expr)];
const AB: &[(&str, Slot)] = &[("a", S::Expr), ("b", S::Expr)];
const ABC: &[(&str, Slot)] = &[("a", S::Expr), ("b", S::Expr), ("c", S::Expr)];

/// The field names and types (after `integrand, variable`) of the concrete
/// rule class `name`, or `None` for an abstract or unknown class.
pub fn schema(name: &str) -> Option<&'static [(&'static str, Slot)]> {
    SCHEMAS.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// The names of the concrete rule classes.
pub fn class_names() -> impl Iterator<Item = &'static str> {
    SCHEMAS.iter().map(|(n, _)| *n)
}

impl Rule {
    /// `<name>(integrand, variable, *fields)`: the rule of class `name`
    /// with the fields of [`schema`], in order.
    pub fn from_fields(
        name: &str,
        integrand: Option<Expr>,
        variable: Option<Expr>,
        fields: Vec<Value>,
    ) -> Result<Rule, String> {
        let slots = schema(name).ok_or_else(|| format!("no rule class {name}"))?;
        if slots.len() != fields.len() {
            return Err(format!(
                "{name} takes {} fields, got {}",
                slots.len(),
                fields.len()
            ));
        }
        let mut it = fields.into_iter();
        let kind = kind_of(name, &mut it)?;
        Ok(Rule {
            integrand,
            variable,
            kind,
        })
    }
}

fn expr(it: &mut impl Iterator<Item = Value>) -> Result<Expr, String> {
    match it.next() {
        Some(Value::Expr(e)) => Ok(e),
        v => Err(format!("expected an expression, got {v:?}")),
    }
}

fn rule(it: &mut impl Iterator<Item = Value>) -> Result<Box<Rule>, String> {
    match it.next() {
        Some(Value::Rule(r)) => Ok(Box::new(r)),
        v => Err(format!("expected a rule, got {v:?}")),
    }
}

fn opt_rule(it: &mut impl Iterator<Item = Value>) -> Result<Option<Box<Rule>>, String> {
    match it.next() {
        Some(Value::None) => Ok(None),
        Some(Value::Rule(r)) => Ok(Some(Box::new(r))),
        v => Err(format!("expected a rule or None, got {v:?}")),
    }
}

fn rules(it: &mut impl Iterator<Item = Value>) -> Result<Vec<Rule>, String> {
    match it.next() {
        Some(Value::Rules(r)) => Ok(r),
        v => Err(format!("expected a list of rules, got {v:?}")),
    }
}

fn exprs(it: &mut impl Iterator<Item = Value>) -> Result<Vec<Expr>, String> {
    match it.next() {
        Some(Value::Exprs(e)) => Ok(e),
        v => Err(format!("expected a list of expressions, got {v:?}")),
    }
}

fn pairs(it: &mut impl Iterator<Item = Value>) -> Result<Vec<(Rule, Expr)>, String> {
    match it.next() {
        Some(Value::Pairs(p)) => Ok(p),
        v => Err(format!("expected a list of (rule, condition), got {v:?}")),
    }
}

fn kind_of(name: &str, it: &mut impl Iterator<Item = Value>) -> Result<Kind, String> {
    let i_rule = |which, it: &mut _| -> Result<Kind, String> {
        Ok(Kind::I {
            which,
            a: expr(it)?,
            b: expr(it)?,
        })
    };
    Ok(match name {
        "ConstantRule" => Kind::Constant,
        "ConstantTimesRule" => Kind::ConstantTimes {
            constant: expr(it)?,
            other: expr(it)?,
            substep: rule(it)?,
        },
        "PowerRule" => Kind::Power {
            base: expr(it)?,
            exp: expr(it)?,
        },
        "NestedPowRule" => Kind::NestedPow {
            base: expr(it)?,
            exp: expr(it)?,
        },
        "AddRule" => Kind::Add {
            substeps: rules(it)?,
        },
        "URule" => Kind::U {
            u_var: expr(it)?,
            u_func: expr(it)?,
            substep: rule(it)?,
        },
        "PartsRule" => Kind::Parts {
            u: expr(it)?,
            dv: expr(it)?,
            v_step: rule(it)?,
            second_step: opt_rule(it)?,
        },
        "CyclicPartsRule" => Kind::CyclicParts {
            parts_rules: rules(it)?,
            coefficient: expr(it)?,
        },
        "SinRule" => Kind::Sin,
        "CosRule" => Kind::Cos,
        "SecTanRule" => Kind::SecTan,
        "CscCotRule" => Kind::CscCot,
        "Sec2Rule" => Kind::Sec2,
        "Csc2Rule" => Kind::Csc2,
        "SinhRule" => Kind::Sinh,
        "CoshRule" => Kind::Cosh,
        "ExpRule" => Kind::Exp {
            base: expr(it)?,
            exp: expr(it)?,
        },
        "ReciprocalRule" => Kind::Reciprocal { base: expr(it)? },
        "ArcsinRule" => Kind::Arcsin,
        "ArcsinhRule" => Kind::Arcsinh,
        "ReciprocalSqrtQuadraticRule" => Kind::ReciprocalSqrtQuadratic {
            a: expr(it)?,
            b: expr(it)?,
            c: expr(it)?,
        },
        "SqrtQuadraticDenomRule" => Kind::SqrtQuadraticDenom {
            a: expr(it)?,
            b: expr(it)?,
            c: expr(it)?,
            coeffs: exprs(it)?,
        },
        "SqrtQuadraticRule" => Kind::SqrtQuadratic {
            a: expr(it)?,
            b: expr(it)?,
            c: expr(it)?,
        },
        "AlternativeRule" => Kind::Alternative {
            alternatives: rules(it)?,
        },
        "DontKnowRule" => Kind::DontKnow,
        "DerivativeRule" => Kind::Derivative,
        "RewriteRule" => Kind::Rewrite {
            rewritten: expr(it)?,
            substep: rule(it)?,
        },
        "CompleteSquareRule" => Kind::CompleteSquare {
            rewritten: expr(it)?,
            substep: rule(it)?,
        },
        "PiecewiseRule" => Kind::Piecewise {
            subfunctions: pairs(it)?,
        },
        "HeavisideRule" => Kind::Heaviside {
            harg: expr(it)?,
            ibnd: expr(it)?,
            substep: rule(it)?,
        },
        "DiracDeltaRule" => Kind::DiracDelta {
            n: expr(it)?,
            a: expr(it)?,
            b: expr(it)?,
        },
        "TrigSubstitutionRule" => Kind::TrigSubstitution {
            theta: expr(it)?,
            func: expr(it)?,
            rewritten: expr(it)?,
            substep: rule(it)?,
            restriction: expr(it)?,
        },
        "ArctanRule" => Kind::Arctan {
            a: expr(it)?,
            b: expr(it)?,
            c: expr(it)?,
        },
        "JacobiRule" => Kind::Jacobi {
            n: expr(it)?,
            a: expr(it)?,
            b: expr(it)?,
        },
        "GegenbauerRule" => Kind::Gegenbauer {
            n: expr(it)?,
            a: expr(it)?,
        },
        "ChebyshevTRule" => Kind::ChebyshevT { n: expr(it)? },
        "ChebyshevURule" => Kind::ChebyshevU { n: expr(it)? },
        "LegendreRule" => Kind::Legendre { n: expr(it)? },
        "HermiteRule" => Kind::Hermite { n: expr(it)? },
        "LaguerreRule" => Kind::Laguerre { n: expr(it)? },
        "AssocLaguerreRule" => Kind::AssocLaguerre {
            n: expr(it)?,
            a: expr(it)?,
        },
        "CiRule" => i_rule(IKind::Ci, it)?,
        "ChiRule" => i_rule(IKind::Chi, it)?,
        "EiRule" => i_rule(IKind::Ei, it)?,
        "SiRule" => i_rule(IKind::Si, it)?,
        "ShiRule" => i_rule(IKind::Shi, it)?,
        "LiRule" => i_rule(IKind::Li, it)?,
        "ErfRule" => Kind::Erf {
            a: expr(it)?,
            b: expr(it)?,
            c: expr(it)?,
        },
        "FresnelCRule" => Kind::FresnelC {
            a: expr(it)?,
            b: expr(it)?,
            c: expr(it)?,
        },
        "FresnelSRule" => Kind::FresnelS {
            a: expr(it)?,
            b: expr(it)?,
            c: expr(it)?,
        },
        "PolylogRule" => Kind::Polylog {
            a: expr(it)?,
            b: expr(it)?,
        },
        "UpperGammaRule" => Kind::UpperGamma {
            a: expr(it)?,
            e: expr(it)?,
        },
        "EllipticFRule" => Kind::EllipticF {
            a: expr(it)?,
            d: expr(it)?,
        },
        "EllipticERule" => Kind::EllipticE {
            a: expr(it)?,
            d: expr(it)?,
        },
        _ => return Err(format!("no rule class {name}")),
    })
}

#[cfg(test)]
#[path = "construct/tests.rs"]
mod tests;
