//! Partial fractions with symbolic roots, for the cases of Rubi's
//! `ExpandIntegrand` where the denominator is a binomial `a + b*w**n` or a
//! trinomial `a + b*w**n + c*w**(2*n)` in the variable or in one function `w` of
//! it. Every step is an identity of rational functions of `w`.
use bela_core::{Context, Expr, Node};
use std::collections::BTreeMap;

use crate::Fail;
use crate::eval::{free_of, int_of, is_zero, rt};

/// The largest exponent and power that are split.
const LARGEST: i64 = 8;

fn eng(e: bela_core::Error) -> Fail {
    Fail::Engine(e)
}

fn small(e: &Expr) -> Option<i64> {
    i64::try_from(int_of(e)?).ok()
}

/// `w**k` as `(w, k)` for `x` or a function of it.
fn power<'a>(e: &'a Expr, x: &Expr) -> Option<(&'a Expr, i64)> {
    let atom = |e: &Expr| e == x || matches!(e.node(), Node::Func(..) | Node::Apply(..));
    match e.node() {
        Node::Pow([base, k]) if atom(base) => Some((base, small(k)?)),
        _ if atom(e) => Some((e, 1)),
        _ => None,
    }
}

/// The coefficients of a polynomial in one `w`, by their exponents.
fn polynomial(c: &Context, e: &Expr, x: &Expr) -> Result<Option<(Expr, Terms)>, Fail> {
    let Node::Add(sum) = e.node() else {
        return Ok(None);
    };
    let mut atom: Option<Expr> = None;
    let mut parts: BTreeMap<i64, Vec<Expr>> = BTreeMap::new();
    for t in sum.iter() {
        let factors = match t.node() {
            Node::Mul(factors) => factors.to_vec(),
            _ => vec![t.clone()],
        };
        let (coefficient, rest): (Vec<Expr>, Vec<Expr>) =
            factors.into_iter().partition(|f| free_of(f, x));
        let exponent = match rest.as_slice() {
            [] => 0,
            [one] => {
                let Some((w, k)) = power(one, x) else {
                    return Ok(None);
                };
                if atom.get_or_insert_with(|| w.clone()) != w || k < 1 {
                    return Ok(None);
                }
                k
            }
            _ => return Ok(None),
        };
        let coefficient = c.mul(coefficient).map_err(eng)?;
        parts.entry(exponent).or_default().push(coefficient);
    }
    let Some(w) = atom else {
        return Ok(None);
    };
    let mut terms = Terms::new();
    for (k, coefficients) in parts {
        terms.insert(k, c.add(coefficients).map_err(eng)?);
    }
    Ok(Some((w, terms)))
}

type Terms = BTreeMap<i64, Expr>;

/// `u` as a sum over the roots of one of its denominators, `None` if there is
/// no such binomial or trinomial.
pub(crate) fn split(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let factors = match u.node() {
        Node::Mul(factors) => factors.to_vec(),
        _ => vec![u.clone()],
    };
    for (i, factor) in factors.iter().enumerate() {
        let Node::Pow([base, exponent]) = factor.node() else {
            continue;
        };
        let Some(p) = small(exponent).filter(|p| (-LARGEST..0).contains(p)) else {
            continue;
        };
        let Some((w, terms)) = polynomial(c, base, x)? else {
            continue;
        };
        // The power of `w` in the numerator, and the other factors.
        let mut m = 0;
        let mut others = Vec::new();
        for (j, f) in factors.iter().enumerate() {
            match power(f, x) {
                _ if i == j => (),
                Some((v, k)) if *v == w => m += k,
                _ => others.push(f.clone()),
            }
        }
        if m.abs() > 2 * LARGEST {
            continue;
        }
        let Some(sum) = fractions(c, &terms, &w, m, -p)? else {
            continue;
        };
        let out = sum
            .into_iter()
            .map(|t| {
                let mut factors = others.clone();
                factors.push(t);
                c.mul(factors).map_err(eng)
            })
            .collect::<Result<Vec<_>, _>>()?;
        return c.add(out).map(Some).map_err(eng);
    }
    Ok(None)
}

