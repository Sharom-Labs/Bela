//! The changes of variable that Rubi's last rules try: a root of a linear
//! function or of a quotient of two, a square root of a quadratic (Euler),
//! an inverse function of a linear function, and a logarithm.
use bela_core::{Context, Expr, Func, Node};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive};

use crate::Fail;
use crate::eval::{
    Val, coefficient, free_of, is_zero, neg, poly_degree, pos_q, rat_expr, rat_of, rt,
};

fn eng(e: bela_core::Error) -> Fail {
    Fail::Engine(e)
}

/// Arithmetic on expressions that reports engine errors as rule failures.
struct Arithmetic<'a>(&'a Context);

impl Arithmetic<'_> {
    fn add(&self, terms: &[&Expr]) -> Result<Expr, Fail> {
        self.0
            .add(terms.iter().map(|e| (*e).clone()).collect::<Vec<_>>())
            .map_err(eng)
    }
    fn mul(&self, factors: &[&Expr]) -> Result<Expr, Fail> {
        self.0
            .mul(factors.iter().map(|e| (*e).clone()).collect::<Vec<_>>())
            .map_err(eng)
    }
    fn sub(&self, a: &Expr, b: &Expr) -> Result<Expr, Fail> {
        self.0.sub(a, b).map_err(eng)
    }
    fn div(&self, a: &Expr, b: &Expr) -> Result<Expr, Fail> {
        self.0.div(a, b).map_err(eng)
    }
    fn power(&self, a: &Expr, n: i64) -> Result<Expr, Fail> {
        self.0.pow(a, &self.0.integer(n)).map_err(eng)
    }
}

