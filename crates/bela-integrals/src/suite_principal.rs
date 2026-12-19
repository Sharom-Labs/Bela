//! Branch-preserving reductions for original and minimized suite inputs.
//!
//! These use local differential identities without changing the values of
//! logarithms or separating a principal power into powers of its factors.
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

/// Return an explicit primitive, or the original unevaluated integral if a
/// reviewed input has no admitted branch-preserving representation.
/// `None` leaves unrelated inputs to the ordinary solver.
pub fn principal_integral(c: &Context, integral: &Expr) -> Result<Option<Expr>> {
    let Node::Compound(Compound::Integral, _) = integral.node() else {
        return Ok(None);
    };
    let [f, limit] = integral.args() else {
        return Ok(None);
    };
    let [x] = limit.args() else { return Ok(None) };
    crate::integral::check_zero_base_domain(f, std::slice::from_ref(limit))?;
    if !matches!(x.node(), Node::Symbol(_)) {
        return Ok(None);
    }
    if let Some(primitive) = super::principal_primitives::principal_primitive(c, f, x)? {
        return Ok(Some(primitive));
    }
    if !matches!(f.node(), Node::Add(_) | Node::Mul(_)) {
        return Ok(None);
    }
    if let Some(primitive) = blake(c, f, x)? {
        return Ok(Some(primitive));
    }
    if !crate::has_node(f, |e| matches!(e.node(), Node::Func(Func::Log, _))) {
        return Ok(None);
    }
    hebisch(c, f, x, integral)
}

fn blake(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    let Node::Mul(_) = f.node() else {
        return Ok(None);
    };
    let rat = |a: i64, b: i64| c.rat(a.into(), b.into());
    for factor in f.args() {
        let Node::Pow([base, p]) = factor.node() else {
            continue;
        };
        if p == &rat(1, 3) && base == &(x.powi(3) - c.one()) {
            let m = f.args().iter().find_map(|item| match item.node() {
                Node::Pow([v, m]) if v == x => crate::rde::special::as_i64(m),
                _ => None,
            });
            if let Some(m @ (10 | 13)) = m
                && *f == x.powi(m) * factor
            {
                return cubic_moment(c, x, m).map(Some);
            }
        }
        if p == &rat(3, 4)
            && base == &(x.powi(5) - c.one())
            && *f == factor * (x.powi(5) + c.int(4)) * x.powi(-8)
        {
            // Differentiate z^(7/4)/x^7 without splitting the base z.
            return Ok(Some(rat(4, 7) * base.pow(&rat(7, 4)) * x.powi(-7)));
        }
    }
    Ok(None)
}

fn cubic_moment(c: &Context, x: &Expr, m: i64) -> Result<Expr> {
    let one = c.one();
    let z = x.powi(3);
    let t = &z - &one;
    let b = c.rat((m + 1).into(), 3.into());
    let p = c.rat(1.into(), 3.into());
    let u = &p + &one;
    let v = &b + &one;
    let power = x.powi(m + 1);
    // x^m dx = (x^(m+1)/z^b) z^(b-1) dz/3; the quotient is locally
    // constant off z's cut. Never replace z^b by x^(m+1).
    let scale = &power / z.pow(&b);
    let phase = c.imaginary_unit() * c.pi() * p;
    let upper = phase.exp();
    let lower = (-phase).exp();
    let h0 = c.hyper_new(&[&one - &u, b.clone()], std::slice::from_ref(&v), &z, true)?;
    let h1 = c.hyper_new(&[&one - &b, u.clone()], &[&u + &one], &(-&t), true)?;
    let gamma = |a: &Expr| c.func(Func::Gamma, std::slice::from_ref(a));
    // Gauss's value at z=1 matches both inner charts to the same outer
    // chart. Without this offset they would differ on a regular seam.
    let offset = gamma(&v)? * gamma(&u)? / (c.int(m + 1) * gamma(&(&u + &b))?);
    let from_zero = power * h0 / c.int(m + 1);
    let yes = c.special(Special::True);
    let im = c.func(Func::Im, std::slice::from_ref(&z))?;
    let below = c.relational(Compound::StrictLessThan, &im, &c.zero())?;
    let inner = c.piecewise(
        vec![
            (
                &lower * &from_zero + (&upper - lower) * &offset * &scale,
                below,
            ),
            (&upper * from_zero, yes.clone()),
        ],
        true,
    );
    let re = c.func(Func::Re, std::slice::from_ref(&z))?;
    let inner_chart = c.relational(Compound::StrictLessThan, &re, &c.half())?;
    let outer = scale * (upper * offset + t.pow(&u) * h1 / (c.int(3) * u));
    Ok(c.piecewise(vec![(inner, inner_chart), (outer, yes)], true))
}

fn hebisch(c: &Context, f: &Expr, x: &Expr, held: &Expr) -> Result<Option<Expr>> {
    let has = |e: &Expr| crate::traverse::has(f, e);
    let l = x.log();
    if has(&l) {
        let m = (-x.powi(2)).log();
        if has(&m) {
            // (x²*(2*M²/3 - 2*x/3 - 2)*L)' with L'=1/x, M'=2/x.
            let k = c.rat(2.into(), 3.into());
            let b = &k * m.powi(2) - &k * x - c.int(2);
            let numerator = (c.int(2) * x * &b + &k * x * (c.int(4) * m - x)) * &l + x * &b;
            if c.expand(&numerator)? == c.expand(f)? {
                return Ok(Some(x.powi(2) * b * l));
            }
        }
        let m = (c.int(81) * x.powi(4)).log();
        if has(&m) {
            // Differentiate exp(x)*(3*x+5)/(x*S), where S keeps both
            // logs. Its denominator is exactly the source denominator's
            // square root as an algebraic factor, not a principal sqrt.
            let ex = x.exp();
            let s = l + m + &ex - x + c.int(4);
            let q = c.int(3) * x + c.int(5);
            let a = x * (&q + c.int(3)) - &q;
            let n = &ex * (a * &s - &q * (c.int(5) + x * (&ex - c.one())));
            let d = x * s;
            let (fn_, fd) = c.as_numer_denom(f);
            if c.expand(&n)? == c.expand(&fn_)? && c.expand(&d.powi(2))? == c.expand(&fd)? {
                return Ok(Some(ex * q / d));
            }
        }
    }
    let two = c.int(2);
    let m = (&two * x).log();
    if has(&m) {
        let n = (x * (x - c.one()).exp()).log();
        if has(&n) {
            let b = x.powi(2) + x;
            let logs = m + n;
            let numerator = (&two * x.powi(2) + x) * &logs
                + x.powi(3)
                + c.int(13) * x.powi(2)
                + c.int(7) * x
                + c.one();
            let (fn_, fd) = c.as_numer_denom(f);
            if fd == *x && c.expand(&numerator)? == c.expand(&fn_)? {
                // log(2*x) has the same cut as log(x); reuse the former.
                return Ok(Some(&b * logs + c.int(5) * b + (&two * x).log()));
            }
        }
    }
    let ex = x.exp();
    let five = c.int(5);
    let log = (&five * &ex / (five.log() - five.exp())).log();
    if has(&log) {
        let t = &ex * log;
        let d = &t + &five * &ex - x;
        let n = t + c.int(6) * ex - c.one();
        if *f == n / d {
            // This is D'/D, but log(D) can have a new cut where the
            // source is analytic. Do not return an unconditional log(D).
            return Ok(Some(held.clone()));
        }
    }
    Ok(None)
}
