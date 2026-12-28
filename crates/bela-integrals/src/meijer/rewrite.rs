//! Symbolic normalization and Prudnikov §8.4 formula lookup (SymPy 1.14).
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
use super::super::has;
use super::*;
use crate::assume::facts;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

/// Exact coefficient/exponent extraction. Additions are accepted only when
/// every term has the same exponent; no numeric fitting is involved.
pub(super) fn monomial(c: &Context, f: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    if !has(f, x) {
        return Some((f.clone(), c.zero()));
    }
    if f == x {
        return Some((c.one(), c.one()));
    }
    match f.node() {
        Node::Pow([b, e]) if !has(e, x) => {
            if b == x {
                return Some((c.one(), e.clone()));
            }
            let (a, p) = monomial(c, b, x)?;
            // Splitting a nonintegral power requires a positive factor.
            if !a.is_one()
                && facts(e).integer() != Some(true)
                && facts(&a).positive() != Some(true)
                && !(facts(x).positive() == Some(true) && facts(&p).real() == Some(true))
            {
                return None;
            }
            let exponent = c.mul_(vec![p.clone(), e.clone()]);
            // Pulling out a positive coefficient does not authorize power
            // denesting: sqrt(x**2) is not x for a general complex x.
            // Let Pow's branch-aware evaluation prove that the variable part
            // really is a single power, as _get_coeff_exp requires.
            let nested = c.pow_(&c.pow_(x, &p), e);
            if nested != c.pow_(x, &exponent) {
                return None;
            }
            Some((c.pow_(&a, e), exponent))
        }
        Node::Mul(v) => {
            let mut coeff = c.one();
            let mut power = c.zero();
            for a in v.iter() {
                let (b, p) = monomial(c, a, x)?;
                coeff = c.mul_(vec![coeff, b]);
                power = c.add_(vec![power, p]);
            }
            Some((coeff, power))
        }
        Node::Add(v) => {
            let mut coefficients = vec![];
            let mut power = None;
            for a in v.iter() {
                let (b, p) = monomial(c, a, x)?;
                if power.as_ref().is_some_and(|q| *q != p) {
                    return None;
                }
                power = Some(p);
                coefficients.push(b);
            }
            Some((c.add_(coefficients), power?))
        }
        _ => None,
    }
}
/// The message prefix that makes an `InvalidArgument` SymPy's
/// `_CoeffExpValueError` (a `ValueError`) on the Python side.
pub const COEFF_EXP_ERROR: &str = "_CoeffExpValueError: ";

/// `_get_coeff_exp(expr, x)`: `(c, b)` with `expr == c*x**b`, raising
/// `_CoeffExpValueError` otherwise.
///
/// `expand_power_base(powsimp(expr)).as_coeff_mul(x)`, where a non-rational
/// `Number` (`oo`, `-oo`, `nan`) ignores `x` and is its own dependent factor,
/// "not of the form a*x**b".
pub(crate) fn get_coeff_exp(c: &Context, expr: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
    use crate::build::power_options::Combine;
    let e = c.expand_power_base_(&c.powsimp(expr, false, Combine::All, false));
    // bela: a finite float is a constant, `e*x**0`.
    if matches!(e.node(), Node::Number(_)) {
        return Ok((e, c.zero()));
    }
    let irrational_number = match e.node() {
        Node::Special(s) => matches!(
            s,
            Special::Infinity | Special::NegativeInfinity | Special::NaN
        ),
        _ => false,
    };
    let (coefficient, m) = if irrational_number {
        if facts(&e).negative() == Some(true) {
            (c.int(-1), vec![c.neg_(&e)])
        } else {
            (c.one(), vec![e.clone()])
        }
    } else {
        c.as_coeff_mul_deps(&e, x)
    };
    let m = match m.as_slice() {
        [] => return Ok((coefficient, c.zero())),
        [m] => m.clone(),
        _ => {
            return Err(crate::error::Error::Unpack {
                expected: 1,
                got: m.len(),
            });
        }
    };
    if let Node::Pow([base, exponent]) = m.node() {
        if base != x {
            return Err(crate::error::Error::InvalidArgument(format!(
                "{COEFF_EXP_ERROR}expr not of form a*x**b"
            )));
        }
        return Ok((coefficient, exponent.clone()));
    }
    if m == *x {
        return Ok((coefficient, c.one()));
    }
    Err(crate::error::Error::InvalidArgument(format!(
        "{COEFF_EXP_ERROR}expr not of form a*x**b: {expr}"
    )))
}

