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
}