/// `[a, b, c, d]` with `u = (a + b x)/(c + d x)`.
pub(crate) fn quotient_of_linears(
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> Result<Option<[Expr; 4]>, Fail> {
    let simple = |u: &Expr| -> Result<Option<[Expr; 2]>, Fail> {
        if poly_degree(u, x).is_none_or(|d| d > 1) {
            return Ok(None);
        }
        Ok(Some([coefficient(c, u, x, 0)?, coefficient(c, u, x, 1)?]))
    };
    if let Some([a, b]) = simple(u)? {
        return Ok(Some([a, b, c.integer(1), c.integer(0)]));
    }
    if !crate::eval::rational_in(u, x) {
        return Ok(None);
    }
    let (n, d) = crate::eval::num_den(c, &c.together(u).map_err(eng)?)?;
    Ok(match (simple(&n)?, simple(&d)?) {
        (Some([a, b]), Some([c0, d])) => Some([a, b, c0, d]),
        _ => None,
    })
}

/// Finds the one base of the fractional powers in `u` that `accepts`
/// allows, and the common denominator of their exponents. Fractional powers
/// of anything else stay, for the caller's integral to deal with.
fn fractional_powers(
    c: &Context,
    u: &Expr,
    x: &Expr,
    accepts: &dyn Fn(&Expr) -> Result<bool, Fail>,
    found: &mut Option<(BigInt, Expr)>,
) -> Result<bool, Fail> {
    if free_of(u, x) || u.args().is_empty() {
        return Ok(true);
    }
    if let Node::Pow([base, exponent]) = u.node()
        && let Some(exponent) = rat_of(exponent)
        && !exponent.is_integer()
        && accepts(base)?
    {
        return Ok(match found {
            None => {
                *found = Some((exponent.denom().clone(), base.clone()));
                true
            }
            Some((n, old)) if is_zero(c, &c.sub(old, base).map_err(eng)?)? => {
                *n = n.lcm(exponent.denom());
                true
            }
            _ => false,
        });
    }
    for a in u.args() {
        if !fractional_powers(c, a, x, accepts, found)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `u` with `base^(k/n)` replaced by `x^k` and every other `x` by `w`.
fn replace_powers(
    c: &Context,
    u: &Expr,
    base: &Expr,
    n: &BigInt,
    w: &Expr,
    x: &Expr,
) -> Result<Expr, Fail> {
    if u == x {
        return Ok(w.clone());
    }
    if free_of(u, x) {
        return Ok(u.clone());
    }
    if let Node::Pow([b, exponent]) = u.node()
        && let Some(exponent) = rat_of(exponent)
        && !exponent.is_integer()
        && is_zero(c, &c.sub(b, base).map_err(eng)?)?
    {
        let k = rat_expr(c, &(exponent * BigRational::from_integer(n.clone())))?;
        return c.pow(x, &k).map_err(eng);
    }
    let args = u
        .args()
        .iter()
        .map(|a| replace_powers(c, a, base, n, w, x))
        .collect::<Result<Vec<_>, _>>()?;
    c.rebuild(u.node(), args).map_err(eng)
}

fn split_factors(c: &Context, u: &Expr, x: &Expr) -> Result<(Expr, Expr), Fail> {
    let factors = match u.node() {
        Node::Mul(factors) => factors.as_ref(),
        _ => std::slice::from_ref(u),
    };
    let (free, rest): (Vec<Expr>, Vec<Expr>) = factors.iter().cloned().partition(|f| free_of(f, x));
    Ok((c.mul(free).map_err(eng)?, c.mul(rest).map_err(eng)?))
}

/// The substitution `x -> base^(1/n)` for a linear base, or with `quotient`
/// for a quotient of two linear functions: `{integrand, n, base, factor}`.
pub(crate) fn root_of_linear(
    c: &Context,
    u: &Expr,
    x: &Expr,
    quotient: bool,
) -> Result<Option<Val>, Fail> {
    let mut found = None;
    let accepts = |base: &Expr| -> Result<bool, Fail> {
        if poly_degree(base, x) == Some(1) {
            return Ok(!quotient);
        }
        if !quotient {
            return Ok(false);
        }
        Ok(match quotient_of_linears(c, base, x)? {
            Some([_, b, _, d]) => !is_zero(c, &b)? && !is_zero(c, &d)?,
            None => false,
        })
    };
    if !fractional_powers(c, u, x, &accepts, &mut found)? {
        return Ok(None);
    }
    let Some((n, base)) = found else {
        return Ok(None);
    };
    let Some(power) = n.to_i64().filter(|n| *n <= 60) else {
        return Ok(None);
    };
    let Some([a0, b0, c0, d0]) = quotient_of_linears(c, &base, x)? else {
        return Ok(None);
    };
    let ar = Arithmetic(c);
    let xn = ar.power(x, power)?;
    // base = x^n solved for the old variable.
    let numerator = ar.sub(&ar.mul(&[&c0, &xn])?, &a0)?;
    let denominator = ar.sub(&b0, &ar.mul(&[&d0, &xn])?)?;
    let w = ar.div(&numerator, &denominator)?;
    let replaced = replace_powers(c, u, &base, &n, &w, x)?;
    let integrand = ar.mul(&[
        &ar.power(x, power - 1)?,
        &replaced,
        &ar.power(&denominator, -2)?,
    ])?;
    let integrand = c.simplify(&integrand, Default::default()).map_err(eng)?;
    let (free, rest) = split_factors(c, &integrand, x)?;
    let determinant = ar.sub(&ar.mul(&[&b0, &c0])?, &ar.mul(&[&a0, &d0])?)?;
    Ok(Some(Val::L(vec![
        Val::E(rest),
        Val::E(c.integer(bela_core::Integer::from(n))),
        Val::E(base),
        Val::E(ar.mul(&[&free, &determinant])?),
    ])))
}

/// The one quadratic under a square root in the algebraic function `u`.
fn quadratic_under_root(u: &Expr, x: &Expr, found: &mut Option<Expr>) -> bool {
    if u == x || free_of(u, x) {
        return true;
    }
    match u.node() {
        Node::Pow([base, exponent]) if free_of(exponent, x) => {
            let half = rat_of(exponent).is_some_and(|r| *r.denom() == 2.into());
            if half && poly_degree(base, x) == Some(2) {
                return found.get_or_insert_with(|| base.clone()) == base;
            }
            quadratic_under_root(base, x, found)
        }
        Node::Add(args) | Node::Mul(args) => args.iter().all(|a| quadratic_under_root(a, x, found)),
        _ => false,
    }
}

fn replace_square_root(
    c: &Context,
    u: &Expr,
    quadratic: &Expr,
    root: &Expr,
    w: &Expr,
    x: &Expr,
) -> Result<Expr, Fail> {
    if u == x {
        return Ok(w.clone());
    }
    if free_of(u, x) {
        return Ok(u.clone());
    }
    if let Node::Pow([base, exponent]) = u.node()
        && base == quadratic
        && let Some(exponent) = rat_of(exponent)
        && !exponent.is_integer()
    {
        let n = c.integer(bela_core::Integer::from(exponent.numer().clone()));
        return c.pow(root, &n).map_err(eng);
    }
    let args = u
        .args()
        .iter()
        .map(|a| replace_square_root(c, a, quadratic, root, w, x))
        .collect::<Result<Vec<_>, _>>()?;
    c.rebuild(u.node(), args).map_err(eng)
}

/// Euler's substitutions: `{integrand, new variable, kind}`.
pub(crate) fn euler(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Val>, Fail> {
    let mut found = None;
    if !quadratic_under_root(u, x, &mut found) {
        return Ok(None);
    }
    let Some(quadratic) = found else {
        return Ok(None);
    };
    let q0 = coefficient(c, &quadratic, x, 0)?;
    let q1 = coefficient(c, &quadratic, x, 1)?;
    let q2 = coefficient(c, &quadratic, x, 2)?;
    let ar = Arithmetic(c);
    let two = c.integer(2);
    let discriminant = ar.sub(&ar.power(&q1, 2)?, &ar.mul(&[&c.integer(4), &q0, &q2])?)?;
    if is_zero(c, &q0)? && is_zero(c, &q1)? || is_zero(c, &discriminant)? {
        return Ok(None);
    }
    let square = ar.power(x, 2)?;
    let radical = c
        .pow(&quadratic, &c.rational(1, 2).map_err(eng)?)
        .map_err(eng)?;
    let (root, w, jacobian, variable, kind) = if pos_q(c, &q2) {
        let s = rt(c, &q2, &two)?;
        let q = ar.add(&[
            &ar.mul(&[&q0, &s])?,
            &ar.mul(&[&q1, x])?,
            &ar.mul(&[&s, &square])?,
        ])?;
        let r = ar.add(&[&q1, &ar.mul(&[&two, &s, x])?])?;
        (
            ar.div(&q, &r)?,
            ar.div(&ar.sub(&square, &q0)?, &r)?,
            ar.div(&q, &ar.power(&r, 2)?)?,
            ar.add(&[&ar.mul(&[&s, x])?, &radical])?,
            2,
        )
    } else if pos_q(c, &q0) {
        let s = rt(c, &q0, &two)?;
        let q = ar.add(&[
            &ar.mul(&[&q2, &s])?,
            &neg(c, &ar.mul(&[&q1, x])?)?,
            &ar.mul(&[&s, &square])?,
        ])?;
        let r = ar.sub(&q2, &square)?;
        (
            ar.div(&q, &r)?,
            ar.div(&ar.sub(&ar.mul(&[&two, &s, x])?, &q1)?, &r)?,
            ar.div(&q, &ar.power(&r, 2)?)?,
            ar.div(&ar.sub(&radical, &s)?, x)?,
            1,
        )
    } else {
        let s = rt(c, &discriminant, &two)?;
        let r = ar.sub(&q2, &square)?;
        let w = ar.div(
            &ar.add(&[
                &ar.mul(&[&q1, &q2])?,
                &ar.mul(&[&q2, &s])?,
                &ar.mul(&[&ar.sub(&s, &q1)?, &square])?,
            ])?,
            &ar.mul(&[&c.integer(-2), &q2, &r])?,
        )?;
        (
            ar.div(&neg(c, &ar.mul(&[&s, x])?)?, &r)?,
            w,
            ar.div(&neg(c, &ar.mul(&[&s, x])?)?, &ar.power(&r, 2)?)?,
            ar.div(
                &ar.mul(&[&two, &q2, &radical])?,
                &ar.add(&[&q1, &neg(c, &s)?, &ar.mul(&[&two, &q2, x])?])?,
            )?,
            3,
        )
    };
    let replaced = replace_square_root(c, u, &quadratic, &root, &w, x)?;
    let integrand = c
        .simplify(&ar.mul(&[&replaced, &jacobian])?, Default::default())
        .map_err(eng)?;
    Ok(Some(Val::L(vec![
        Val::E(integrand),
        Val::E(variable),
        Val::E(c.integer(kind)),
    ])))
}

/// The function of which `f` is the inverse.
pub(crate) fn inverse_of(f: Func) -> Option<Func> {
    use Func::*;
    Some(match f {
        Asin => Sin,
        Acos => Cos,
        Atan => Tan,
        Acot => Cot,
        Asec => Sec,
        Acsc => Csc,
        Asinh => Sinh,
        Acosh => Cosh,
        Atanh => Tanh,
        Acoth => Coth,
        Asech => Sech,
        Acsch => Csch,
        Log => Exp,
        _ => return None,
    })
}

/// The first inverse function of a linear function of `x` in `u`.
pub(crate) fn inverse_function_of_linear(u: &Expr, x: &Expr) -> Option<Expr> {
    if free_of(u, x) {
        return None;
    }
    if let Node::Func(f, args) = u.node()
        && args.len() == 1
        && inverse_of(*f).is_some()
        && poly_degree(&args[0], x) == Some(1)
    {
        return Some(u.clone());
    }
    u.args()
        .iter()
        .find_map(|a| inverse_function_of_linear(a, x))
}

/// `u` with `x` replaced by the solution of `v = x`, where `v` is an inverse
/// function of a linear function; `v` itself becomes `x`.
pub(crate) fn replace_inverse_function(
    c: &Context,
    u: &Expr,
    v: &Expr,
    x: &Expr,
) -> Result<Option<Expr>, Fail> {
    let Node::Func(f, args) = v.node() else {
        return Ok(None);
    };
    let Some(inverse) = inverse_of(*f) else {
        return Ok(None);
    };
    let (a, b) = (
        coefficient(c, &args[0], x, 0)?,
        coefficient(c, &args[0], x, 1)?,
    );
    if is_zero(c, &b)? {
        return Ok(None);
    }
    let ar = Arithmetic(c);
    let value = c.func(inverse, std::slice::from_ref(x)).map_err(eng)?;
    let w = ar.div(&ar.sub(&value, &a)?, &b)?;
    fn replace(c: &Context, u: &Expr, v: &Expr, w: &Expr, x: &Expr) -> Result<Expr, Fail> {
        if u == v {
            return Ok(x.clone());
        }
        if u == x {
            return Ok(w.clone());
        }
        if free_of(u, x) {
            return Ok(u.clone());
        }
        let args = u
            .args()
            .iter()
            .map(|a| replace(c, a, v, w, x))
            .collect::<Result<Vec<_>, _>>()?;
        c.rebuild(u.node(), args).map_err(eng)
    }
    replace(c, u, v, &w, x).map(Some)
}

/// `u` as a function of `log(c x^n)`: `{function of x, c x^n, n}`.
pub(crate) fn function_of_log(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Val>, Fail> {
    fn find(u: &Expr, x: &Expr) -> Option<Expr> {
        if free_of(u, x) {
            return None;
        }
        if let Node::Func(Func::Log, args) = u.node() {
            return Some(args[0].clone());
        }
        u.args().iter().find_map(|a| find(a, x))
    }
    let Some(power) = find(u, x) else {
        return Ok(None);
    };
    let Some([zero, _, n]) = crate::eval::binomial_parts(c, &power, x)? else {
        return Ok(None);
    };
    if !zero.is_zero() {
        return Ok(None);
    }
    let log = c
        .func(Func::Log, std::slice::from_ref(&power))
        .map_err(eng)?;
    Ok(crate::trig_field::replace_generator(c, u, &log, x, x)?
        .map(|function| Val::L(vec![Val::E(function), Val::E(power), Val::E(n)])))
}

/// `u` as a function of `a + b x`: `{function of x, a, b}`, except for `x`.
///
/// The linear parts of `u` must be rational multiples of each other. `a + b x`
/// is their greatest common divisor, not the part that comes first: the
/// answer then doesn't depend on the order of arguments, and `f(x) g(2 x)`
/// isn't rewritten to `f(x/2) g(x)` and back.
pub(crate) fn function_of_linear(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Val>, Fail> {
    /// Collects the linear parts as multiples of the first one, `base`.
    fn collect(
        c: &Context,
        u: &Expr,
        x: &Expr,
        base: &mut Option<Expr>,
        parts: &mut Vec<(Expr, BigRational)>,
    ) -> Result<bool, Fail> {
        if free_of(u, x) || parts.iter().any(|(part, _)| part == u) {
            return Ok(true);
        }
        if poly_degree(u, x) == Some(1) {
            let base = base.get_or_insert_with(|| u.clone());
            let ratio = c.cancel(&c.div(u, base).map_err(eng)?, &[]).map_err(eng)?;
            let Some(ratio) = rat_of(&ratio) else {
                return Ok(false);
            };
            parts.push((u.clone(), ratio));
            return Ok(true);
        }
        for a in u.args() {
            if !collect(c, a, x, base, parts)? {
                return Ok(false);
            }
        }
        Ok(!u.args().is_empty())
    }
    fn replace(
        c: &Context,
        u: &Expr,
        x: &Expr,
        parts: &[(Expr, BigRational)],
    ) -> Result<Expr, Fail> {
        if free_of(u, x) {
            return Ok(u.clone());
        }
        if let Some((_, ratio)) = parts.iter().find(|(part, _)| part == u) {
            return c.mul(vec![rat_expr(c, ratio)?, x.clone()]).map_err(eng);
        }
        let args = u
            .args()
            .iter()
            .map(|a| replace(c, a, x, parts))
            .collect::<Result<Vec<_>, _>>()?;
        c.rebuild(u.node(), args).map_err(eng)
    }
    let (mut base, mut parts) = (None, Vec::new());
    if !collect(c, u, x, &mut base, &mut parts)? {
        return Ok(None);
    }
    let Some(base) = base else {
        return Ok(None);
    };
    let mut divisor = parts
        .iter()
        .map(|(_, ratio)| ratio.clone())
        .reduce(|p, q| BigRational::new(p.numer().gcd(q.numer()), p.denom().lcm(q.denom())))
        .expect("the base is a part");
    let (mut a, mut b) = (coefficient(c, &base, x, 0)?, coefficient(c, &base, x, 1)?);
    // Parts of both signs: the slope is the positive one.
    if parts.iter().any(|(_, ratio)| ratio.is_negative()) && !pos_q(c, &b) {
        divisor = -divisor;
    }
    if !divisor.is_one() {
        let factor = rat_expr(c, &divisor)?;
        let ar = Arithmetic(c);
        (a, b) = (ar.mul(&[&factor, &a])?, ar.mul(&[&factor, &b])?);
        for (_, ratio) in &mut parts {
            *ratio /= &divisor;
        }
    }
    if a.is_zero() && b.is_one() {
        return Ok(None);
    }
    let function = replace(c, u, x, &parts)?;
    Ok(Some(Val::L(vec![Val::E(function), Val::E(a), Val::E(b)])))
}

/// `x^m u` for an integer `m` and a function `u` of `(c x)^k`:
/// `{x^(m/k) f(x), k, c}` with `u = f((c x)^k)`.
pub(crate) fn power_variable(
    c: &Context,
    u: &Expr,
    m: &Expr,
    x: &Expr,
) -> Result<Option<Val>, Fail> {
    let Some(start) = crate::eval::int_of(m) else {
        return Ok(None);
    };
    /// The base `c` of `c x` when `u` is that product.
    fn coefficient_of(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
        let ratio = c.div(u, x).map_err(eng)?;
        Ok(free_of(&ratio, x).then_some(ratio))
    }
    fn degree(c: &Context, u: &Expr, x: &Expr, found: &mut (BigInt, Expr)) -> Result<bool, Fail> {
        if free_of(u, x) {
            return Ok(true);
        }
        if u.args().is_empty() {
            return Ok(false);
        }
        if let Node::Pow([base, exponent]) = u.node()
            && let Some(k) = coefficient_of(c, base, x)?
        {
            let Some(exponent) = crate::eval::int_of(exponent) else {
                return Ok(false);
            };
            if found.0 == 0.into() {
                *found = (exponent, k);
                return Ok(true);
            }
            let common = found.0.gcd(&exponent);
            if (exponent == found.0 || common > 1.into()) && k == found.1 {
                found.0 = common;
                return Ok(true);
            }
            return Ok(false);
        }
        for a in u.args() {
            if !degree(c, a, x, found)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    let mut found = (start.clone(), c.integer(1));
    if !degree(c, u, x, &mut found)? || found.0 == 0.into() {
        return Ok(None);
    }
    let (k, factor) = found;
    fn replace(c: &Context, u: &Expr, k: &BigInt, x: &Expr) -> Result<Expr, Fail> {
        if free_of(u, x) {
            return Ok(u.clone());
        }
        if let Node::Pow([base, exponent]) = u.node()
            && coefficient_of(c, base, x)?.is_some()
            && let Some(n) = crate::eval::int_of(exponent)
        {
            return c
                .pow(x, &c.integer(bela_core::Integer::from(n / k)))
                .map_err(eng);
        }
        let args = u
            .args()
            .iter()
            .map(|a| replace(c, a, k, x))
            .collect::<Result<Vec<_>, _>>()?;
        c.rebuild(u.node(), args).map_err(eng)
    }
    let ar = Arithmetic(c);
    let power = rat_expr(c, &BigRational::new(start, k.clone()))?;
    let function = ar.mul(&[&c.pow(x, &power).map_err(eng)?, &replace(c, u, &k, x)?])?;
    Ok(Some(Val::L(vec![
        Val::E(function),
        Val::E(c.integer(bela_core::Integer::from(k))),
        Val::E(factor),
    ])))
}

/// Whether Rubi would use one of Euler's substitutions for `u`.
pub(crate) fn euler_applies(c: &Context, u: &Expr, x: &Expr) -> Result<bool, Fail> {
    let factors = match u.node() {
        Node::Mul(factors) => factors.as_ref(),
        _ => std::slice::from_ref(u),
    };
    let mut radicand: Option<Expr> = None;
    let mut poles = 0;
    let mut same = |base: &Expr| radicand.get_or_insert_with(|| base.clone()) == base;
    let half = |e: &Expr| rat_of(e).is_some_and(|r| *r.denom() == 2.into());
    for factor in factors {
        if free_of(factor, x) {
            return Ok(false);
        }
        let Node::Pow([base, exponent]) = factor.node() else {
            return Ok(false);
        };
        let negative = rat_of(exponent)
            .is_some_and(|r| r.is_integer() && r < BigRational::from_integer(0.into()));
        if poly_degree(base, x) == Some(2) {
            if half(exponent) {
                if !same(base) {
                    return Ok(false);
                }
            } else if negative && crate::eval::binomial_parts(c, base, x)?.is_none() {
                poles += 1;
            } else {
                return Ok(false);
            }
            continue;
        }
        // (a x + b u^n)^p with half an odd integer n.
        let Node::Add(terms) = base.node() else {
            return Ok(false);
        };
        if !(rat_of(exponent).is_none() || negative) || terms.len() != 2 {
            return Ok(false);
        }
        let mut linear = 0;
        for term in terms.iter() {
            if poly_degree(term, x) == Some(1) && coefficient(c, term, x, 0)?.is_zero() {
                linear += 1;
                continue;
            }
            let (_, rest) = split_factors(c, term, x)?;
            let Node::Pow([inner, power]) = rest.node() else {
                return Ok(false);
            };
            if !half(power) || poly_degree(inner, x) != Some(2) || !same(inner) {
                return Ok(false);
            }
        }
        if linear != 1 {
            return Ok(false);
        }
        poles += 1;
    }
    Ok(poles == 1 && radicand.is_some())
}

/// The discriminant of a quadratic.
pub(crate) fn discriminant(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    if poly_degree(u, x) != Some(2) {
        return Ok(None);
    }
    let ar = Arithmetic(c);
    ar.sub(
        &ar.power(&coefficient(c, u, x, 1)?, 2)?,
        &ar.mul(&[
            &c.integer(4),
            &coefficient(c, u, x, 0)?,
            &coefficient(c, u, x, 2)?,
        ])?,
    )
    .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every substitution must turn `u dx` into its integrand times the
    /// differential of the new variable.
    #[test]
    fn substitutions_preserve_the_differential() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let point = parse("3/7");
        let close = |a: &Expr, b: &Expr, what: &str| {
            let difference = c.subs(&c.sub(a, b).unwrap(), &x, &point).unwrap();
            let (re, im) = crate::eval::numeric(&c, &difference).unwrap();
            assert!(re.abs() + im.abs() < 1e-8, "{what}: {re} {im}");
        };
        let item = |v: &Val, i: usize| match v {
            Val::L(items) => match &items[i] {
                Val::E(e) => e.clone(),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        };
        for (u, quotient) in [
            ("1/(sqrt(2*x+1)+(2*x+1)**(1/3))", false),
            ("x*sqrt(3*x+2)/(1+x)", false),
            ("((1+x)/(3-x))**(1/3)/x", true),
        ] {
            let u = parse(u);
            let found = root_of_linear(&c, &u, &x, quotient).unwrap().unwrap();
            let (integrand, n, base, factor) = (
                item(&found, 0),
                item(&found, 1),
                item(&found, 2),
                item(&found, 3),
            );
            let t = c.pow(&base, &c.pow(&n, &c.integer(-1)).unwrap()).unwrap();
            let dt = bela_core::diff::diff(&t, &x).unwrap();
            let new = c
                .mul(vec![n, factor, c.subs(&integrand, &x, &t).unwrap(), dt])
                .unwrap();
            close(&new, &u, &format!("{u}"));
        }
        for u in [
            "1/(x+sqrt(x**2+x+1))",
            "x/(2+sqrt(1+x-x**2))",
            "1/(x*sqrt(-2+4*x-x**2))",
        ] {
            let u = parse(u);
            let found = euler(&c, &u, &x).unwrap().unwrap();
            let (integrand, t) = (item(&found, 0), item(&found, 1));
            let dt = bela_core::diff::diff(&t, &x).unwrap();
            let new = c
                .mul(vec![c.integer(2), c.subs(&integrand, &x, &t).unwrap(), dt])
                .unwrap();
            close(&new, &u, &format!("{u}"));
        }
        for (u, expected) in [
            ("sin(x)*atan(2*x)", None),
            ("sin(2*x)*atan(x)", None),
            ("sin(4*x+2)*atan(6*x+3)", Some(("1", "2"))),
            ("sin(1-x)*atan(x-1)", Some(("-1", "1"))),
        ] {
            let u = parse(u);
            let found = function_of_linear(&c, &u, &x).unwrap();
            assert_eq!(found.is_some(), expected.is_some(), "{u}");
            if let (Some(found), Some((a, b))) = (found, expected) {
                let (a, b) = (parse(a), parse(b));
                assert_eq!((item(&found, 1), item(&found, 2)), (a.clone(), b.clone()));
                let base = c.add(vec![a, c.mul(vec![b, x.clone()]).unwrap()]).unwrap();
                let new = c.subs(&item(&found, 0), &x, &base).unwrap();
                close(&new, &u, &format!("{u}"));
            }
        }
        let u = parse("x**2*asin(2*x+1)");
        let v = inverse_function_of_linear(&u, &x).unwrap();
        let new = replace_inverse_function(&c, &u, &v, &x).unwrap().unwrap();
        close(&c.subs(&new, &x, &v).unwrap(), &u, "inverse function");
    }
}
