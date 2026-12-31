//! Reciprocals of circular and hyperbolic functions under their own names.
//!
//! The rules are stated for `csc(z)**2`, not `1/sin(z)**2`, because in the
//! language they were written in the second one can't exist.
use bela_core::{Context, Expr, Func, Node};

use crate::Fail;
use crate::eval::{free_of, int_of};
use crate::trig::{contains_inert, inert};

/// Whether a circular or hyperbolic function, active or inert, of an
/// argument with `x` is anywhere in `u`.
fn has_function(u: &Expr, x: &Expr) -> bool {
    !free_of(u, x)
        && (contains_inert(u)
            || matches!(u.node(), Node::Func(f, _) if crate::trig_field::is_field_function(*f))
            || u.args().iter().any(|a| has_function(a, x)))
}

/// `1/u` as one function, if `u` is a function with a named reciprocal.
fn reciprocal(c: &Context, u: &Expr) -> Result<Option<Expr>, Fail> {
    match u.node() {
        Node::Apply(head, args) if args.len() == 1 => {
            let name = match head.name() {
                "Rubi`sin" => "Rubi`csc",
                "Rubi`cos" => "Rubi`sec",
                "Rubi`tan" => "Rubi`cot",
                "Rubi`cot" => "Rubi`tan",
                "Rubi`sec" => "Rubi`cos",
                "Rubi`csc" => "Rubi`sin",
                _ => return Ok(None),
            };
            inert(c, name, &args[0]).map(Some)
        }
        Node::Func(f, args) => {
            let f = match f {
                Func::Sin => Func::Csc,
                Func::Cos => Func::Sec,
                Func::Tan => Func::Cot,
                Func::Cot => Func::Tan,
                Func::Sec => Func::Cos,
                Func::Csc => Func::Sin,
                Func::Sinh => Func::Csch,
                Func::Cosh => Func::Sech,
                Func::Tanh => Func::Coth,
                Func::Coth => Func::Tanh,
                Func::Sech => Func::Cosh,
                Func::Csch => Func::Sinh,
                _ => return Ok(None),
            };
            c.func(f, args).map(Some).map_err(Fail::Engine)
        }
        _ => Ok(None),
    }
}

/// `u` with `f(z)**-n`, `n` a positive integer, written as the reciprocal
/// function to the power `n`, wherever it is the only function in its
/// product. Beside other functions the form is up to the rules for the
/// product.
pub(crate) fn named(c: &Context, u: &Expr, x: &Expr) -> Result<Expr, Fail> {
    if !has_function(u, x) || matches!(u.node(), Node::Func(..) | Node::Apply(..)) {
        return Ok(u.clone());
    }
    let factors = match u.node() {
        Node::Mul(factors) => factors.as_ref(),
        _ => std::slice::from_ref(u),
    };
    let alone = factors.iter().filter(|f| has_function(f, x)).count() == 1;
    let mut changed = false;
    let mut out = Vec::with_capacity(factors.len());
    for factor in factors {
        let new = match factor.node() {
            Node::Pow([base, exponent]) => match int_of(exponent) {
                Some(n) if alone && n < 0.into() && reciprocal(c, base)?.is_some() => {
                    let base = reciprocal(c, base)?.unwrap_or_else(|| base.clone());
                    c.pow(&base, &c.integer(bela_core::Integer::from(-n)))
                        .map_err(Fail::Engine)?
                }
                _ if free_of(exponent, x) => {
                    let new = named(c, base, x)?;
                    if new == *base {
                        factor.clone()
                    } else {
                        c.pow(&new, exponent).map_err(Fail::Engine)?
                    }
                }
                _ => factor.clone(),
            },
            Node::Add(terms) => {
                let new = terms
                    .iter()
                    .map(|term| named(c, term, x))
                    .collect::<Result<Vec<_>, _>>()?;
                if new.as_slice() == terms.as_ref() {
                    factor.clone()
                } else {
                    c.add(new).map_err(Fail::Engine)?
                }
            }
            _ => factor.clone(),
        };
        changed |= new != *factor;
        out.push(new);
    }
    if changed {
        c.mul(out).map_err(Fail::Engine)
    } else {
        Ok(u.clone())
    }
}

/// The powers `[m, n]` of `sin(z)^m*cos(z)^n` that a function stands for.
type Functions = [(Func, [i64; 2]); 6];
const CIRCULAR: Functions = [
    (Func::Sin, [1, 0]),
    (Func::Cos, [0, 1]),
    (Func::Tan, [1, -1]),
    (Func::Cot, [-1, 1]),
    (Func::Sec, [0, -1]),
    (Func::Csc, [-1, 0]),
];
const HYPERBOLIC: Functions = [
    (Func::Sinh, [1, 0]),
    (Func::Cosh, [0, 1]),
    (Func::Tanh, [1, -1]),
    (Func::Coth, [-1, 1]),
    (Func::Sech, [0, -1]),
    (Func::Csch, [-1, 0]),
];
/// Larger powers are left as they are.
const LARGEST: i64 = 1_000;