/// `w**m/D**p` as a sum, for `D` with the given terms.
fn fractions(
    c: &Context,
    terms: &Terms,
    w: &Expr,
    m: i64,
    p: i64,
) -> Result<Option<Vec<Expr>>, Fail> {
    let exponents: Vec<i64> = terms.keys().copied().collect();
    let [0, middle @ .., n] = exponents.as_slice() else {
        return Ok(None);
    };
    let (n, a, lead) = (*n, &terms[&0], &terms[n]);
    if n > LARGEST || is_zero(c, a)? || is_zero(c, lead)? {
        return Ok(None);
    }
    let binomial = middle.is_empty();
    if p == 1 && !(0..n).contains(&m) {
        return reduced(c, terms, w, m, n);
    }
    let mul = |a: Vec<Expr>| c.mul(a).map_err(eng);
    let inverse = |e: &Expr| c.pow(e, &c.integer(-1)).map_err(eng);
    let to = |k: i64| c.pow(w, &c.integer(k)).map_err(eng);
    if binomial && p == 1 && n > 1 {
        // w**m/(a + b*w**n) = sum(r**m/(1 - w/r))/(a*n) over the roots r.
        let ratio = mul(vec![c.integer(-1), a.clone(), inverse(lead)?])?;
        let root = rt(c, &ratio, &c.integer(n))?;
        let scale = inverse(&mul(vec![a.clone(), c.integer(n)])?)?;
        let mut out = Vec::new();
        for k in 0..n {
            let turn = c
                .pow(&c.integer(-1), &c.rational(2 * k, n).map_err(eng)?)
                .map_err(eng)?;
            let r = mul(vec![turn, root.clone()])?;
            let over = inverse(&c.sub(&r, w).map_err(eng)?)?;
            let weight = c.pow(&r, &c.integer(m + 1)).map_err(eng)?;
            out.push(mul(vec![scale.clone(), weight, over])?);
        }
        return Ok(Some(out));
    }
    if binomial && n == 2 && m == 0 {
        return square_poles(c, a, lead, w, p).map(Some);
    }
    if let [k] = middle
        && 2 * k == n
        && p == 1
    {
        let b = &terms[k];
        let discriminant = c
            .sub(
                &mul(vec![b.clone(), b.clone()])?,
                &mul(vec![c.integer(4), a.clone(), lead.clone()])?,
            )
            .map_err(eng)?;
        if is_zero(c, &discriminant)? {
            return Ok(None);
        }
        let q = rt(c, &discriminant, &c.integer(2))?;
        let twice = mul(vec![c.integer(2), lead.clone()])?;
        let mut out = Vec::new();
        for sign in [1, -1] {
            let shifted = c.sub(b, &mul(vec![c.integer(sign), q.clone()])?);
            let base = c
                .add(vec![
                    shifted.map_err(eng)?,
                    mul(vec![twice.clone(), to(*k)?])?,
                ])
                .map_err(eng)?;
            let weight = mul(vec![c.integer(sign), twice.clone(), inverse(&q)?, to(m)?])?;
            out.push(mul(vec![weight, inverse(&base)?])?);
        }
        return Ok(Some(out));
    }
    Ok(None)
}

/// One step of the division by `D`, from above for a large power in the
/// numerator and from below for a negative one.
fn reduced(
    c: &Context,
    terms: &Terms,
    w: &Expr,
    m: i64,
    n: i64,
) -> Result<Option<Vec<Expr>>, Fail> {
    let to = |k: i64| c.pow(w, &c.integer(k)).map_err(eng);
    let at = if m < 0 { 0 } else { n };
    let over = c.pow(&terms[&at], &c.integer(-1)).map_err(eng)?;
    let mut out = vec![c.mul(vec![over.clone(), to(m - at)?]).map_err(eng)?];
    let denominator = terms
        .iter()
        .map(|(k, a)| c.mul(vec![a.clone(), to(*k)?]).map_err(eng))
        .collect::<Result<Vec<_>, _>>()?;
    let denominator = c.add(denominator).map_err(eng)?;
    let below = c.pow(&denominator, &c.integer(-1)).map_err(eng)?;
    for (k, a) in terms.iter().filter(|(k, _)| **k != at) {
        let weight = vec![
            c.integer(-1),
            over.clone(),
            a.clone(),
            to(m - at + k)?,
            below.clone(),
        ];
        out.push(c.mul(weight).map_err(eng)?);
    }
    Ok(Some(out))
}

