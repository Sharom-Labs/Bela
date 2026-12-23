//! The unilateral z-transform `Sum(f(n)*z**(-n), (n, 0, oo))` and its
//! inverse. SymPy has neither.
//!
//! Forward: a term `c*n**k*r**n*g(n)`, with `g` one of 1, `1/n!`, and a sine
//! or cosine (circular or hyperbolic) of an affine argument, is `-z*d/dz`
//! applied `k` times to the transform of `r**n*g(n)`. Inverse: partial
//! fractions of `F(z)/z`, one residue of `F(z)*z**(n - 1)` for each pole.
//! See Oppenheim and Schafer, Discrete-Time Signal Processing, chapter 3.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::has;
use crate::Result;
use crate::assume::{Fact, ask};
use crate::error::Error;
use crate::expr::{Context, Expr, Func, Node, Special};
use bela_solvers::ode_helpers as u;

/// The largest power of `n` and the last single nonzero term handled in
/// closed form.
const MAX_ORDER: i64 = 64;

/// A transform and the radius outside which its series converges.
pub struct ZTransform {
    pub value: Expr,
    pub radius: Expr,
}

/// `(p, q)` with `e = p*n + q`.
fn affine(c: &Context, e: &Expr, n: &Expr) -> Result<Option<(Expr, Expr)>> {
    let p = crate::diff::diff(e, n)?;
    if has(&p, n) {
        return Ok(None);
    }
    Ok(Some((p, c.subs(e, n, &c.zero())?)))
}

fn small(e: &Expr) -> Option<i64> {
    let k = e.as_number()?.as_integer()?.to_i64()?;
    (0..=MAX_ORDER).contains(&k).then_some(k)
}

/// `n*(n - 1)*...*(n - k + 1)/k!`.
fn choose(c: &Context, n: &Expr, k: i64) -> Expr {
    let factors = (0..k).map(|i| c.div_(&c.sub_(n, &c.int(i)), &c.int(i + 1)));
    c.mul_(factors.collect())
}

/// The factors of a term of the sequence.
struct Term {
    coefficient: Expr,
    base: Expr,
    order: i64,
    wave: Option<(Func, Expr, Expr)>,
    inverse_factorial: bool,
    /// The one index where the term isn't zero.
    only_at: Option<i64>,
}

fn split(c: &Context, term: &Expr, n: &Expr) -> Result<Option<Term>> {
    let mut t = Term {
        coefficient: c.one(),
        base: c.one(),
        order: 0,
        wave: None,
        inverse_factorial: false,
        only_at: None,
    };
    let is_factorial = |e: &Expr| matches!(e.node(), Node::Func(Func::Factorial, a) if a[0] == *n);
    for factor in c.make_mul_args(term) {
        if !has(&factor, n) {
            t.coefficient = c.mul_(vec![t.coefficient, factor]);
            continue;
        }
        if factor == *n {
            t.order += 1;
            continue;
        }
        let power = match factor.node() {
            Node::Pow([b, e]) => Some((b.clone(), e.clone())),
            Node::Func(Func::Exp, a) => Some((c.special(Special::E), a[0].clone())),
            _ => None,
        };
        if let Some((b, e)) = power {
            if b == *n {
                let Some(k) = small(&e) else { return Ok(None) };
                t.order += k;
            } else if is_factorial(&b) && e == c.int(-1) && !t.inverse_factorial {
                t.inverse_factorial = true;
            } else if !has(&b, n) {
                let Some((p, q)) = affine(c, &e, n)? else {
                    return Ok(None);
                };
                t.base = c.mul_(vec![t.base, c.pow_(&b, &p)]);
                t.coefficient = c.mul_(vec![t.coefficient, c.pow_(&b, &q)]);
            } else {
                return Ok(None);
            }
            continue;
        }
        let Node::Func(f, args) = factor.node() else {
            return Ok(None);
        };
        match f {
            Func::Sin | Func::Cos | Func::Sinh | Func::Cosh if t.wave.is_none() => {
                let Some((p, q)) = affine(c, &args[0], n)? else {
                    return Ok(None);
                };
                t.wave = Some((*f, p, q));
            }
            Func::KroneckerDelta if args.len() == 2 && t.only_at.is_none() => {
                let at = if args[0] == *n { &args[1] } else { &args[0] };
                let Some(k) = small(at) else { return Ok(None) };
                t.only_at = Some(k);
            }
            _ => return Ok(None),
        }
    }
    Ok((t.order <= MAX_ORDER).then_some(t))
}