/// A product of integer powers of circular or hyperbolic functions of one
/// argument and of something else with `x`, with those functions as the rules
/// for such products expect them: `x*sin(z)` for `x*cos(z)/cot(z)`, and
/// `x*sec(z)*tan(z)` for `x*sin(z)/cos(z)**2`. The language of the rules never
/// has the other forms. `None` where nothing changes.
pub(crate) fn beside_others(c: &Context, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    let Node::Mul(factors) = u.node() else {
        return Ok(None);
    };
    let mut found: Option<(&Functions, &Expr)> = None;
    let mut powers = [0i64; 2];
    let (mut others, mut functions, mut with_x) = (vec![], 0, false);
    for factor in factors {
        let (base, n) = match factor.node() {
            Node::Pow([base, n]) => (base, int_of(n).and_then(|n| i64::try_from(&n).ok())),
            _ => (factor, Some(1)),
        };
        let kind = match base.node() {
            Node::Func(f, z) if !free_of(base, x) => [&CIRCULAR, &HYPERBOLIC]
                .into_iter()
                .find_map(|kind| Some((kind, kind.iter().find(|(g, _)| g == f)?.1, &z[0]))),
            _ => None,
        };
        let Some((kind, [p, q], z)) = kind else {
            if has_function(factor, x) {
                return Ok(None);
            }
            with_x |= !free_of(factor, x);
            others.push(factor.clone());
            continue;
        };
        let Some(n) = n.filter(|n| n.abs() <= LARGEST) else {
            return Ok(None);
        };
        if found.is_some_and(|known| !std::ptr::eq(known.0, kind) || known.1 != z) {
            return Ok(None);
        }
        found = Some((kind, z));
        functions += 1;
        powers = [powers[0] + p * n, powers[1] + q * n];
    }
    let Some((kind, z)) = found.filter(|_| functions > 1 && with_x) else {
        return Ok(None);
    };
    let [m, n] = powers;
    // As many quotients as there are, and what is left of one of the two.
    let k = if m.signum() * n.signum() < 0 {
        m.abs().min(n.abs())
    } else {
        0
    };
    let (m, n, tangents) = (m - k * m.signum(), n - k * n.signum(), k * m.signum());
    for (power, up, down) in [(m, 0, 5), (n, 1, 4), (tangents, 2, 3)] {
        if power != 0 {
            let f = kind[if power > 0 { up } else { down }].0;
            let f = c.func(f, std::slice::from_ref(z)).map_err(Fail::Engine)?;
            others.push(c.pow(&f, &c.integer(power.abs())).map_err(Fail::Engine)?);
        }
    }
    let new = c.mul(others).map_err(Fail::Engine)?;
    Ok((new != *u).then_some(new))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reciprocals_get_their_names_only_when_alone() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        for (u, form) in [
            ("x/sin(a + b*x)", "x*csc(a + b*x)"),
            ("(a - b/sin(x)**2)**(1/2)", "(a - b*csc(x)**2)**(1/2)"),
            ("x/(a + b/cosh(x))**2", "x/(a + b*sech(x))**2"),
            ("cos(x)/sin(x)**2", "cos(x)/sin(x)**2"),
            ("sin(x)**(-1/2)", "sin(x)**(-1/2)"),
            ("x/sin(a)", "x/sin(a)"),
        ] {
            assert_eq!(named(&c, &parse(u), &x).unwrap(), parse(form), "{u}");
        }
    }

    #[test]
    fn products_with_something_else_have_the_forms_of_the_rules() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        for (u, form) in [
            ("x*cos(a + b*x)/cot(a + b*x)", Some("x*sin(a + b*x)")),
            ("x*sin(x)/cos(x)**2", Some("x*sec(x)*tan(x)")),
            ("x*cosh(x)/sinh(x)**3", Some("x*coth(x)*csch(x)**2")),
            ("x*cot(x)*sec(x)", Some("x*csc(x)")),
            ("x*sin(x)*csc(x)**2", Some("x*csc(x)")),
            // The usual form, functions alone, or of two arguments.
            ("x*cos(x)*cot(x)", None),
            ("cos(x)/cot(x)", None),
            ("x*cos(x)/cot(2*x)", None),
            ("x*sqrt(cos(x))/cot(x)", None),
        ] {
            let found = beside_others(&c, &parse(u), &x).unwrap();
            assert_eq!(found, form.map(parse), "{u}");
        }
    }
}
