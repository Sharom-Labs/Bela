//! Rubi utilities that rewrite an integrand without integrating: Pythagorean
//! identities, polynomials in an expression, and powers of the variable.
use bela_core::{Context, Expr, Node};

use crate::Fail;
use crate::eval::{free_of, int_of, neg, rational_in};
use crate::trig::inert;

fn eng(e: bela_core::Error) -> Fail {
    Fail::Engine(e)
}

/// `r*f(v)**2 + q` is `s*r*g(v)**2` when `q` is `t*r`, as `(f, t, g, s)`.
const PYTHAGOREAN: [(&str, bool, &str, bool); 6] = [
    ("Rubi`sin", false, "Rubi`cos", false),
    ("Rubi`cos", false, "Rubi`sin", false),
    ("Rubi`tan", true, "Rubi`sec", true),
    ("Rubi`cot", true, "Rubi`csc", true),
    ("Rubi`sec", false, "Rubi`tan", true),
    ("Rubi`csc", false, "Rubi`cot", true),
];

/// `u` with each sum of the form `a - a*sin(v)**2`, `a + a*tan(v)**2`, and so on
/// written as one square; `None` if there is none.
pub(crate) fn trig_simplify(c: &Context, u: &Expr) -> Result<Option<Expr>, Fail> {
    if u.args().is_empty() {
        return Ok(None);
    }
    let mut changed = false;
    let mut args = Vec::with_capacity(u.args().len());
    for a in u.args() {
        let new = trig_simplify(c, a)?;
        changed |= new.is_some();
        args.push(new.unwrap_or_else(|| a.clone()));
    }
    let mut out = if changed {
        c.rebuild(u.node(), args).map_err(eng)?
    } else {
        u.clone()
    };
    while let Node::Add(terms) = out.node() {
        let Some(next) = one_square(c, terms)? else {
            break;
        };
        out = next;
        changed = true;
    }
    Ok(changed.then_some(out))
}

fn one_square(c: &Context, terms: &[Expr]) -> Result<Option<Expr>, Fail> {
    for (i, term) in terms.iter().enumerate() {
        let factors = match term.node() {
            Node::Mul(factors) => factors.to_vec(),
            _ => vec![term.clone()],
        };
        for (j, factor) in factors.iter().enumerate() {
            let Node::Pow([base, two]) = factor.node() else {
                continue;
            };
            let Node::Apply(head, args) = base.node() else {
                continue;
            };
            let Some((_, same, other, positive)) =
                PYTHAGOREAN.iter().find(|row| row.0 == head.name())
            else {
                continue;
            };
            if int_of(two) != Some(2.into()) {
                continue;
            }
            let rest = factors.iter().enumerate().filter(|(k, _)| *k != j);
            let r = c.mul(rest.map(|(_, f)| f.clone())).map_err(eng)?;
            let q = if *same { r.clone() } else { neg(c, &r)? };
            let Some(k) = terms.iter().position(|t| *t == q) else {
                continue;
            };
            let square = c
                .pow(&inert(c, other, &args[0])?, &c.integer(2))
                .map_err(eng)?;
            let front = if *positive { r } else { neg(c, &r)? };
            let mut left: Vec<Expr> = terms.to_vec();
            left[i] = c.mul(vec![front, square]).map_err(eng)?;
            left.remove(k);
            return c.add(left).map(Some).map_err(eng);
        }
    }
    Ok(None)
}

fn parts(u: &Expr, sum: bool) -> &[Expr] {
    match u.node() {
        Node::Add(terms) if sum => terms,
        Node::Mul(factors) if !sum => factors,
        _ => std::slice::from_ref(u),
    }
}

/// `u` as `free + factor*w`: the terms and factors without `x`, and the rest.
fn affine(c: &Context, u: &Expr, x: &Expr) -> Result<(Expr, Expr, Expr), Fail> {
    let split = |u: &Expr, sum: bool| -> (Vec<Expr>, Vec<Expr>) {
        parts(u, sum).iter().cloned().partition(|t| free_of(t, x))
    };
    let (free, rest) = split(u, true);
    let rest = c.add(rest).map_err(eng)?;
    let (factor, w) = split(&rest, false);
    Ok((
        c.add(free).map_err(eng)?,
        c.mul(factor).map_err(eng)?,
        c.mul(w).map_err(eng)?,
    ))
}

/// How often `w` is a factor of `u`, a power of the same base.
fn multiplicity(u: &Expr, w: &Expr) -> Option<i64> {
    fn power(e: &Expr) -> Option<(&Expr, i64)> {
        match e.node() {
            Node::Pow([b, n]) => Some((b, i64::try_from(int_of(n)?).ok()?)),
            _ => Some((e, 1)),
        }
    }
    let ((b, n), (d, m)) = (power(u)?, power(w)?);
    (b == d && n % m == 0 && n / m > 0).then_some(n / m)
}