/// `1/(a + b*w**2)**p` by the powers of `A = 1/(1 - w/r)` and `B = 1/(1 + w/r)`,
/// for which `A*B = (A + B)/2`.
fn square_poles(c: &Context, a: &Expr, b: &Expr, w: &Expr, p: i64) -> Result<Vec<Expr>, Fail> {
    // The coefficients of A**i*B**j over powers of 2, both symmetric in A and B.
    let mut open = BTreeMap::from([((p, p), (1i64, 0u32))]);
    let mut pure: BTreeMap<i64, Vec<(i64, u32)>> = BTreeMap::new();
    while let Some(((i, j), (n, halves))) = open.pop_last() {
        if j == 0 || i == 0 {
            pure.entry(i.max(j)).or_default().push((n, halves));
            continue;
        }
        for next in [(i, j - 1), (i - 1, j)] {
            let next = (next.0.max(next.1), next.0.min(next.1));
            let entry = open.entry(next).or_insert((0, halves + 1));
            // Every way to a pair takes the same number of steps.
            entry.0 += n;
        }
    }
    let ratio = c.div(&c.neg(a).map_err(eng)?, b).map_err(eng)?;
    let root = rt(c, &ratio, &c.integer(2))?;
    let scale = c.pow(a, &c.integer(-p)).map_err(eng)?;
    let mut out = Vec::new();
    for (power, parts) in pure {
        let mut weight = c.integer(0);
        for (n, halves) in parts {
            let part = c.rational(n, 1i64 << halves).map_err(eng)?;
            weight = c.add(vec![weight, part]).map_err(eng)?;
        }
        // The pairs above are unordered, so that each stands for half of both.
        let weight = c.mul(vec![weight, c.rational(1, 2).map_err(eng)?]);
        let weight = weight.map_err(eng)?;
        for sign in [1, -1] {
            let r = c.mul(vec![c.integer(sign), root.clone()]).map_err(eng)?;
            let over = c
                .pow(&c.sub(&r, w).map_err(eng)?, &c.integer(-power))
                .map_err(eng)?;
            let top = c.pow(&r, &c.integer(power)).map_err(eng)?;
            let t = vec![scale.clone(), weight.clone(), top, over];
            out.push(c.mul(t).map_err(eng)?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_have_the_value_of_the_quotient() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        for u in [
            "log(x+1)/(a+b*x**4)",
            "x**2*log(x+1)/(a+b*x**3)",
            "x**5*log(x+1)/(a+b*x**3)",
            "1/(a+b*sin(x)**5)",
            "sin(x)**4/(a+b*sin(x)+d*sin(x)**2)",
            "1/(sin(x)*(a+b*sin(x)+d*sin(x)**2))",
            "log(x)/(a+b*x**2+d*x**4)",
            "acos(x)/(a+b*x**2)**2",
            "acos(x)/(a+b*x**2)**3",
        ] {
            let u = parse(u);
            let sum = split(&c, &u, &x).unwrap().unwrap();
            assert!(matches!(sum.node(), Node::Add(_)), "{sum}");
            let mut difference = c.sub(&sum, &u).unwrap();
            for (s, v) in [("x", "5/9"), ("a", "7/3"), ("b", "-3/5"), ("d", "4/7")] {
                difference = c.subs(&difference, &c.symbol(s), &parse(v)).unwrap();
            }
            let (re, im) = crate::eval::numeric(&c, &difference).unwrap();
            assert!(re.abs() + im.abs() < 1e-9, "{u} -> {sum}");
        }
        for u in [
            "log(x)/(a+b*x+x**3)",
            "log(x)/(x**2+2*x+1)",
            "log(x)/sin(x)",
        ] {
            assert!(split(&c, &parse(u), &x).unwrap().is_none());
        }
    }
}
