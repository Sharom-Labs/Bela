//! Additional concrete-operation wrappers over engine algorithms.
use super::polys::{options::Options, polify::parallel_poly_from_expr};
use crate::{
    Value,
    op::{Lit, Op, Ty, opt, pos},
};
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
use bela_polytools::prelude::GosperContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
pub static GOSPER_NORMAL: Op = Op::function(
    "gosper_normal",
    "sympy.concrete.gosper.gosper_normal",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        pos("n", Ty::Any),
        opt("polys", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| {
        for v in [a.value(0), a.value(1)] {
            let boolean = match &v {
                Value::Bool(b) => Some(*b),
                Value::Expr(e) => match e.node() {
                    bela_core::Node::Special(bela_core::Special::True) => Some(true),
                    bela_core::Node::Special(bela_core::Special::False) => Some(false),
                    _ => None,
                },
                _ => None,
            };
            if let Some(b) = boolean {
                return Err(bela_core::Error::Attribute(format!(
                    "'Boolean{}' object has no attribute 'as_base_exp'",
                    if b { "True" } else { "False" }
                ))
                .into());
            }
        }
        let n = c.sympify_expr(&a.value(2))?;
        let mut options = Options::build(
            c,
            &[Value::Expr(n.clone())],
            &[
                ("field".into(), Value::Bool(true)),
                ("extension".into(), Value::Bool(true)),
            ],
        )?;
        let pair = parallel_poly_from_expr(c, &[a.value(0), a.value(1)], &mut options)?;
        let mut pair = match pair {
            Ok(ps) => ps,
            Err(f) => {
                let shown =
                    f.0.iter()
                        .map(|v| c.host.to_str(v))
                        .collect::<crate::error::Result<Vec<_>>>()?;
                return Err(bela_core::Error::Polynomial(format!(
                    "PolificationFailed: Cannot construct polynomials from {}",
                    shown.join(", ")
                ))
                .into());
            }
        };
        let (q, _) = pair.pop().expect("two polynomials");
        let (p, _) = pair.pop().expect("two polynomials");
        let (p, q, r) = c.detached(|| c.core.gosper_normal_polys(p, q, &n))?;
        let polys = a.truthy(c, 3)?;
        Ok(Value::Tuple(
            [p, q, r]
                .into_iter()
                .map(|p| {
                    if polys {
                        Value::poly(p, false)
                    } else {
                        Value::Expr(c.core.poly_as_expr(&p))
                    }
                })
                .collect(),
        ))
    },
);