fn transform_term(c: &Context, term: &Expr, n: &Expr, z: &Expr) -> Result<Option<ZTransform>> {
    let Some(t) = split(c, term, n)? else {
        return Ok(None);
    };
    if let Some(k) = t.only_at {
        let kept: Vec<Expr> = c
            .make_mul_args(term)
            .into_iter()
            .filter(|e| !matches!(e.node(), Node::Func(Func::KroneckerDelta, _)))
            .collect();
        let at = c.subs(&c.mul_(kept), n, &c.int(k))?;
        return Ok(Some(ZTransform {
            value: c.mul_(vec![at, c.pow_(z, &c.int(-k))]),
            radius: c.zero(),
        }));
    }
    let r = &t.base;
    let mut radius = c.func(Func::Abs, std::slice::from_ref(r))?;
    let mut value = match &t.wave {
        None if t.inverse_factorial => {
            radius = c.zero();
            u::exp(c, &c.div_(r, z))?
        }
        None => c.div_(z, &c.sub_(z, r)),
        Some(_) if t.inverse_factorial => return Ok(None),
        Some((f, w, shift)) => {
            // With `C, S` the even and odd function: the sum of
            // `r**n*S(w*n + b)*z**(-n)` is `z*(z*S(b) + r*S(w - b))/D`, of
            // `r**n*C(w*n + b)*z**(-n)` it is `z*(z*C(b) - r*C(w - b))/D`,
            // `D = z**2 - 2*r*z*C(w) + r**2`.
            let (even, circular) = match f {
                Func::Sin | Func::Cos => (Func::Cos, true),
                _ => (Func::Cosh, false),
            };
            let sign = if *f == even { -1 } else { 1 };
            let back = c.sub_(w, shift);
            let numerator = c.add_(vec![
                c.mul_(vec![z.clone(), c.func(*f, std::slice::from_ref(shift))?]),
                c.mul_(vec![c.int(sign), r.clone(), c.func(*f, &[back])?]),
            ]);
            let middle = c.mul_(vec![
                c.int(-2),
                r.clone(),
                z.clone(),
                c.func(even, std::slice::from_ref(w))?,
            ]);
            let denominator = c.add_(vec![z.powi(2), middle, r.powi(2)]);
            let growth = c.func(if circular { Func::Im } else { Func::Re }, &[w.clone()])?;
            let growth = c.func(Func::Abs, &[growth])?;
            radius = c.mul_(vec![radius, u::exp(c, &growth)?]);
            c.div_(&c.mul_(vec![z.clone(), numerator]), &denominator)
        }
    };
    for _ in 0..t.order {
        value = c.neg_(&c.mul_(vec![z.clone(), crate::diff::diff(&value, z)?]));
        value = c.factor(&value, &[])?;
    }
    Ok(Some(ZTransform {
        value: c.mul_(vec![t.coefficient, value]),
        radius,
    }))
}

/// The transform of `f(n)`, `n = 0, 1, 2, ...`, or `None` when a term has no
/// closed form here.
pub fn z_transform(c: &Context, f: &Expr, n: &Expr, z: &Expr) -> Result<Option<ZTransform>> {
    c.check_all([f, n, z])?;
    if !matches!(n.node(), Node::Symbol(_)) || !matches!(z.node(), Node::Symbol(_)) || n == z {
        return Err(Error::InvalidArgument(
            "z_transform needs two different symbols, for the index and for the variable".into(),
        ));
    }
    if has(f, z) {
        return Err(Error::InvalidArgument(
            "the sequence must not contain the variable of its z-transform".into(),
        ));
    }
    let f = c.replace_bottom_up(f, &mut |e| {
        Ok(match e.node() {
            Node::Func(Func::Binomial, a) if a[0] == *n => small(&a[1]).map(|k| choose(c, n, k)),
            _ => None,
        })
    })?;
    let f = c.expand_mul_(&f);
    let (mut values, mut radii) = (vec![], vec![]);
    for term in u::add_args(c, &f) {
        if term.is_zero() {
            continue;
        }
        let Some(t) = transform_term(c, &term, n, z)? else {
            return Ok(None);
        };
        values.push(t.value);
        radii.push(t.radius);
    }
    let radius = match radii.len() {
        0 => c.zero(),
        _ => c.func(Func::Max, &radii)?,
    };
    Ok(Some(ZTransform {
        value: c.add_(values),
        radius,
    }))
}

