//! Shorter forms of an antiderivative: common factors taken out, and one
//! function for a sum of squares.
#[allow(unused_imports)]
use crate::prelude::*;
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use super::choose::size;
use crate::expr::{Context, Expr, Func, Node};
use crate::has;
use crate::number::Number;

/// `primitive`, or a form of it that isn't longer:
///
/// - `log(cos(u))` for the logarithm of `1 - sin(u)**2`, and the like,
/// - `(3*x + 2)*u/11` for `(6*x + 4)*u/22`,
/// - `(k*x + 1)*u/k**2` for `(x/k + 1/k**2)*u`,
/// - `tanh(u)` for `sinh(u)/cosh(u)`, and one power of `I` for several,
/// - `u` for `u**(n + 1)*u**(-n)`,
/// - `asin(3*x - 2)` for `-asin(2 - 3*x)`,
/// - `(v + w)*sqrt(u)` for `v*sqrt(u) + w*sqrt(u)`.
pub(super) fn shorter(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> Expr {
    let found = simplified(c, x, primitive);
    let failed = crate::build::take_pending_error().is_some();
    match found {
        Some(e)
            if !failed
                && e != *primitive
                && size(&e) <= size(primitive)
                && super::verify::antiderivative(c, f, x, &e) =>
        {
            e
        }
        _ => primitive.clone(),
    }
}

/// `e` with every node simplified, from the inside out. `None` if a node can't
/// be built again.
pub(super) fn simplified(c: &Context, x: &Expr, e: &Expr) -> Option<Expr> {
    if e.args().is_empty() || !has(e, x) {
        return Some(e.clone());
    }
    let mut args = vec![];
    for a in e.args() {
        args.push(simplified(c, x, a)?);
    }
    let e = if args == e.args() {
        e.clone()
    } else {
        c.rebuild_r(e, args).ok()?
    };
    let new = match e.node() {
        Node::Func(Func::Log, a) => super::trigonometric::logarithm_of_square(c, &a[0], x),
        Node::Mul(factors) => {
            let factors: &[Expr] = factors;
            let mut better = None;
            for method in [
                without_two_signs,
                one_power_of_i,
                one_power_of_a_base,
                without_powers,
            ] {
                let now = better.as_deref().unwrap_or(factors);
                better = method(c, x, now).or(better);
            }
            let now = better.as_deref().unwrap_or(factors);
            super::trigonometric::quotient(c, now, x)
                .or_else(|| without_content(c, now))
                .or_else(|| better.map(|factors| c.mul_(factors)))
        }
        Node::Add(terms) => common_radical(c, x, terms),
        _ => None,
    };
    Some(new.filter(|new| size(new) <= size(&e)).unwrap_or(e))
}

fn rational(e: &Expr) -> Option<BigRational> {
    match e.node() {
        Node::Number(Number::Integer(n)) => Some(BigRational::from_integer(n.to_big())),
        Node::Number(Number::Rational(r)) => {
            Some(BigRational::new(r.numer().to_big(), r.denom().to_big()))
        }
        _ => None,
    }
}

fn factors_of(e: &Expr) -> Vec<Expr> {
    match e.node() {
        Node::Mul(factors) => factors.to_vec(),
        _ => vec![e.clone()],
    }
}

/// The rational coefficient of a term.
fn coefficient(term: &Expr) -> BigRational {
    match term.node() {
        Node::Mul(factors) => factors.iter().find_map(rational),
        _ => rational(term),
    }
    .unwrap_or_else(BigRational::one)
}

fn number(c: &Context, r: &BigRational) -> Expr {
    c.rat(r.numer().clone().into(), r.denom().clone().into())
}

fn scaled(c: &Context, terms: &[Expr], by: &BigRational) -> Expr {
    let by = number(c, by);
    c.add_(
        terms
            .iter()
            .map(|t| c.mul_(vec![by.clone(), t.clone()]))
            .collect(),
    )
}

/// The product with the greatest common factor of the coefficients of each sum
/// multiplied into its own coefficient.
fn without_content(c: &Context, factors: &[Expr]) -> Option<Expr> {
    let mut total = BigRational::one();
    let mut changed = false;
    let mut out = vec![];
    for e in factors {
        if let Some(r) = rational(e) {
            total *= r;
            continue;
        }
        let Node::Add(terms) = e.node() else {
            out.push(e.clone());
            continue;
        };
        let (mut numerators, mut denominators) = (BigInt::zero(), BigInt::one());
        for t in terms.iter() {
            let r = coefficient(t);
            numerators = numerators.gcd(r.numer());
            denominators = denominators.lcm(r.denom());
        }
        let content = BigRational::new(numerators, denominators);
        if content.is_one() || content.is_zero() {
            out.push(e.clone());
            continue;
        }
        out.push(scaled(c, terms, &content.recip()));
        total *= content;
        changed = true;
    }
    // A number times a single sum is multiplied out again.
    if !changed || out.len() < 2 && !total.is_one() {
        return None;
    }
    out.insert(0, number(c, &total));
    Some(c.mul_(out))
}

/// The factors of `u*asin(v)` for those of `-u*asin(-v)`, and the same for the
/// other odd functions.
fn without_two_signs(c: &Context, x: &Expr, factors: &[Expr]) -> Option<Vec<Expr>> {
    let number = factors
        .iter()
        .position(|e| rational(e).is_some_and(|r| r.is_negative()))?;
    let (at, odd) = factors
        .iter()
        .enumerate()
        .find_map(|(i, e)| match e.node() {
            Node::Func(
                g @ (Func::Asin | Func::Atan | Func::Asinh | Func::Atanh | Func::Acoth | Func::Erf),
                a,
            ) => Some((i, c.func_(*g, vec![without_sign(c, x, &a[0])?]))),
            _ => None,
        })?;
    let mut factors = factors.to_vec();
    factors[at] = odd;
    factors[number] = c.neg_(&factors[number]);
    Some(factors)
}

/// The factors with one power of `I` for several.
fn one_power_of_i(c: &Context, _x: &Expr, factors: &[Expr]) -> Option<Vec<Expr>> {
    let i = c.imaginary_unit();
    let exponent = |e: &Expr| match e.node() {
        Node::Pow([base, p]) if *base == i => rational(p),
        _ => (*e == i).then(BigRational::one),
    };
    let powers: Vec<BigRational> = factors.iter().filter_map(exponent).collect();
    if powers.len() < 2 {
        return None;
    }
    let (one, two) = (BigRational::one(), BigRational::from_integer(2.into()));
    let four = BigRational::from_integer(4.into());
    let sum: BigRational = powers.into_iter().sum();
    let mut left = &sum - (&sum / &four).floor() * four;
    let mut out: Vec<Expr> = factors
        .iter()
        .filter(|e| exponent(e).is_none())
        .cloned()
        .collect();
    if left >= two {
        left -= two;
        match out.iter().position(|e| rational(e).is_some()) {
            Some(at) => out[at] = c.neg_(&out[at]),
            None => out.insert(0, c.int(-1)),
        }
    }
    if left >= one {
        left -= one;
        out.push(i.clone());
    }
    if !left.is_zero() {
        out.push(c.pow_(&i, &number(c, &left)));
    }
    Some(out)
}

/// The factors with one power for two of the same base, where the sum of the
/// exponents is shorter.
fn one_power_of_a_base(c: &Context, _: &Expr, factors: &[Expr]) -> Option<Vec<Expr>> {
    let mut out: Vec<Expr> = factors.to_vec();
    let mut changed = false;
    let mut i = 0;
    while i < out.len() {
        let (base, n) = c.as_base_exp(&out[i]);
        let other = (i + 1..out.len()).find_map(|j| {
            let (other, m) = c.as_base_exp(&out[j]);
            if other != base || rational(&n).is_some() && rational(&m).is_some() {
                return None;
            }
            let sum = c.expand_(&c.add_(vec![n.clone(), m.clone()]));
            (size(&sum) < size(&n).max(size(&m))).then_some((j, sum))
        });
        match other {
            Some((j, sum)) => {
                out[i] = c.pow_(&base, &sum);
                out.remove(j);
                changed = true;
            }
            None => i += 1,
        }
    }
    changed.then_some(out)
}

/// The factors with the powers of parameters that divide every term of a sum
/// taken out of it: `(k*x + 1)*u/k**2` for `(x/k + 1/k**2)*u`.
fn without_powers(c: &Context, x: &Expr, factors: &[Expr]) -> Option<Vec<Expr>> {
    let power = |e: &Expr| -> Option<(Expr, i64)> {
        let (base, n) = match e.node() {
            Node::Pow([base, n]) => (base.clone(), n.as_number()?.as_integer()?.to_i64()?),
            _ => (e.clone(), 1),
        };
        (rational(&base).is_none() && !has(&base, x)).then_some((base, n))
    };
    let mut out = vec![];
    let mut taken = vec![];
    for e in factors {
        let Node::Add(terms) = e.node() else {
            out.push(e.clone());
            continue;
        };
        let powers: Vec<Vec<(Expr, i64)>> = terms
            .iter()
            .map(|t| factors_of(t).iter().filter_map(power).collect())
            .collect();
        let mut common: Vec<Expr> = vec![];
        for (base, n) in powers.iter().flatten() {
            if *n < 0
                && !common
                    .iter()
                    .any(|p| matches!(p.node(), Node::Pow([b, _]) if b == base))
            {
                let of = |t: &Vec<(Expr, i64)>| t.iter().find(|p| p.0 == *base).map_or(0, |p| p.1);
                let least = powers.iter().map(of).min().unwrap_or(0);
                common.push(c.pow_(base, &c.int(least)));
            }
        }
        if common.is_empty() {
            out.push(e.clone());
            continue;
        }
        let back = c.pow_(&c.mul_(common.clone()), &c.int(-1));
        let inside = terms.iter().map(|t| c.mul_(vec![t.clone(), back.clone()]));
        out.push(c.add_(inside.collect()));
        taken.extend(common);
    }
    if taken.is_empty() {
        return None;
    }
    out.extend(taken);
    Some(out)
}

/// `-u` where `u` has a factor `a - b*x` with a positive `b`.
fn without_sign(c: &Context, x: &Expr, u: &Expr) -> Option<Expr> {
    let mut factors = factors_of(u);
    let falling = |e: &Expr| match e.node() {
        Node::Add(terms) => {
            let mut with_x = terms.iter().filter(|t| has(t, x)).peekable();
            with_x.peek().is_some() && with_x.all(|t| coefficient(t).is_negative())
        }
        _ => false,
    };
    let at = factors.iter().position(falling)?;
    let Node::Add(terms) = factors[at].node() else {
        return None;
    };
    let turned = scaled(c, terms, &-BigRational::one());
    factors[at] = turned;
    Some(c.mul_(factors))
}

/// The sum with a fractional power that several of its terms have taken out.
fn common_radical(c: &Context, x: &Expr, terms: &[Expr]) -> Option<Expr> {
    let radical = |e: &Expr| match e.node() {
        Node::Pow([base, p]) => {
            matches!(base.node(), Node::Add(_))
                && has(base, x)
                && matches!(p.node(), Node::Number(Number::Rational(_)))
        }
        _ => false,
    };
    let all: Vec<Vec<Expr>> = terms.iter().map(factors_of).collect();
    let common = all
        .iter()
        .flatten()
        .find(|p| radical(p) && all.iter().filter(|t| t.contains(p)).count() > 1)?;
    let (with, mut rest): (Vec<&Vec<Expr>>, Vec<&Vec<Expr>>) =
        all.iter().partition(|t| t.contains(common));
    let inside = with
        .into_iter()
        .map(|t| c.mul_(t.iter().filter(|e| *e != common).cloned().collect()))
        .collect();
    let product = c.mul_(vec![c.add_(inside), common.clone()]);
    let mut out = vec![product];
    out.extend(rest.drain(..).map(|t| c.mul_(t.clone())));
    Some(c.add_(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shorter_form_has_the_same_derivative() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        for (long, short) in [
            ("-log(1 - sin(x)**2)/2", "-log(cos(x))"),
            ("log(tan(a*x)**2 + 1)", "-2*log(cos(a*x))"),
            ("sqrt(x)*(6*x + 4)/22", "sqrt(x)*(3*x + 2)/11"),
            (
                "-asin(sqrt(19)*(4 - 6*x)/38)",
                "asin(sqrt(19)*(3*x - 2)/19)",
            ),
            ("(-x/k - 1/k**2)*exp(-k*x)", "(-k*x - 1)*exp(-k*x)/k**2"),
            ("a*sinh(x)/cosh(x)", "a*tanh(x)"),
            ("-I*I**(3/2)*exp(x)", "sqrt(I)*exp(x)"),
            (
                "x*sqrt(x**2 + 1) + sqrt(x**2 + 1) + log(x)",
                "(x + 1)*sqrt(x**2 + 1) + log(x)",
            ),
        ] {
            assert_eq!(
                simplified(&c, &x, &parse(long)),
                Some(parse(short)),
                "{long}"
            );
        }
        for same in [
            "log(1 - 2*sin(x)**2)",
            "asin(x - 1)",
            "x*sqrt(x + 1) + sqrt(x + 2)",
        ] {
            assert_eq!(
                simplified(&c, &x, &parse(same)),
                Some(parse(same)),
                "{same}"
            );
        }
    }
}
