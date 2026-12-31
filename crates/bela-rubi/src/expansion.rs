//! Expansions of an integrand into terms that have rules of their own, where
//! multiplying out would hide the form these rules are stated for.
use bela_core::hash::ExprMap;
use bela_core::{Context, Expr, Func, Node};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use num_traits::ToPrimitive;

use crate::Fail;
use crate::eval::{coefficient, free_of, int_of, is_zero, neg, poly_degree, rat_of, rational_in};
use crate::inert::inert_head;

fn eng(e: bela_core::Error) -> Fail {
    Fail::Engine(e)
}

fn factors(u: &Expr) -> &[Expr] {
    match u.node() {
        Node::Mul(factors) => factors,
        _ => std::slice::from_ref(u),
    }
}

/// `base` and an integer `n` for `base**n`, with `n = 1` for anything else.
fn integer_power(u: &Expr) -> (&Expr, i64) {
    match u.node() {
        Node::Pow([base, n]) => match int_of(n).and_then(|n| n.to_i64()) {
            Some(n) => (base, n),
            None => (u, 1),
        },
        _ => (u, 1),
    }
}

/// The coefficients of the polynomial `p` in powers of the linear `line`, with
/// their exponents.
pub(crate) fn powers_of_linear(
    c: &Context,
    p: &Expr,
    line: &Expr,
    x: &Expr,
) -> Result<Vec<(Expr, i64)>, Fail> {
    let y = c.dummy(Some("y"), &[], None).map_err(eng)?;
    let above = c.sub(&y, &coefficient(c, line, x, 0)?).map_err(eng)?;
    let place = c.div(&above, &coefficient(c, line, x, 1)?).map_err(eng)?;
    let q = c.expand(&c.subs(p, x, &place).map_err(eng)?).map_err(eng)?;
    let mut out = vec![];
    for k in 0..=poly_degree(&q, &y).unwrap_or(0) {
        let front = coefficient(c, &q, &y, k)?;
        if !front.is_zero() {
            out.push((front, k));
        }
    }
    Ok(out)
}

