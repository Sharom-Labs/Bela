//! Exact common-exponential coordinates for Rubi's substitution utilities.
//! A zero-intercept basis retains phase constants explicitly. Only provably
//! rational frequency ratios are accepted, then denominator normalization makes
//! every replacement an integer power (no principal-power branch guess).
use crate::Fail;
use crate::eval::{coefficient, free_of, poly_degree, rat_expr, rat_of};
use bela_core::{Context, Expr, Func, Node, Special};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

fn eng(e: bela_core::Error) -> Fail {
    Fail::Engine(e)
}

#[derive(Clone)]
struct Frequency {
    base: Expr,
    offset: Expr,
    slope: Expr,
    hyperbolic: bool,
}

fn frequency(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Frequency>, Fail> {
    let (base, arg, hyperbolic) = match u.node() {
        Node::Pow([base, arg]) if free_of(base, x) => (base.clone(), arg, false),
        Node::Func(Func::Exp, args) if args.len() == 1 => (c.special(Special::E), &args[0], false),
        Node::Func(f, args)
            if args.len() == 1
                && matches!(
                    f,
                    Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth | Func::Sech | Func::Csch
                ) =>
        {
            (c.special(Special::E), &args[0], true)
        }
        _ => return Ok(None),
    };
    if poly_degree(arg, x) != Some(1) {
        return Ok(None);
    }
    Ok(Some(Frequency {
        base,
        offset: coefficient(c, arg, x, 0)?,
        slope: coefficient(c, arg, x, 1)?,
        hyperbolic,
    }))
}

fn collect(c: &Context, u: &Expr, x: &Expr, out: &mut Vec<Frequency>) -> Result<bool, Fail> {
    if free_of(u, x) {
        return Ok(true);
    }
    if u == x {
        return Ok(false);
    }
    if let Some(f) = frequency(c, u, x)? {
        out.push(f);
        return Ok(true);
    }
    // Arbitrary mathematical functions of the common exponential are valid;
    // calculus and binder nodes are not substitution-safe traversal containers.
    if !matches!(
        u.node(),
        Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(_, _)
    ) {
        return Ok(false);
    }
    for arg in u.args() {
        if !collect(c, arg, x, out)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn scale(c: &Context, f: &Frequency) -> Result<Expr, Fail> {
    c.mul(vec![
        c.func(Func::Log, std::slice::from_ref(&f.base))
            .map_err(eng)?,
        f.slope.clone(),
    ])
    .map_err(eng)
}
fn ratio(c: &Context, a: &Expr, b: &Expr) -> Result<Option<BigRational>, Fail> {
    let r = c.div(a, b).map_err(eng)?;
    let r = c.expand(&r).map_err(eng)?;
    let r = c.cancel(&c.together(&r).map_err(eng)?, &[]).map_err(eng)?;
    Ok(rat_of(&r))
}
fn gcd(mut a: BigInt, mut b: BigInt) -> BigInt {
    while !b.is_zero() {
        let r = &a % &b;
        a = b;
        b = r;
    }
    a
}

pub(crate) struct Coordinate {
    base: Expr,
    slope: Expr,
    scale: Expr,
}
impl Coordinate {
    pub(crate) fn basis(&self, c: &Context, x: &Expr) -> Result<Expr, Fail> {
        c.pow(
            &self.base,
            &c.mul(vec![self.slope.clone(), x.clone()]).map_err(eng)?,
        )
        .map_err(eng)
    }
    pub(crate) fn transform(&self, c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
        if free_of(u, x) {
            return Ok(u.clone());
        }
        if let Some(f) = frequency(c, u, x)? {
            let power = ratio(c, &scale(c, &f)?, &self.scale)?
                .filter(|p| p.is_integer())
                .ok_or_else(|| {
                    Fail::Unsupported("unproved integer exponential coordinate".into())
                })?;
            let t = c.pow(x, &rat_expr(c, &power)?).map_err(eng)?;
            let phase = c.pow(&f.base, &f.offset).map_err(eng)?;
            let t = c.mul(vec![phase, t]).map_err(eng)?;
            if !f.hyperbolic {
                return Ok(t);
            }
            let inverse = c.pow(&t, &c.integer(-1)).map_err(eng)?;
            let sum = c.add(vec![t.clone(), inverse.clone()]).map_err(eng)?;
            let difference = c.sub(&t, &inverse).map_err(eng)?;
            return match u.node() {
                Node::Func(Func::Sinh, _) => c.div(&difference, &c.integer(2)),
                Node::Func(Func::Cosh, _) => c.div(&sum, &c.integer(2)),
                Node::Func(Func::Tanh, _) => c.div(&difference, &sum),
                Node::Func(Func::Coth, _) => c.div(&sum, &difference),
                Node::Func(Func::Sech, _) => c.div(&c.integer(2), &sum),
                Node::Func(Func::Csch, _) => c.div(&c.integer(2), &difference),
                _ => unreachable!(),
            }
            .map_err(eng);
        }
        let args = u
            .args()
            .iter()
            .map(|a| self.transform(c, a, x))
            .collect::<Result<Vec<_>, _>>()?;
        c.rebuild(u.node(), args).map_err(eng)
    }
}

pub(crate) fn analyze(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Coordinate>, Fail> {
    let mut frequencies = Vec::new();
    if !collect(c, u, x, &mut frequencies)? || !frequencies.iter().any(|f| !f.hyperbolic) {
        return Ok(None);
    }
    let first = &frequencies[0];
    let first_scale = scale(c, first)?;
    if first_scale.is_zero() {
        return Ok(None);
    }
    let mut denominator = BigInt::one();
    for f in &frequencies {
        let Some(r) = ratio(c, &scale(c, f)?, &first_scale)? else {
            return Ok(None);
        };
        denominator = &denominator / gcd(denominator.clone(), r.denom().clone()) * r.denom();
    }
    let d = rat_expr(c, &BigRational::from_integer(denominator))?;
    Ok(Some(Coordinate {
        base: first.base.clone(),
        slope: c.div(&first.slope, &d).map_err(eng)?,
        scale: c.div(&first_scale, &d).map_err(eng)?,
    }))
}

/// `u` with `exp((a + b)*x**n)` for `exp(a*x**n + b*x**n)`, in every factor. A
/// rule for one power of `x` doesn't see that the second one has only one.
pub(crate) fn like_terms_collected(
    c: &Context,
    u: &Expr,
    x: &Expr,
) -> bela_core::Result<Option<Expr>> {
    let factors = match u.node() {
        Node::Mul(factors) => factors.as_ref(),
        _ => std::slice::from_ref(u),
    };
    let mut changed = false;
    let mut out = Vec::with_capacity(factors.len());
    for factor in factors {
        let collected = match factor.node() {
            Node::Func(Func::Exp, exponent) => match exponent[0].node() {
                Node::Add(terms) => one_power(c, terms, x)?,
                _ => None,
            },
            _ => None,
        };
        changed |= collected.is_some();
        out.push(match collected {
            Some(exponent) => c.func(Func::Exp, &[exponent])?,
            None => factor.clone(),
        });
    }
    if changed {
        c.mul(out).map(Some)
    } else {
        Ok(None)
    }
}

/// The sum of `terms` as one coefficient times a power of `x`.
fn one_power(c: &Context, terms: &[Expr], x: &Expr) -> bela_core::Result<Option<Expr>> {
    let mut power: Option<&Expr> = None;
    let mut coefficients = vec![];
    for term in terms {
        let factors = match term.node() {
            Node::Mul(factors) => factors.as_ref(),
            _ => std::slice::from_ref(term),
        };
        let mut with_x = factors.iter().filter(|e| !crate::eval::free_of(e, x));
        let (Some(here), None) = (with_x.next(), with_x.next()) else {
            return Ok(None);
        };
        let is_power = here == x
            || matches!(here.node(), Node::Pow([b, n]) if b == x && crate::eval::free_of(n, x));
        if !is_power || *power.get_or_insert(here) != here {
            return Ok(None);
        }
        let free: Vec<Expr> = factors.iter().filter(|e| *e != here).cloned().collect();
        coefficients.push(c.mul(free)?);
    }
    let Some(power) = power else {
        return Ok(None);
    };
    c.mul(vec![c.add(coefficients)?, power.clone()]).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn substitution_preserves_phases_and_integer_powers() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for source in [
            "exp(x)+exp(x/2)",
            "exp(-2*x)/(1+exp(3*x))",
            "exp(x)+sinh(1+x)",
            "exp(x)+cosh(-2+x/2)",
            "2**(1+3*x)+2**(-2+x)",
            "sin(exp(x))+exp(2*x)",
        ] {
            let u = bela_parsing::sympy::parse_expr(&c, source).unwrap();
            let coordinate = analyze(&c, &u, &x).unwrap().unwrap();
            let transformed = coordinate.transform(&c, &u, &x).unwrap();
            let recovered = c
                .subs(&transformed, &x, &coordinate.basis(&c, &x).unwrap())
                .unwrap();
            let residual = c.sub(&recovered, &u).unwrap();
            for point in ["-5/3", "1/5", "1/5+I/7", "-1/5-I/7"] {
                let point = bela_parsing::sympy::parse_expr(&c, point).unwrap();
                let value = c.subs(&residual, &x, &point).unwrap();
                let (re, im) = crate::eval::numeric(&c, &value).unwrap();
                assert!(
                    re.hypot(im) < 1e-12,
                    "{source}: {recovered} at {point}: {re}+{im}i"
                );
            }
        }
    }
    #[test]
    fn rejects_unproved_coordinates_and_implicit_only_hyperbolics() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for source in [
            "x*exp(x)",
            "exp(x**2)",
            "cosh(x)",
            "exp(x)+exp(a*x)",
            "exp(x)+x",
            "exp(x)+exp(sqrt(2)*x)",
        ] {
            let u = bela_parsing::sympy::parse_expr(&c, source).unwrap();
            assert!(analyze(&c, &u, &x).unwrap().is_none(), "{source}");
        }
    }
}
