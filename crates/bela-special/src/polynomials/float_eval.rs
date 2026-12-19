//! Rounded evaluation of a rational polynomial at an exact dyadic point.
use crate::number::Float;
use crate::{Context, Expr, Node, Number};
use bela_mp::mpf::{self as mp, Mpf, Rnd};

/// A wide exponent need not materialize a wide integer. Use directed MP
/// arithmetic on canonical monomials, and return a Float only if the lower
/// and upper bounds round identically at the output precision.
pub(super) fn rounded_wide(c: &Context, p: &Expr, d: &Expr, x: &Float) -> Option<Expr> {
    let terms = match p.node() {
        Node::Add(terms) => &terms[..],
        _ => std::slice::from_ref(p),
    };
    let monomials = terms
        .iter()
        .map(|term| {
            let (coeff, power) = c.as_coeff_mul(term);
            let (num, den) = coeff.as_fraction()?;
            let n = if power.is_one() {
                0.into()
            } else if power == *d {
                1.into()
            } else if let Node::Pow([base, exp]) = power.node()
                && base == d
                && let Some(Number::Integer(n)) = exp.as_number()
                && !n.is_negative()
            {
                n.to_big()
            } else {
                return None;
            };
            let negative = num.is_negative() ^ (x.is_negative() && n.bit(0));
            Some((num.abs().to_big(), den.to_big(), n, negative))
        })
        .collect::<Option<Vec<_>>>()?;
    let input = mp::mpf_abs(x.mpf(), 0, Rnd::Nearest);
    let prec = x.prec();
    for extra in [16, 64, 256, 1024] {
        let work = prec.checked_add(extra)?;
        let bound = |rnd| {
            let mut acc = Mpf::zero();
            for (num, den, n, negative) in &monomials {
                let direction = match (rnd, *negative) {
                    (Rnd::Floor, true) => Rnd::Ceiling,
                    (Rnd::Ceiling, true) => Rnd::Floor,
                    _ => rnd,
                };
                let a = mp::from_rational(num, den, work, direction).ok()?;
                let b = mp::mpf_pow_int(&input, n, work, direction).ok()?;
                let mut value = mp::mpf_mul(&a, &b, work, direction);
                if *negative {
                    value = mp::mpf_neg(&value, 0, Rnd::Nearest);
                }
                acc = bela_mp::wide_mpf::mpf_add(&acc, &value, work, rnd).ok()?;
            }
            Some(mp::mpf_pos(&acc, prec, Rnd::Nearest))
        };
        let lower = bound(Rnd::Floor)?;
        if lower == bound(Rnd::Ceiling)? {
            return Some(c.float_mpf(lower, prec, false));
        }
    }
    None
}