/// Whether `v` is a polynomial in `u`, apart from what is free of `x`.
pub(crate) fn polynomial_in(c: &Context, v: &Expr, u: &Expr, x: &Expr) -> Result<bool, Fail> {
    fn test(v: &Expr, w: &Expr, x: &Expr) -> bool {
        if free_of(v, x) || v == w || multiplicity(v, w).is_some() {
            return true;
        }
        match v.node() {
            Node::Add(args) | Node::Mul(args) => args.iter().all(|a| test(a, w, x)),
            Node::Pow([b, n]) => int_of(n).is_some_and(|n| n > 0.into()) && test(b, w, x),
            _ => false,
        }
    }
    let (_, _, w) = affine(c, u, x)?;
    Ok(!free_of(&w, x) && test(v, &w, x))
}

/// The polynomial in `x` that gives `v` at `u`.
pub(crate) fn polynomial_in_subst(c: &Context, v: &Expr, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    fn replace(c: &Context, v: &Expr, w: &Expr, x: &Expr, by: &Expr) -> Result<Expr, Fail> {
        if free_of(v, x) {
            return Ok(v.clone());
        }
        if v == w {
            return Ok(by.clone());
        }
        if let Some(n) = multiplicity(v, w) {
            return c.pow(by, &c.integer(n)).map_err(eng);
        }
        let args = v
            .args()
            .iter()
            .map(|a| replace(c, a, w, x, by))
            .collect::<Result<Vec<_>, _>>()?;
        c.rebuild(v.node(), args).map_err(eng)
    }
    let (free, factor, w) = affine(c, u, x)?;
    let over = c.pow(&factor, &c.integer(-1)).map_err(eng)?;
    let by = c
        .mul(vec![over, c.sub(x, &free).map_err(eng)?])
        .map_err(eng)?;
    replace(c, v, &w, x, &by)
}

/// `u` with `x**k` for `x`: `x` stands for a principal root of the old
/// variable, so that `(x**k)**n` is `x**(k*n)`.
pub(crate) fn power_for_variable(c: &Context, u: &Expr, x: &Expr, k: &Expr) -> Result<Expr, Fail> {
    if u == x {
        return c.pow(x, k).map_err(eng);
    }
    if free_of(u, x) {
        return Ok(u.clone());
    }
    if let Node::Pow([b, n]) = u.node()
        && b == x
        && free_of(n, x)
    {
        return c
            .pow(x, &c.mul(vec![k.clone(), n.clone()]).map_err(eng)?)
            .map_err(eng);
    }
    let args = u
        .args()
        .iter()
        .map(|a| power_for_variable(c, a, x, k))
        .collect::<Result<Vec<_>, _>>()?;
    c.rebuild(u.node(), args).map_err(eng)
}

fn size(u: &Expr) -> usize {
    1 + u.args().iter().map(size).sum::<usize>()
}

/// Whether the integrand `u` is clearly simpler than `v`: a quarter shorter, or
/// a rational function where `v` is none.
pub(crate) fn simpler_integrand(u: &Expr, v: &Expr, x: &Expr) -> bool {
    4 * size(u) < 3 * size(v) || rational_in(u, x) && !rational_in(v, x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Context, Expr) {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        (c, x)
    }

    #[test]
    fn squares_come_from_pythagorean_sums() {
        let (c, x) = setup();
        let parse = |s: &str| {
            let e = bela_parsing::sympy::parse_expr(&c, s).unwrap();
            crate::trig::deactivate(&c, &e, &x).unwrap()
        };
        for (sum, square) in [
            ("1 - sin(x)**2", "cos(x)**2"),
            ("sqrt(a - a*cos(3*x)**2)", "sqrt(a*sin(3*x)**2)"),
            ("a + a*tan(x)**2 + b", "a*sec(x)**2 + b"),
            ("1 - csc(x)**2", "-cot(x)**2"),
            ("a*b*sec(x)**2 - a*b", "a*b*tan(x)**2"),
        ] {
            // In the ordinary functions: the inert forms write a cosine as a sine.
            let active = |e: &Expr| crate::trig::activate(&c, e).unwrap();
            let found = trig_simplify(&c, &parse(sum)).unwrap().unwrap();
            assert_eq!(active(&found), active(&parse(square)));
        }
        for sum in ["1 + sin(x)**2", "2 - csc(x)**2", "a + b*tan(x)**2"] {
            assert_eq!(trig_simplify(&c, &parse(sum)).unwrap(), None);
        }
    }

    #[test]
    fn polynomials_in_an_expression_are_recovered() {
        let (c, x) = setup();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let u = parse("a + 3*x**2");
        let v = parse("x**4 + b*x**2 + 1");
        assert!(polynomial_in(&c, &v, &u, &x).unwrap());
        let p = polynomial_in_subst(&c, &v, &u, &x).unwrap();
        let back = c.subs(&p, &x, &u).unwrap();
        assert_eq!(c.expand(&c.sub(&back, &v).unwrap()).unwrap(), c.integer(0));
        assert!(!polynomial_in(&c, &parse("x**3 + x**2"), &u, &x).unwrap());
        assert!(!polynomial_in(&c, &parse("1/x**2"), &u, &x).unwrap());
    }

    #[test]
    fn roots_of_the_variable_become_powers() {
        let (c, x) = setup();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let u = parse("log(x + sqrt(x))/x**(3/2)");
        let u = power_for_variable(&c, &u, &x, &c.integer(2)).unwrap();
        assert_eq!(u, parse("log(x**2 + x)/x**3"));
    }
}