pub(super) fn rational(e: &Expr) -> bool {
    e.as_number()
        .is_some_and(|n| matches!(n, Number::Integer(_) | Number::Rational(_)))
}
pub(super) fn integer(e: &Expr) -> Option<i64> {
    e.as_number()?.as_integer()?.to_i64()
}

pub(super) fn split(c: &Context, f: &Expr, x: &Expr) -> (Expr, Expr, Expr) {
    // `f = expand_power_base(f)`
    let f = &c.expand_power_base_(f);
    let args = match f.node() {
        Node::Mul(v) => v.to_vec(),
        _ => vec![f.clone()],
    };
    let mut a = vec![];
    let mut p = vec![];
    let mut rest = vec![];
    // `_split_mul` takes a power out only when its base is `c*x`
    // (`base.as_coeff_mul(x) == (c, (x,))`): sqrt(x**(5/3)) stays, and
    // (b*x)**(-1/3) splits into b**(-1/3) and x**(-1/3) whatever b is.
    let cx = |b: &Expr| -> Option<Expr> {
        [b.clone(), c.expand_mul_(b)].iter().find_map(|b| {
            let (k, t) = c.as_independent(b, std::slice::from_ref(x), Some(false));
            (t == *x).then_some(k)
        })
    };
    for t in args {
        if let Node::Pow([b, e]) = t.node()
            && has(&t, x)
        {
            match (!has(e, x)).then(|| cx(b)).flatten() {
                Some(k) => {
                    a.push(c.pow_(&k, e));
                    p.push(e.clone());
                }
                None => rest.push(t),
            }
            continue;
        }
        if let Some((b, s)) = monomial(c, &t, x) {
            a.push(b);
            p.push(s)
        } else {
            rest.push(t)
        }
    }
    (c.mul_(a), c.add_(p), c.mul_(rest))
}
pub(super) fn inflate(c: &Context, g: &G, n: i64) -> (Expr, G) {
    let v = (g.an.len() + g.ap.len()) as i64 - (g.bm.len() + g.bq.len()) as i64;
    let nf = c.int(n);
    let expo = c.add_(vec![c.one(), g.nu(c), c.mj_rat(v, 2)]);
    let coeff = c.div_(
        &c.pow_(&nf, &expo),
        &c.pow_(
            &c.mul_(vec![c.int(2), c.special(Special::Pi)]),
            &c.mj_rat((n - 1) * g.delta2(), 2),
        ),
    );
    let tr = |p: &[Expr]| {
        p.iter()
            .flat_map(|a| {
                (0..n)
                    .map(|i| c.div_(&c.add_(vec![a.clone(), c.int(i)]), &nf))
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    (
        coeff,
        G {
            an: tr(&g.an),
            ap: tr(&g.ap),
            bm: tr(&g.bm),
            bq: tr(&g.bq),
            argument: c.mul_(vec![c.pow_(&g.argument, &nf), c.pow_(&nf, &c.int(n * v))]),
        },
    )
}

/// Innermost affine arguments are the upstream splitting-point heuristic.
pub(super) fn splitting_points(c: &Context, f: &Expr, x: &Expr) -> Result<Vec<Expr>> {
    #[allow(clippy::too_many_arguments)]
    fn visit(
        c: &Context,
        f: &Expr,
        x: &Expr,
        pattern: &Expr,
        p: &Expr,
        q: &Expr,
        prune: bool,
        seen: &mut std::collections::HashSet<Expr>,
        out: &mut Vec<Expr>,
    ) -> Result<()> {
        use crate::error::Error;
        use crate::manual::util::mget;
        if !crate::build::matching::is_expr(f) {
            return Ok(());
        }
        // A repeated subexpression adds the points it added before. With
        // `prune`: `p` and `q` exclude `x`, so where `x` does not occur `p`
        // can only match 0, here and below.
        if !seen.insert(f.clone()) || (prune && !crate::build::matching::has_subexpr(f, x)) {
            return Ok(());
        }
        // A power or function application containing `x` is not `p*x + q`
        // with `p, q` free of `x` (its quotient by `x` keeps `x`, and it
        // is a single term): only its arguments can match. Nor is a
        // product without a factor `x` or a sum among its factors: its
        // quotient by `x` keeps `x` too, and splitting off its numeric
        // coefficient or collecting in `x` leaves such terms.
        let single = prune
            && match f.node() {
                Node::Pow(_) | Node::Func(..) | Node::Apply(..) => true,
                Node::Mul(xs) => {
                    !f.is_ordered()
                        && !xs
                            .iter()
                            .any(|a| a == x || matches!(a.node(), Node::Add(_) | Node::Mul(_)))
                }
                _ => false,
            };
        if let Some(m) = (!single)
            .then(|| c.pattern_match(f, pattern, false))
            .transpose()?
            .flatten()
        {
            if !m.0.is_empty() {
                let a = mget(&m, p).ok_or_else(|| Error::Key(p.to_string()))?;
                if !a.is_zero() {
                    let b = mget(&m, q).ok_or_else(|| Error::Key(q.to_string()))?;
                    let root = c.neg_(&c.div_(&b, &a));
                    if !out.contains(&root) {
                        out.push(root);
                    }
                    return Ok(());
                }
            }
        }
        for argument in f.args() {
            visit(c, argument, x, pattern, p, q, prune, seen, out)?;
        }
        Ok(())
    }
    let p = c.mwild("p", std::slice::from_ref(x))?;
    let q = c.mwild("q", std::slice::from_ref(x))?;
    let pattern = c.add_(vec![c.mul_(vec![p.clone(), x.clone()]), q.clone()]);
    let mut out = vec![];
    // `nan` absorbs `p*x` (it matches with `p = nan`) and the infinities
    // turn quotients and coefficients around, which defeats the reasoning
    // behind pruning: integrands with them are searched in full.
    let prune = !crate::traverse::any_post_order(std::slice::from_ref(f), |n| {
        matches!(
            n.node(),
            Node::Special(
                Special::NaN
                    | Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
            )
        )
    });
    let mut seen = std::collections::HashSet::new();
    visit(c, f, x, &pattern, &p, &q, prune, &mut seen, &mut out)?;
    crate::order::ordered(&mut out);
    Ok(out)
}

/// exp_polar(0) is the identity on the logarithmic surface; dropping it
/// does not identify different sheets.
pub(super) fn strip_polar_zero(c: &Context, e: &Expr) -> Expr {
    c.replace_bottom_up(e, &mut |n| {
        Ok(
            if matches!(n.node(),Node::Func(Func::ExpPolar,a) if a[0].is_zero()) {
                Some(c.one())
            } else {
                None
            },
        )
    })
    // It fails only when the work is stopped, and then nothing is used.
    .unwrap_or_else(|_| e.clone())
}

/// Project a completed Mellin result with the ordinary unpolarify rules.
/// Polar lifts beneath fractional powers retain their branch information;
/// manually stripping those lifts changes the antiderivative's exact form.
pub(super) fn project(c: &Context, e: &Expr) -> Result<Expr> {
    c.unpolarify(e, false)
}

/// The restricted polarify(lift=True) used on lookup substitutions. Sums
/// pause their numeric terms; function arguments resume lifting. This is
/// essential for arg/exp coefficients on a complex finite ray.
pub(super) fn polar_coefficient(c: &Context, e: &Expr) -> Result<Expr> {
    fn lift(c: &Context, e: &Expr, pause: bool) -> Result<Expr> {
        if crate::build::polar::is_polar(e) {
            return Ok(e.clone());
        }
        if !pause && (crate::assume::is_number(e) || matches!(e.node(), Node::Symbol(_))) {
            return Ok(c.func_(Func::PolarLift, vec![e.clone()]));
        }
        if e.args().is_empty() {
            return Ok(e.clone());
        }
        let child_pause = if matches!(e.node(), Node::Add(_)) {
            true
        } else if matches!(e.node(), Node::Func(_, _)) {
            false
        } else {
            pause
        };
        let args = crate::order::sympy_args(e)
            .iter()
            .map(|a| lift(c, a, child_pause))
            .collect::<Result<Vec<_>>>()?;
        let r = c.rebuild(e.node(), args)?;
        Ok(if matches!(e.node(), Node::Add(_)) {
            c.func_(Func::PolarLift, vec![r])
        } else {
            r
        })
    }
    let lifted = c.unpolarify(&lift(c, e, false)?, true)?;
    let polar = |e: &Expr| {
        crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(crate::build::polar::is_polar)
    };
    // The pattern's factor in `exp(-t)`; everything else is a plain number.
    let turn = c.exp_polar_(&c.mul_(vec![c.int(-1), c.imaginary_unit(), c.pi()]));
    if c.make_mul_args(e).iter().any(|a| *a != turn && polar(a)) {
        return Ok(lifted);
    }
    principal(c, &lifted)
}

/// A lifted product of plain factors on the sheet of their product: each
/// factor was lifted for itself, so the arguments of `-1`, `I`, and a negative
/// symbol can add up to more than `pi`.
fn principal(c: &Context, e: &Expr) -> Result<Expr> {
    let i_pi = c.mul_(vec![c.imaginary_unit(), c.pi()]);
    let mut turns = c.zero();
    let mut rest = vec![];
    let mut negative = false;
    for a in c.make_mul_args(e) {
        match a.node() {
            Node::Func(Func::ExpPolar, u) => {
                turns = c.add_(vec![turns, c.div_(&u[0], &i_pi)]);
            }
            Node::Func(Func::PolarLift, v) if facts(&v[0]).negative() == Some(true) => {
                turns = c.add_(vec![turns, c.one()]);
                rest.push(c.neg_(&v[0]));
                negative = true;
            }
            _ => rest.push(a),
        }
    }
    let rest = c.mul_(rest);
    let Some(angle) = turns.as_number().and_then(Number::to_big_rational) else {
        return Ok(e.clone());
    };
    let one = num_rational::BigRational::from_integer(1.into());
    let far = num_traits::Signed::abs(&angle) > one && facts(&rest).positive() == Some(true);
    if !negative && !far {
        return Ok(e.clone());
    }
    // angle - 2*k in (-1, 1]
    let two = &one + &one;
    let k = ((&angle - &one) / &two).ceil();
    let angle = c.number(Number::from_big_rational(angle - two * k));
    Ok(c.mul_(vec![c.exp_polar_(&c.mul_(vec![angle, i_pi])), rest]))
}

/// Polar denesting restricted to integration-generated monomial products.
/// Branch-sensitive functions are held while the existing scalar helper
/// normalizes the outside factors; their arguments keep winding information.
pub(super) fn normalize(c: &Context, e: &Expr) -> Result<Expr> {
    let scalar_power = |base: &Expr, exponent: &Expr| {
        let power = c.pow_(base, exponent);
        if base.as_number().is_some_and(Number::is_positive) {
            c.powdenest(&power)
        } else {
            power
        }
    };
    let e = c.replace_bottom_up(e, &mut |n| {
        let Node::Pow([base, power]) = n.node() else {
            return Ok(None);
        };
        if facts(power).integer() == Some(true) {
            return Ok(None);
        }
        match base.node() {
            // Scalar powers must be normalized before polar lifting holds
            // a numerical complex expression opaque. For example 4**(I/2)
            // becomes 2**I without assuming anything about a variable.
            Node::Number(numeric) if numeric.is_positive() => {
                let denested = c.powdenest(n);
                Ok((denested != *n).then_some(denested))
            }
            Node::Mul(v) => {
                let mut out = vec![];
                for a in v.iter() {
                    if a.as_number().is_some_and(|v| v.is_negative()) {
                        out.push(scalar_power(&c.neg_(a), power));
                        out.push(c.func_(
                            Func::ExpPolar,
                            vec![c.mul_(vec![
                                c.imaginary_unit(),
                                c.special(Special::Pi),
                                power.clone(),
                            ])],
                        ));
                    } else {
                        out.push(scalar_power(a, power));
                    }
                }
                Ok(Some(c.mul_(out)))
            }
            Node::Pow([b, p])
                if matches!(b.node(), Node::Symbol(_)) || crate::build::polar::is_polar(b) =>
            {
                Ok(Some(c.pow_(b, &c.mul_(vec![p.clone(), power.clone()]))))
            }
            _ => Ok(None),
        }
    })?;
    let mut forward = crate::hash::ExprMap::default();
    let mut back = crate::hash::ExprMap::default();
    // Residual Hyper arguments must participate in polar powdenest:
    // (-z)*exp_polar(I*pi) continues to z*exp_polar(2*I*pi), not z.
    for a in crate::traverse::post_order(std::slice::from_ref(&e)) {
        if matches!(
            a.node(),
            Node::Func(
                Func::Lowergamma
                    | Func::Uppergamma
                    | Func::Expint
                    | Func::Ei
                    | Func::Besselj
                    | Func::Besseli
                    | Func::Besselk
                    | Func::Bessely,
                _
            )
        ) {
            let d = c.dummy(Some("g"), &[], None)?;
            forward.insert(a.clone(), d.clone());
            back.insert(d, a);
        }
    }
    let held = c.xreplace_one(&e, &forward);
    let normalized = c.hx_powdenest_polar(&held, None)?;
    Ok(c.xreplace_one(&normalized, &back))
}

/// polarify(subs=False, lift=False), for the hypergeometric lowergamma seed.
/// Only numeric factors are lifted; symbolic powers remain shared with the
/// integration prefactor, and sums pause lifting as in the reference.
pub(super) fn polar_numbers(c: &Context, e: &Expr) -> Result<Expr> {
    fn visit(c: &Context, e: &Expr, pause: bool) -> Result<Expr> {
        if crate::build::polar::is_polar(e) {
            return Ok(e.clone());
        }
        if !pause && crate::assume::is_number(e) {
            return Ok(c.func_(Func::PolarLift, vec![e.clone()]));
        }
        if e.args().is_empty() {
            return Ok(e.clone());
        }
        let child_pause = if matches!(e.node(), Node::Add(_)) {
            true
        } else if matches!(e.node(), Node::Func(_, _)) {
            false
        } else {
            pause
        };
        let args = crate::order::sympy_args(e)
            .iter()
            .map(|a| visit(c, a, child_pause))
            .collect::<Result<Vec<_>>>()?;
        c.rebuild(e.node(), args)
    }
    visit(c, e, false).map(|e| strip_polar_zero(c, &e))
}

#[cfg(test)]
#[path = "rewrite/normalization_tests.rs"]
mod normalization_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MeijerRewriteContext {
    /// Luke §5.2 (5), Gauss multiplication on all parameter groups.
    fn meijer_inflate(&self, e: &Expr, n: i64) -> Result<Option<(Expr, Expr)>>;
    fn meijer_rewrite1(&self, f: &Expr, x: &Expr) -> Result<Option<Rewrite1>>;
    fn meijer_rewrite1_mode(&self, f: &Expr, x: &Expr, recursive: bool)
    -> Result<Option<Rewrite1>>;
}

impl MeijerRewriteContext for crate::Context {
    fn meijer_inflate(&self, e: &Expr, n: i64) -> Result<Option<(Expr, Expr)>> {
        if n <= 0 {
            return Err(crate::error::Error::InvalidArgument(
                "inflation degree must be a positive integer".into(),
            ));
        }
        let Some(g) = G::from_expr(e) else {
            return Ok(None);
        };
        let (a, h) = inflate(self, &g, n);
        Ok(Some((a, h.expr(self)?)))
    }
    fn meijer_rewrite1(&self, f: &Expr, x: &Expr) -> Result<Option<Rewrite1>> {
        self.meijer_rewrite1_mode(f, x, true)
    }
    fn meijer_rewrite1_mode(
        &self,
        f: &Expr,
        x: &Expr,
        recursive: bool,
    ) -> Result<Option<Rewrite1>> {
        let (coefficient, power, rest) = split(self, f, x);
        let Some(rewrite) = self.meijer_rewrite_single_mode(&rest, x, recursive)? else {
            return Ok(None);
        };
        Ok(Some(Rewrite1 {
            coefficient,
            power: self.pow_(x, &power),
            rewrite,
        }))
    }
}