fn unsupported(why: &str) -> Error {
    Error::NotImplemented(format!("inverse z-transform: {why}"))
}

/// The sequence of `z*numerator/base**k`, a fraction whose numerator has a
/// lower degree than its denominator, from the poles of the monic `base`.
fn pole_terms(
    c: &Context,
    numerator: &Expr,
    base: &[Expr],
    k: i64,
    n: &Expr,
    z: &Expr,
) -> Result<Expr> {
    if let [_, last] = base {
        let a = c.neg_(last);
        return Ok(if a.is_zero() {
            c.mul_(vec![
                numerator.clone(),
                c.func(Func::KroneckerDelta, &[n.clone(), c.int(k - 1)])?,
            ])
        } else {
            let power = c.pow_(&a, &c.sub_(n, &c.int(k - 1)));
            c.mul_(vec![numerator.clone(), choose(c, n, k - 1), power])
        });
    }
    if let ([_, p, q], 1) = (base, k) {
        let slope = crate::diff::diff(numerator, z)?;
        let constant = c.subs(numerator, z, &c.zero())?;
        let middle = c.div_(&c.neg_(p), &c.int(2));
        let size = q.sqrt();
        let ratio = c.simplify(&c.div_(&middle, &size), Default::default())?;
        // base = z**2 - 2*size*C(w)*z + size**2, C the cosine or its
        // hyperbolic counterpart.
        let wave = match ratio.node() {
            Node::Func(Func::Cos, a) => Some((Func::Cos, Func::Sin, a[0].clone())),
            Node::Func(Func::Cosh, a) => Some((Func::Cosh, Func::Sinh, a[0].clone())),
            _ if ask(&c.sub_(q, &middle.powi(2)), Fact::Positive) == Some(true) => {
                Some((Func::Cos, Func::Sin, c.func(Func::Acos, &[ratio])?))
            }
            _ => None,
        };
        if let Some((even, odd, w)) = wave {
            let height = c.mul_(vec![size.clone(), c.func(odd, std::slice::from_ref(&w))?]);
            let offset = c.add_(vec![constant, c.mul_(vec![slope.clone(), middle])]);
            let angle = c.mul_(vec![w, n.clone()]);
            let weight = c.simplify(&c.div_(&offset, &height), Default::default())?;
            return Ok(c.mul_(vec![
                c.pow_(&size, n),
                c.add_(vec![
                    c.mul_(vec![slope, c.func(even, std::slice::from_ref(&angle))?]),
                    c.mul_(vec![weight, c.func(odd, &[angle])?]),
                ]),
            ]));
        }
    }
    let degree = base.len() as i64 - 1;
    let powers = base
        .iter()
        .enumerate()
        .map(|(i, b)| c.mul_(vec![b.clone(), z.powi(degree - i as i64)]));
    let polynomial = c.add_(powers.collect());
    let roots = c
        .roots_expr(&polynomial, std::slice::from_ref(z), Default::default())?
        .map(|raw| c.roots_merge(raw))
        .unwrap_or_default();
    if roots.len() as i64 != degree {
        return Err(unsupported("the poles have no closed form"));
    }
    let mut out = vec![];
    for (i, (a, _)) in roots.iter().enumerate() {
        let others = roots.iter().enumerate().filter(|(j, _)| *j != i);
        let others = c.mul_(others.map(|(_, (b, _))| c.sub_(z, b)).collect());
        let mut g = c.mul_(vec![
            numerator.clone(),
            c.pow_(&others, &c.int(-k)),
            c.pow_(z, n),
        ]);
        for j in 1..k {
            g = c.div_(&crate::diff::diff(&g, z)?, &c.int(j));
        }
        out.push(c.simplify(&c.subs(&g, z, a)?, Default::default())?);
    }
    Ok(c.add_(out))
}

