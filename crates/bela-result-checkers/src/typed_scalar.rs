//! Bounded scalar obligations derived directly from arithmetic and syntax.
use crate::{Verdict, check_exact_simplify, local, poly_cert::polynomial};
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::{Context, Expr, Node};

#[derive(Clone, Copy)]
pub enum ScalarObligation {
    Lcm,
    Discriminant,
    CountOps,
    Replace,
    ExactRational,
    Collect,
    OrdinaryPolynomial,
    Separate,
}

fn integer(e: &Expr) -> Option<i64> {
    e.as_number()?.as_integer()?.to_i64()
}
fn arithmetic(e: &Expr, fuel: &mut usize, depth: u8) -> Option<()> {
    *fuel = fuel.checked_sub(1)?;
    if depth > 16 {
        return None;
    }
    match e.node() {
        Node::Number(_) => {
            local::rational(e)?;
        }
        Node::Symbol(_) if bela_core::assume::commutes(e) => (),
        Node::Add(_) | Node::Mul(_) => (),
        Node::Pow([_, n]) if (1..=12).contains(&integer(n)?) => (),
        _ => return None,
    }
    for child in e.args() {
        arithmetic(child, fuel, depth + 1)?;
    }
    Some(())
}
fn count(e: &Expr) -> Option<usize> {
    Some(match e.node() {
        Node::Number(_) if integer(e)? >= 0 => 0,
        Node::Symbol(_) => 0,
        Node::Pow([b, n]) if integer(n)? >= 2 => 1 + count(b)?,
        Node::Add(a) | Node::Mul(a) => a
            .iter()
            .try_fold(a.len().checked_sub(1)?, |k, e| Some(k + count(e)?))?,
        _ => return None,
    })
}
fn replace(ctx: &Context, e: &Expr, old: &Expr, new: &Expr) -> Option<Expr> {
    if e == old {
        return Some(new.clone());
    }
    let result = match e.node() {
        Node::Add(args) | Node::Mul(args) => {
            let parts: Vec<_> = args
                .iter()
                .map(|e| replace(ctx, e, old, new))
                .collect::<Option<_>>()?;
            if matches!(e.node(), Node::Add(_)) {
                ctx.add(parts).ok()
            } else {
                ctx.mul(parts).ok()
            }
        }
        Node::Pow([b, n]) => {
            let exp = replace(ctx, n, old, new)?;
            if !(1..=12).contains(&integer(&exp)?) {
                return None;
            }
            ctx.pow(&replace(ctx, b, old, new)?, &exp).ok()
        }
        _ => Some(e.clone()),
    }?;
    if result.as_number().is_some() {
        local::rational(&result)?;
    }
    Some(result)
}
fn contains(e: &Expr, x: &Expr) -> bool {
    e == x || e.args().iter().any(|e| contains(e, x))
}
fn collected(e: &Expr, x: &Expr) -> bool {
    fn degree(f: &Expr, x: &Expr) -> Option<i64> {
        if f == x {
            Some(1)
        } else if let Node::Pow([b, n]) = f.node()
            && b == x
        {
            integer(n)
        } else if !contains(f, x) {
            Some(0)
        } else {
            None
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    let terms = match e.node() {
        Node::Add(a) => &**a,
        _ => std::slice::from_ref(e),
    };
    terms.iter().all(|term| {
        let factors = match term.node() {
            Node::Mul(a) => &**a,
            _ => std::slice::from_ref(term),
        };
        let Some(ds) = factors
            .iter()
            .map(|f| degree(f, x))
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        ds.iter().filter(|&&d| d > 0).count() <= 1 && seen.insert(ds.iter().sum::<i64>())
    })
}

// Sufficient witness for the separable polynomial case: each factor is
// univariate, and no variable is split between multiple outer factors.
fn separated(e: &Expr) -> bool {
    fn symbols<'a>(e: &'a Expr, acc: &mut Vec<&'a Expr>) {
        if matches!(e.node(), Node::Symbol(_)) && !acc.contains(&e) {
            acc.push(e);
        }
        for child in e.args() {
            symbols(child, acc);
        }
    }
    let factors = match e.node() {
        Node::Mul(f) => &**f,
        _ => std::slice::from_ref(e),
    };
    let mut seen = Vec::new();
    for f in factors {
        let mut names = Vec::new();
        symbols(f, &mut names);
        if names.len() > 1 || names.iter().any(|x| seen.contains(x)) {
            return false;
        }
        seen.extend(names);
    }
    true
}

pub fn check_scalar_obligation(
    ctx: &Context,
    mode: ScalarObligation,
    args: &[&Expr],
    out: &Expr,
) -> Verdict {
    use ScalarObligation::*;
    let verify = || {
        if !ctx.owns(out) || args.iter().any(|e| !ctx.owns(e)) {
            return None;
        }
        let mut fuel = 512;
        for e in args.iter().copied().chain([out]) {
            arithmetic(e, &mut fuel, 0)?;
        }
        Some(match (mode, args) {
            (Lcm, [a, b]) => {
                let (a, b) = (integer(a)?.unsigned_abs(), integer(b)?.unsigned_abs());
                if a > 256 || b > 256 {
                    return None;
                }
                let l = if a == 0 || b == 0 {
                    0
                } else {
                    (a..=a * b).step_by(a as usize).find(|n| n % b == 0)?
                };
                integer(out)? == l as i64
            }
            (Discriminant, [f, x]) => {
                let p = polynomial(f, x)?;
                let d = match p.as_slice() {
                    [_, a] if !a.is_zero() => Q::one(),
                    [c, b, a] if !a.is_zero() => b * b - Q::from_integer(4.into()) * a * c,
                    _ => return None,
                };
                local::rational(out)? == d
            }
            (CountOps, [e]) => integer(out)? == count(e)? as i64,
            (Replace, [e, old, new]) => {
                // Bound the replacement as an atom; no exponent towers or
                // expression duplication during the independent reconstruction.
                if !matches!(new.node(), Node::Number(_) | Node::Symbol(_)) {
                    return None;
                }
                replace(ctx, e, old, new)? == *out
            }
            (ExactRational, [e]) => local::rational(e)? == local::rational(out)?,
            (Separate, [e]) => separated(out) && check_exact_simplify(e, out),
            (OrdinaryPolynomial, [e]) => check_exact_simplify(e, out),
            (Collect, [e, x]) if matches!(x.node(), Node::Symbol(_)) => {
                collected(out, x) && check_exact_simplify(e, out)
            }
            _ => return None,
        })
    };
    let method = match mode {
        Lcm => "exact least common positive multiple enumeration (or zero input)",
        Discriminant => "exact linear or quadratic discriminant formula over QQ",
        CountOps => "independent count of admitted arithmetic tree operators",
        Replace => "one structural replacement by independent arithmetic reconstruction",
        ExactRational => "exact rational input value preserved",
        Collect => "exact polynomial identity and distinct collected symbol powers",
        Separate => "exact polynomial identity and disjoint univariate factors",
        OrdinaryPolynomial => "exact identity on ordinary polynomial expressions",
    };
    if verify() == Some(true) {
        Verdict::ProvenByExactCheck { method }
    } else {
        Verdict::Unknown {
            reason: "scalar obligation not established",
        }
    }
}

#[cfg(test)]
#[path = "typed_scalar/tests.rs"]
mod tests;
