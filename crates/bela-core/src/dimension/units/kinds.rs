//! Physical kind inference is deliberately partial. A force times a length
//! does not by itself tell us whether it represents work or torque.

use super::{UNIT, UNIT_KIND_FIELD, coherent, kind, require_dimensionless, unit_name};
use crate::hash::ExprMap;
use crate::{Compound, Context, Error, Expr, Func, Node, Result};

fn base_kind(name: &str) -> &str {
    // A signed mass still measures mass. Temperature point/difference
    // compatibility is handled separately because their offsets differ.
    name.strip_suffix(".difference").unwrap_or(name)
}

/// A recognizable physical kind, or `None` for an ambiguous compound.
/// Unlike a plain scalar, an angle has a kind despite its zero SI vector.
pub fn quantity_kind(e: &Expr) -> Option<&str> {
    Kinds::default().of(e)
}

// Only unit-bearing paths allocate this per-walk cache. An unevaluated
// sum may share a large subtree many times; it is still one physical kind.
#[derive(Default)]
struct Kinds<'a>(ExprMap<Option<&'a str>>);

type Factor<'a> = (&'a Expr, Option<&'a str>);

impl<'a> Kinds<'a> {
    fn of(&mut self, e: &'a Expr) -> Option<&'a str> {
        if !e.has_units() {
            return Some("scalar");
        }
        let e = coherent(e);
        if let Some(k) = self.0.get(e) {
            return *k;
        }
        let k = crate::recursion::nested_or(|| None, || self.infer(e));
        self.0.insert(e.clone(), k);
        k
    }

    fn infer(&mut self, e: &'a Expr) -> Option<&'a str> {
        match e.node() {
            Node::Compound(Compound::Ext(UNIT), args)
                if let Node::Str(name) = args.get(UNIT_KIND_FIELD)?.node() =>
            {
                Some(base_kind(name))
            }
            Node::Symbol(s) => Some(base_kind(kind(s.quantity_kind()?)?.0)),
            Node::Add(args) => self.sum(args).ok()?,
            Node::Mul(args) => self.product(args),
            Node::Pow([base, exponent]) => {
                let k = self.of(base);
                if exponent.is_one() || k == Some("scalar") {
                    k
                } else {
                    None
                }
            }
            Node::Func(f, args) if keeps_angle(*f) => self.of(args.first()?),
            Node::Func(..) => Some("scalar"),
            _ => None,
        }
    }

    fn sum(&mut self, args: &'a [Expr]) -> Result<Option<&'a str>> {
        let mut known = None;
        for term in args.iter().filter(|e| e.has_units() || !e.is_zero()) {
            if let Some(next) = self.of(term) {
                require_same_kind(known, Some(next))?;
                known = Some(next);
            }
        }
        Ok(known)
    }

    fn product(&mut self, args: &'a [Expr]) -> Option<&'a str> {
        let mut factors = args
            .iter()
            .map(|e| (e, self.of(e)))
            .filter(|(_, k)| *k != Some("scalar"));
        let Some(a) = factors.next() else {
            return Some("scalar");
        };
        let Some(b) = factors.next() else {
            return a.1;
        };
        if let Some(c) = factors.next() {
            // Flattened form of (rad / s) / cycle.
            if factors.next().is_none()
                && [(a, b, c), (b, c, a), (c, a, b)]
                    .into_iter()
                    .any(|(inverse, x, y)| {
                        inverse_cycle(inverse.0) && (self.angle_rate(x, y) || self.angle_rate(y, x))
                    })
            {
                return Some("frequency");
            }
            return None;
        }
        if self.angle_rate(a, b) || self.angle_rate(b, a) {
            Some("angular_frequency")
        } else if (a.1 == Some("angular_frequency") && inverse_cycle(b.0))
            || (b.1 == Some("angular_frequency") && inverse_cycle(a.0))
        {
            Some("frequency")
        } else {
            None
        }
    }

    fn angle_rate(&mut self, (_, angle): Factor<'a>, (rate, kind): Factor<'a>) -> bool {
        angle == Some("angle")
            && (kind == Some("frequency")
                || inverse_base(rate).and_then(|base| self.of(base)) == Some("time"))
    }
}

fn inverse_base(e: &Expr) -> Option<&Expr> {
    match e.node() {
        Node::Pow([base, exponent]) if *exponent == e.context().integer(-1) => Some(base),
        _ => None,
    }
}

fn inverse_cycle(e: &Expr) -> bool {
    inverse_base(e).and_then(unit_name) == Some("cycle")
}

pub(super) fn check_sum(args: &[Expr]) -> Result<()> {
    Kinds::default().sum(args)?;
    Ok(())
}

pub(crate) fn product_kind(args: &[Expr]) -> Option<&str> {
    Kinds::default().product(args)
}

pub(super) fn require_same_kind(left: Option<&str>, right: Option<&str>) -> Result<()> {
    if let (Some(left), Some(right)) = (left, right)
        && left != right
    {
        return Err(Error::InvalidArgument(format!(
            "incompatible quantity kinds: {left} and {right}"
        )));
    }
    Ok(())
}

/// Check a conversion or substitution after dimensions have been checked.
pub fn require_compatible_kinds(left: &Expr, right: &Expr) -> Result<()> {
    let mut kinds = Kinds::default();
    require_same_kind(kinds.of(left), kinds.of(right))
}

fn keeps_angle(f: Func) -> bool {
    matches!(f, Func::Abs | Func::Re | Func::Im | Func::Conjugate)
}

fn accepts_angle(f: Func) -> bool {
    matches!(
        f,
        Func::Sin
            | Func::Cos
            | Func::Tan
            | Func::Cot
            | Func::Sec
            | Func::Csc
            | Func::Exp
            | Func::Sign
    )
}

/// Feed radians (and scalar ratios) to the evaluator, never the raw degree
/// number. If a unit-bearing symbol's magnitude is unknown, keep the whole
/// argument so checked reconstruction can normalize it after substitution.
pub(crate) fn function_arguments(cx: &Context, f: Func, args: &[Expr]) -> Result<Vec<Expr>> {
    require_dimensionless(args)?;
    let mut kinds = Kinds::default();
    args.iter()
        .map(|arg| {
            let k = kinds.of(arg);
            if k == Some("angle") && keeps_angle(f) {
                return Ok(arg.clone());
            }
            if k != Some("angle") || !accepts_angle(f) {
                require_same_kind(k, Some("scalar"))?;
            }
            Ok(scalar_magnitude(cx, arg)?.unwrap_or_else(|| arg.clone()))
        })
        .collect()
}

fn scalar_magnitude(cx: &Context, e: &Expr) -> Result<Option<Expr>> {
    if !e.has_units() {
        return Ok(Some(e.clone()));
    }
    crate::recursion::nested(|| {
        Ok(match e.node() {
            Node::Compound(Compound::Ext(UNIT), args) => args.get(UNIT_KIND_FIELD + 1).cloned(),
            Node::Add(args) | Node::Mul(args) => {
                let mut scalars = Vec::with_capacity(args.len());
                for arg in args {
                    let Some(value) = scalar_magnitude(cx, arg)? else {
                        return Ok(None);
                    };
                    scalars.push(value);
                }
                Some(if matches!(e.node(), Node::Add(_)) {
                    cx.add(scalars)?
                } else {
                    cx.mul(scalars)?
                })
            }
            Node::Pow([base, exponent]) => {
                match (scalar_magnitude(cx, base)?, scalar_magnitude(cx, exponent)?) {
                    (Some(base), Some(exponent)) => Some(cx.pow(&base, &exponent)?),
                    _ => None,
                }
            }
            _ => None,
        })
    })?
}