/// The sequence `f(n)`, `n = 0, 1, 2, ...`, whose z-transform is `f`.
pub fn inverse_z_transform(c: &Context, f: &Expr, z: &Expr, n: &Expr) -> Result<Expr> {
    use crate::risch::poly::poly1;
    c.check_all([f, z, n])?;
    if !matches!(n.node(), Node::Symbol(_)) || !matches!(z.node(), Node::Symbol(_)) || n == z {
        return Err(Error::InvalidArgument(
            "inverse_z_transform needs two different symbols, for the variable and for the index"
                .into(),
        ));
    }
    if has(f, n) {
        return Err(Error::InvalidArgument(
            "the transform must not contain the index of its sequence".into(),
        ));
    }
    let mut out = vec![];
    let mut rational = vec![];
    for term in u::add_args(c, &c.expand_mul_(f)) {
        // c*z**(-m)*exp(a/z) is the transform of c*a**(n - m)/(n - m)!, which is
        // 0 for n < m; n*(n - 1)*...*(n - m + 1)/n! says so without cases.
        let (mut constant, varying) = c.indep_mul(&term, z);
        let (mut exponent, mut m, mut rest) = (None, 0, false);
        for factor in c.make_mul_args(&varying) {
            match factor.node() {
                Node::Func(Func::Exp, a) if exponent.is_none() => exponent = Some(a[0].clone()),
                Node::Pow([b, e]) if !has(b, z) && exponent.is_none() => {
                    let log = c.func(Func::Log, std::slice::from_ref(b))?;
                    exponent = Some(c.mul_(vec![e.clone(), log]));
                }
                Node::Pow([b, e]) if b == z => match small(&c.neg_(e)) {
                    Some(k) => m = k,
                    None => rest = true,
                },
                _ => rest = true,
            }
        }
        let Some(exponent) = exponent else {
            rational.push(term);
            continue;
        };
        let a = c.expand_mul_(&c.mul_(vec![exponent, z.clone()]));
        if rest || has(&a, z) {
            return Err(unsupported(
                "only exponentials of a constant over z are inverted",
            ));
        }
        for i in 0..m {
            constant = c.mul_(vec![constant, c.sub_(n, &c.int(i))]);
        }
        let factorial = c.func(Func::Factorial, std::slice::from_ref(n))?;
        let power = c.pow_(&a, &c.sub_(n, &c.int(m)));
        out.push(c.div_(&c.mul_(vec![constant, power]), &factorial));
    }
    let over_z = c.div_(&c.add_(rational), z);
    if over_z.is_zero() {
        return Ok(c.add_(out));
    }
    if !c.is_rational_function_in(&over_z, z) {
        return Err(unsupported("the function is not rational"));
    }
    for term in u::add_args(c, &c.apart(&over_z, Some(z), false)?) {
        let (numerator, denominator) = u::numer_denom(c, &term);
        if !has(&denominator, z) {
            return Err(Error::InvalidArgument(
                "not the z-transform of a sequence that starts at index 0: it is unbounded as z grows"
                    .into(),
            ));
        }
        let mut scale = c.one();
        let mut pole = None;
        for factor in c.make_mul_args(&c.factor(&denominator, std::slice::from_ref(z))?) {
            if !has(&factor, z) {
                scale = c.mul_(vec![scale, factor]);
                continue;
            }
            let (base, k) = match factor.node() {
                Node::Pow([b, e]) => match small(e) {
                    Some(k) => (b.clone(), k),
                    None => return Err(unsupported("a pole has too high an order")),
                },
                _ => (factor.clone(), 1),
            };
            if pole.replace((base, k)).is_some() {
                return Err(unsupported("the partial fractions are not separated"));
            }
        }
        let Some((base, k)) = pole else {
            return Err(unsupported("the partial fractions are not separated"));
        };
        let coefficients = c.poly_all_coeffs(&poly1(c, &base, z)?)?;
        let lead = &coefficients[0];
        let monic: Vec<Expr> = coefficients.iter().map(|x| c.div_(x, lead)).collect();
        scale = c.mul_(vec![scale, lead.powi(k)]);
        out.push(pole_terms(c, &c.div_(&numerator, &scale), &monic, k, n, z)?);
    }
    Ok(c.add_(out))
}
