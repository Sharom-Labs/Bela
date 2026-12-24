//! Rubi's structural InverseFunctionFreeQ predicate, from its MIT utility.
//! This is a head/argument test, not an analytic or branch-sign assumption.
use bela_core::{Compound, Expr, Func, Node};

use crate::{Fail, eval::free_of};

pub(crate) fn inverse_function_free(u: &Expr, x: &Expr) -> Result<bool, Fail> {
    fn visit(u: &Expr, x: &Expr, depth: usize, work: &mut usize) -> Result<bool, Fail> {
        *work += 1;
        if depth > 64 || *work > 4096 {
            return Err(Fail::Unsupported(
                "InverseFunctionFreeQ traversal budget".into(),
            ));
        }
        if free_of(u, x) {
            return Ok(true);
        }
        let blocked = match u.node() {
            Node::Func(f, a) => match f {
                Func::Log | Func::Polylog | Func::Appellf1 => true,
                Func::Asin | Func::Acos | Func::Atan | Func::Acot | Func::Asec | Func::Acsc => {
                    a.len() <= 1
                }
                Func::Asinh
                | Func::Acosh
                | Func::Atanh
                | Func::Acoth
                | Func::Asech
                | Func::Acsch => true,
                // Only the 2F1 head, not general HypergeometricPFQ, appears
                // in the upstream predicate's explicit head list.
                Func::Hyper => {
                    a.len() == 3
                        && matches!(a[0].node(), Node::Compound(Compound::Tuple | Compound::TupleArg, p) if p.len() == 2)
                        && matches!(a[1].node(), Node::Compound(Compound::Tuple | Compound::TupleArg, q) if q.len() == 1)
                }
                _ => false,
            },
            Node::Apply(head, _) => matches!(
                head.name(),
                "Mods"
                    | "D"
                    | "Integrate"
                    | "Sum"
                    | "Product"
                    | "Int"
                    | "Unintegrable"
                    | "CannotIntegrate"
                    | "Dif"
                    | "Subst"
            ),
            Node::Compound(Compound::Tuple | Compound::TupleArg, _) => false,
            // Do not guess how unadapted structural/calculus classes map
            // to Wolfram heads. An unsupported guard declines the rule.
            Node::Compound(_, _) | Node::Opaque(_, _) => {
                return Err(Fail::Unsupported(
                    "InverseFunctionFreeQ structural head".into(),
                ));
            }
            _ => false,
        };
        if blocked {
            return Ok(false);
        }
        for arg in u.args() {
            if !visit(arg, x, depth + 1, work)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    visit(u, x, 0, &mut 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bela_core::Context;
    use bela_parsing::sympy::parse_expr;

    #[test]
    fn inverse_function_guard_respects_variable_dependence_and_arity() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        for (source, expected) in [
            ("x**2+sin(x)", true),
            ("log(a)*x", true),
            ("log(x)", false),
            ("sin(log(x))", false),
            ("asin(x)", false),
            ("asinh(x)", false),
            ("atan2(x,y)", true),
            ("polylog(2,x)", false),
            ("polylog(2,a)*x", true),
            ("f(log(x))", false),
            // These are not in the upstream inverse-head list.
            ("li(x)", true),
            ("erf(x)", true),
        ] {
            let u = parse_expr(&c, source).unwrap();
            assert_eq!(
                inverse_function_free(&u, &x).unwrap(),
                expected,
                "{source}: {u}"
            );
        }
    }

    #[test]
    fn only_hypergeometric_2f1_is_an_excluded_hypergeometric_head() {
        bela_engine::install_all();
        let c = Context::new();
        let x = c.symbol("x");
        let p = c.tuple(&[c.symbol("a"), c.symbol("b")]).unwrap();
        let q = c.tuple(&[c.symbol("c")]).unwrap();
        let f = c
            .func(Func::Hyper, &[p.clone(), q.clone(), x.clone()])
            .unwrap();
        assert!(!inverse_function_free(&f, &x).unwrap());
        let p = c
            .tuple(&[c.symbol("a"), c.symbol("b"), c.symbol("d")])
            .unwrap();
        let f = c.func(Func::Hyper, &[p, q, x.clone()]).unwrap();
        assert!(inverse_function_free(&f, &x).unwrap());
        let f = c.func(Func::Atan2, &[x.clone(), c.symbol("y")]).unwrap();
        assert!(inverse_function_free(&f, &x).unwrap());
    }
}