/// `P(x)*(a + b*x)**m*(c + d*x)**n` in powers of `a + b*x` for a negative
/// integer `m`, a fraction `n`, and a polynomial `P` of the third degree or more
/// with parameters in it. The rules divide by `a + b*x` once for each power, and
/// the coefficients grow each time.
pub(crate) fn in_powers_of_the_pole(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let (mut polynomial, mut pole, mut root) = (vec![], None, None);
    for factor in factors(u) {
        if poly_degree(factor, x).is_some() {
            polynomial.push(factor.clone());
            continue;
        }
        let Node::Pow([line, n]) = factor.node() else {
            return Ok(None);
        };
        if poly_degree(line, x) != Some(1) {
            return Ok(None);
        }
        let place = match crate::eval::rat_of(n) {
            Some(n) if n.is_integer() => &mut pole,
            Some(_) => &mut root,
            None => return Ok(None),
        };
        if place.replace((line.clone(), factor.clone())).is_some() {
            return Ok(None);
        }
    }
    let polynomial = c.mul(polynomial).map_err(eng)?;
    let (Some((line, pole)), Some((_, root))) = (pole, root) else {
        return Ok(None);
    };
    let numeric = c.free_symbols(&polynomial).len() < 2;
    if numeric || poly_degree(&polynomial, x).is_none_or(|d| d < 3) {
        return Ok(None);
    }
    let terms = powers_of_linear(c, &polynomial, &line, x)?
        .into_iter()
        .map(|(front, k)| {
            let front = c.factor(&front, &[]).unwrap_or(front);
            c.mul(vec![
                front,
                c.pow(&line, &c.integer(k))?,
                pole.clone(),
                root.clone(),
            ])
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(eng)?;
    c.add(terms).map(Some).map_err(eng)
}

/// `P(x)*g(log(k*(d + e*x)**n))` in powers of `d + e*x` for a polynomial `P`:
/// each of the terms is an integral over `d + e*x`.
pub(crate) fn in_argument_of_logarithm(
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> Result<Option<Expr>, Fail> {
    let (polynomial, rest): (Vec<Expr>, Vec<Expr>) = factors(u)
        .iter()
        .cloned()
        .partition(|f| poly_degree(f, x).is_some());
    let polynomial = c.mul(polynomial).map_err(eng)?;
    if rest.is_empty() || poly_degree(&polynomial, x).is_none_or(|d| d < 1) {
        return Ok(None);
    }
    let rest = c.mul(rest).map_err(eng)?;
    let mut line = None;
    if !only_in_logarithms(c, &rest, x, &mut line)? {
        return Ok(None);
    }
    let Some(line) = line else {
        return Ok(None);
    };
    let powers = powers_of_linear(c, &polynomial, &line, x)?;
    if powers.len() < 2 {
        return Ok(None);
    }
    let terms = powers
        .into_iter()
        .map(|(front, k)| c.mul(vec![front, c.pow(&line, &c.integer(k))?, rest.clone()]))
        .collect::<Result<Vec<_>, _>>()
        .map_err(eng)?;
    c.add(terms).map(Some).map_err(eng)
}

/// Whether `x` is only in logarithms of constant multiples of powers of one
/// linear function, which is put into `line`.
fn only_in_logarithms(
    c: &Context,
    u: &Expr,
    x: &Expr,
    line: &mut Option<Expr>,
) -> Result<bool, Fail> {
    if free_of(u, x) {
        return Ok(true);
    }
    if let Node::Func(Func::Log, args) = u.node() {
        let mut inside = factors(&args[0]).iter().filter(|f| !free_of(f, x));
        let (Some(one), None) = (inside.next(), inside.next()) else {
            return Ok(false);
        };
        let base = match one.node() {
            Node::Pow([base, n]) if free_of(n, x) => base,
            _ => one,
        };
        if poly_degree(base, x) != Some(1) {
            return Ok(false);
        }
        let Some(known) = line else {
            *line = Some(base.clone());
            return Ok(true);
        };
        let product = |a: &Expr, i, b: &Expr, j| -> Result<Expr, Fail> {
            c.mul(vec![coefficient(c, a, x, i)?, coefficient(c, b, x, j)?])
                .map_err(eng)
        };
        let cross = c
            .sub(&product(known, 0, base, 1)?, &product(known, 1, base, 0)?)
            .map_err(eng)?;
        return is_zero(c, &cross);
    }
    if u.args().is_empty() || matches!(u.node(), Node::Compound(..)) {
        return Ok(false);
    }
    for a in u.args() {
        if !only_in_logarithms(c, a, x, line)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A circular or hyperbolic function of `x`, active or inert.
fn is_function(u: &Expr, x: &Expr) -> bool {
    use Func::{Cos, Cosh, Cot, Coth, Csc, Csch, Sec, Sech, Sin, Sinh, Tan, Tanh};
    let known = matches!(
        u.node(),
        Node::Func(
            Sin | Cos | Tan | Cot | Sec | Csc | Sinh | Cosh | Tanh | Coth | Sech | Csch,
            _
        )
    ) || inert_head(u).is_some();
    known && !free_of(u, x)
}

/// The one function in which `u` is rational.
fn one_function(u: &Expr, x: &Expr, found: &mut Option<Expr>) -> bool {
    if free_of(u, x) {
        return true;
    }
    if is_function(u, x) {
        return *found.get_or_insert_with(|| u.clone()) == *u;
    }
    match u.node() {
        Node::Add(args) | Node::Mul(args) => args.iter().all(|a| one_function(a, x, found)),
        Node::Pow([base, n]) => int_of(n).is_some() && one_function(base, x, found),
        _ => false,
    }
}

/// `P(x)*R(f(x))` by the partial fractions of `R` in the function `f`, for a
/// polynomial `P` and one circular or hyperbolic function: the rules know
/// `P(x)/(a + b*f(x))**n`, but no function in the numerator.
pub(crate) fn in_one_function(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let (polynomial, rest): (Vec<Expr>, Vec<Expr>) = factors(u)
        .iter()
        .cloned()
        .partition(|f| poly_degree(f, x).is_some());
    let polynomial = c.mul(polynomial).map_err(eng)?;
    let pole = |f: &Expr| {
        let (base, n) = integer_power(f);
        n < 0 && matches!(base.node(), Node::Add(_))
    };
    if poly_degree(&polynomial, x).is_none_or(|d| d < 1) || !rest.iter().any(pole) {
        return Ok(None);
    }
    let rest = c.mul(rest).map_err(eng)?;
    let mut function = None;
    if !one_function(&rest, x, &mut function) {
        return Ok(None);
    }
    let Some(function) = function else {
        return Ok(None);
    };
    let t = c.dummy(Some("t"), &[], None).map_err(eng)?;
    let there = ExprMap::from_iter([(function.clone(), t.clone())]);
    let back = ExprMap::from_iter([(t.clone(), function)]);
    let replaced = |e: &Expr, map: &ExprMap<Expr>| -> Result<Expr, Fail> {
        let out = bela_core::subs::xreplace(std::slice::from_ref(e), map).map_err(eng)?;
        Ok(out[0].clone())
    };
    let parts = c
        .apart(&replaced(&rest, &there)?, Some(&t), false)
        .map_err(eng)?;
    let Node::Add(parts) = parts.node() else {
        return Ok(None);
    };
    let mut terms = vec![];
    for part in parts.iter() {
        let part = replaced(part, &back)?;
        terms.push(c.mul(vec![polynomial.clone(), part]).map_err(eng)?);
    }
    c.add(terms).map(Some).map_err(eng)
}

/// `sin(z)**n*cos(z)**m*(a*cos(z) + b*sin(z))**p` for integers `n > 0 > m` or
/// `m > 0 > n`, and `p < 0`: one function in the numerator by the sum and the
/// other, which leaves lower powers of both.
pub(crate) fn over_sine_and_cosine(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let which = |u: &Expr| -> Option<(usize, Expr)> {
        let name = match u.node() {
            Node::Func(Func::Sin, _) => "Rubi`sin",
            Node::Func(Func::Cos, _) => "Rubi`cos",
            _ => inert_head(u)?.0,
        };
        let k = ["Rubi`sin", "Rubi`cos"].iter().position(|n| *n == name)?;
        (!free_of(u, x)).then(|| (k, u.args()[0].clone()))
    };
    let mut powers = [0i64; 2];
    let mut functions: [Option<Expr>; 2] = [None, None];
    let mut argument: Option<Expr> = None;
    let mut sum = None;
    let mut others = vec![];
    for factor in factors(u) {
        let (base, n) = integer_power(factor);
        if let Some((k, z)) = which(base) {
            if *argument.get_or_insert_with(|| z.clone()) != z || functions[k].is_some() {
                return Ok(None);
            }
            powers[k] = n;
            functions[k] = Some(base.clone());
        } else if n < 0 && !free_of(base, x) && matches!(base.node(), Node::Add(_)) && sum.is_none()
        {
            sum = Some((base.clone(), n));
        } else if free_of(factor, x) {
            others.push(factor.clone());
        } else {
            return Ok(None);
        }
    }
    let ([Some(sine), Some(cosine)], Some((sum, p))) = (functions, sum) else {
        return Ok(None);
    };
    if powers[0].signum() * powers[1].signum() != -1 {
        return Ok(None);
    }
    let functions = [sine, cosine];
    let mut fronts = [vec![], vec![]];
    for term in sum.args() {
        let Some(k) = functions.iter().position(|f| factors(term).contains(f)) else {
            return Ok(None);
        };
        let front = c.div(term, &functions[k]).map_err(eng)?;
        if !free_of(&front, x) {
            return Ok(None);
        }
        fronts[k].push(front);
    }
    if fronts.iter().any(Vec::is_empty) {
        return Ok(None);
    }
    let fronts = fronts.map(|f| c.add(f));
    let [Ok(sine_front), Ok(cosine_front)] = fronts else {
        return Ok(None);
    };
    let fronts = [sine_front, cosine_front];
    // The function in the numerator is `(sum - other)/front`.
    let up = usize::from(powers[1] > 0);
    let down = 1 - up;
    let term = |front: Expr, less: i64, more: i64| -> Result<Expr, bela_core::Error> {
        let mut product = others.clone();
        product.push(front);
        product.push(c.pow(&functions[up], &c.integer(powers[up] - 1))?);
        product.push(c.pow(&functions[down], &c.integer(powers[down] + more))?);
        product.push(c.pow(&sum, &c.integer(p + less))?);
        c.mul(product)
    };
    let first = c.pow(&fronts[up], &c.integer(-1)).map_err(eng)?;
    let second = neg(c, &c.div(&fronts[down], &fronts[up]).map_err(eng)?)?;
    let terms = vec![
        term(first, 1, 0).map_err(eng)?,
        term(second, 0, 1).map_err(eng)?,
    ];
    c.add(terms).map(Some).map_err(eng)
}

/// `g/(A + B*sqrt(w))` as `g*A/N - g*B*sqrt(w)/N` with `N = A**2 - B**2*w`, for
/// polynomials `A`, `B`, and `w`.
pub(crate) fn rational_denominator(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let mut found = None;
    let mut others = vec![];
    for factor in factors(u) {
        let (base, n) = integer_power(factor);
        match base.node() {
            Node::Add(_) if n == -1 && found.is_none() && !rational_in(base, x) => {
                found = Some(base);
            }
            _ => others.push(factor.clone()),
        }
    }
    let Some(sum) = found else {
        return Ok(None);
    };
    let root_of = |f: &Expr| match f.node() {
        Node::Pow([w, e])
            if !free_of(w, x)
                && poly_degree(w, x).is_some()
                && rat_of(e)
                    .is_some_and(|e| e == num_rational::BigRational::new(1.into(), 2.into())) =>
        {
            Some(w.clone())
        }
        _ => None,
    };
    let mut inside: Option<Expr> = None;
    let (mut plain, mut fronts) = (vec![], vec![]);
    // A product of the root and a sum counts by its factors.
    for term in sum.args() {
        let roots: Vec<Expr> = factors(term).iter().filter_map(root_of).collect();
        match roots.as_slice() {
            [] => plain.push(term.clone()),
            [w] if *inside.get_or_insert_with(|| w.clone()) == *w => {
                let rest = factors(term).iter().filter(|f| root_of(f).is_none());
                fronts.push(c.mul(rest.cloned()).map_err(eng)?);
            }
            _ => return Ok(None),
        }
    }
    let Some(w) = inside else {
        return Ok(None);
    };
    let (a, b) = (c.add(plain).map_err(eng)?, c.add(fronts).map_err(eng)?);
    if a.is_zero() || poly_degree(&a, x).is_none() || poly_degree(&b, x).is_none() {
        return Ok(None);
    }
    let square = |e: &Expr| c.pow(e, &c.integer(2));
    let norm = c
        .sub(
            &square(&a).map_err(eng)?,
            &c.mul(vec![square(&b).map_err(eng)?, w.clone()])
                .map_err(eng)?,
        )
        .map_err(eng)?;
    let norm = c.expand(&norm).map_err(eng)?;
    if norm.is_zero() {
        return Ok(None);
    }
    let (rational, others): (Vec<Expr>, Vec<Expr>) =
        others.into_iter().partition(|f| rational_in(f, x));
    let part = |front: Vec<Expr>, rest: Vec<Expr>| -> Result<Expr, bela_core::Error> {
        let mut all = rational.clone();
        all.extend(front);
        let quotient = c.cancel(&c.div(&c.mul(all)?, &norm)?, &[])?;
        let mut product = vec![c.factor(&quotient, &[])?];
        product.extend(others.iter().cloned());
        product.extend(rest);
        c.mul(product)
    };
    let root = c.pow(&w, &c.rational(-1, 2).map_err(eng)?).map_err(eng)?;
    let first = part(vec![a], vec![]).map_err(eng)?;
    let second = part(vec![c.integer(-1), b, w], vec![root]).map_err(eng)?;
    c.add(vec![first, second]).map(Some).map_err(eng)
}

/// `u` with every `(a*exp(v) + b*exp(w))**-n` as
/// `exp(-n*w)*(a*exp(v - w) + b)**-n`, and one exponential for a product of
/// them: a rule needs a constant term.
pub(crate) fn with_constant_term(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let exponent = |term: &Expr| -> Option<(Vec<Expr>, Expr)> {
        let (inside, front): (Vec<Expr>, Vec<Expr>) =
            factors(term).iter().cloned().partition(|f| !free_of(f, x));
        match inside.as_slice() {
            [one] => match one.node() {
                Node::Func(Func::Exp, v) => Some((front, v[0].clone())),
                _ => None,
            },
            _ => None,
        }
    };
    let mut changed = false;
    let mut exponents = vec![];
    let mut out = vec![];
    for factor in factors(u) {
        let (base, n) = integer_power(factor);
        if let Node::Func(Func::Exp, v) = factor.node()
            && !free_of(factor, x)
        {
            exponents.push(v[0].clone());
        } else if let Node::Add(terms) = base.node()
            && n < 0
            && let [first, second] = &terms[..]
            && let (Some((a, v)), Some((b, w))) = (exponent(first), exponent(second))
        {
            let mut lead = a;
            let difference = c.sub(&v, &w).map_err(eng)?;
            let difference = c.expand(&difference).map_err(eng)?;
            lead.push(c.func(Func::Exp, &[difference]).map_err(eng)?);
            let sum = c
                .add(vec![c.mul(lead).map_err(eng)?, c.mul(b).map_err(eng)?])
                .map_err(eng)?;
            out.push(c.pow(&sum, &c.integer(n)).map_err(eng)?);
            exponents.push(c.mul(vec![c.integer(n), w]).map_err(eng)?);
            changed = true;
        } else {
            out.push(factor.clone());
        }
    }
    if !changed {
        return Ok(None);
    }
    let exponent = c.add(exponents).and_then(|e| c.expand(&e)).map_err(eng)?;
    out.push(c.func(Func::Exp, &[exponent]).map_err(eng)?);
    c.mul(out).map(Some).map_err(eng)
}

/// The largest power of the exponent below.
const POWER: i64 = 8;

/// The integral of `k*v'*v**n*exp(v)` for a fraction `v` in `x` and an integer
/// `n`: an exponential integral for `n < 0`, and elementary otherwise.
pub(crate) fn exponential_of_fraction(
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> Result<Option<Expr>, Fail> {
    let (exponentials, rest): (Vec<Expr>, Vec<Expr>) = factors(u)
        .iter()
        .cloned()
        .partition(|f| matches!(f.node(), Node::Func(Func::Exp, _)) && !free_of(f, x));
    let [exponential] = exponentials.as_slice() else {
        return Ok(None);
    };
    let v = &exponential.args()[0];
    if !rational_in(v, x) || poly_degree(v, x).is_some() {
        return Ok(None);
    }
    let rest = c.mul(rest).map_err(eng)?;
    if !rational_in(&rest, x) {
        return Ok(None);
    }
    let v = c.cancel(v, &[]).map_err(eng)?;
    let derivative = |e: &Expr| bela_core::diff::diff(e, x).map_err(eng);
    let quotient = |a: &Expr, b: &Expr| -> Result<Expr, Fail> {
        c.cancel(&c.div(a, b).map_err(eng)?, &[]).map_err(eng)
    };
    let growth = derivative(&v)?;
    let ratio = quotient(&rest, &growth)?;
    // `r'/r = n*v'/v` for `r = k*v**n`.
    let order = quotient(
        &c.mul(vec![derivative(&ratio)?, v.clone()]).map_err(eng)?,
        &c.mul(vec![ratio.clone(), growth]).map_err(eng)?,
    )?;
    let Some(n) = int_of(&order)
        .and_then(|n| n.to_i64())
        .filter(|n| n.abs() <= POWER)
    else {
        return Ok(None);
    };
    let power = |k: i64| c.pow(&v, &c.integer(k)).map_err(eng);
    let front = quotient(&ratio, &power(n)?)?;
    if !free_of(&front, x) {
        return Ok(None);
    }
    // Up or down to `v**0*exp(v)` or `exp(v)/v` by parts.
    let mut terms = vec![];
    let mut scale = c.one();
    let mut k = n;
    while k != 0 && k != -1 {
        let (at, next) = if k > 0 {
            (k, c.integer(-k))
        } else {
            (k + 1, c.rational(-1, k + 1).map_err(eng)?)
        };
        let lead = if k > 0 { c.one() } else { neg(c, &next)? };
        terms.push(
            c.mul(vec![scale.clone(), lead, power(at)?, exponential.clone()])
                .map_err(eng)?,
        );
        scale = c.mul(vec![scale, next]).map_err(eng)?;
        k += if k > 0 { -1 } else { 1 };
    }
    let last = if k == 0 {
        exponential.clone()
    } else {
        c.func(Func::Ei, std::slice::from_ref(&v)).map_err(eng)?
    };
    terms.push(c.mul(vec![scale, last]).map_err(eng)?);
    let sum = c.add(terms).map_err(eng)?;
    c.mul(vec![front, sum]).map(Some).map_err(eng)
}

/// A power of a sum of fractions, such as `(d/D - e*x**2/D)**2`, multiplied out:
/// the rule has chosen their denominators, and partial fractions would undo that.
pub(crate) fn power_of_fractions(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    const HIGHEST: i64 = 12;
    let (base, exponent) = match u.node() {
        Node::Pow([base, exponent]) => (base, int_of(exponent).and_then(|n| n.to_i64())),
        _ => (u, Some(1)),
    };
    let (Node::Add(parts), Some(exponent @ 1..=HIGHEST)) = (base.node(), exponent) else {
        return Ok(None);
    };
    let fraction = |e: &Expr| rational_in(e, x) && poly_degree(e, x).is_none();
    if !parts.iter().all(fraction) {
        return Ok(None);
    }
    let mut sum = vec![c.one()];
    for _ in 0..exponent {
        let mut next = Vec::with_capacity(sum.len() * parts.len());
        for term in &sum {
            for part in parts.iter() {
                next.push(c.mul(vec![term.clone(), part.clone()]).map_err(eng)?);
            }
        }
        // Equal products are taken together.
        let gathered = c.add(next).map_err(eng)?;
        sum = match gathered.node() {
            Node::Add(terms) => terms.to_vec(),
            _ => vec![gathered.clone()],
        };
    }
    c.add(sum).map(Some).map_err(eng)
}

#[cfg(test)]
mod tests {
    use super::*;

    type Form = fn(&Context, &Expr, &Expr) -> Result<Option<Expr>, Fail>;

    /// The new form has the values of the old one, and is another expression.
    #[test]
    fn forms_have_the_same_values() {
        bela_engine::install_all();
        let c = Context::new();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let x = c.symbol("x");
        let forms: [(Form, &str); 5] = [
            (
                in_powers_of_the_pole,
                "(a + b*x + 3*x**2 - a*x**3)/((2 + 5*x)**3*(b + 7*x)**(5/2))",
            ),
            (in_argument_of_logarithm, "x**2*sqrt(log(2*(a + b*x)**3))"),
            (in_one_function, "x/(a + b*sin(x))**2*sin(x)**3"),
            (with_constant_term, "(a*exp(x) + b*exp(3*x))**(-2)"),
            (rational_denominator, "x/(a + b*sqrt(1 + x))"),
        ];
        for (form, text) in forms {
            let u = parse(text);
            let Some(v) = form(&c, &u, &x).unwrap() else {
                panic!("no form for {u}");
            };
            assert_ne!(u, v);
            for at in ["3/10", "17/10"] {
                let mut gap = c.sub(&u, &v).unwrap();
                for (s, value) in [("x", at), ("a", "7/3"), ("b", "6/5")] {
                    gap = c.subs(&gap, &parse(s), &parse(value)).unwrap();
                }
                let gap = c.evalf(&gap, 15, &Default::default()).unwrap().to_string();
                assert!(gap == "0" || gap.contains("e-"), "{u} is not {v}: {gap}");
            }
        }
    }

    #[test]
    fn numbers_only_keep_their_form() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let text = "(1 + 2*x**3)/((2 + 5*x)**3*sqrt(3 + 7*x))";
        let u = bela_parsing::sympy::parse_expr(&c, text).unwrap();
        assert!(in_powers_of_the_pole(&c, &u, &x).unwrap().is_none());
    }
}
