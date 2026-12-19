//! Gaussian quadrature over the engine's reusable native rules.
use crate::Value;
use crate::op::{Op, Ty, pos};
#[allow(unused_imports)]
use bela_integrals::prelude::*;

fn output((nodes, weights): bela_integrals::quadrature::Rule) -> Value {
    Value::Tuple(vec![
        Value::List(nodes.into_iter().map(Value::Expr).collect()),
        Value::List(weights.into_iter().map(Value::Expr).collect()),
    ])
}
macro_rules! simple {
    ($id:ident, $name:literal, $method:ident) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.integrals.quadrature.", $name),
            &[pos("n", Ty::Any), pos("n_digits", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let n = a.int(ctx, 0)?;
                let digits = a.int(ctx, 1)?;
                Ok(output(ctx.detached(|| ctx.core.$method(n, digits))?))
            },
        );
    };
}
simple!(GAUSS_LEGENDRE, "gauss_legendre", gauss_legendre);
simple!(GAUSS_LAGUERRE, "gauss_laguerre", gauss_laguerre);
simple!(GAUSS_HERMITE, "gauss_hermite", gauss_hermite);
simple!(GAUSS_CHEBYSHEV_T, "gauss_chebyshev_t", gauss_chebyshev_t);
simple!(GAUSS_CHEBYSHEV_U, "gauss_chebyshev_u", gauss_chebyshev_u);

pub static GAUSS_GEN_LAGUERRE: Op = Op::function(
    "gauss_gen_laguerre",
    "sympy.integrals.quadrature.gauss_gen_laguerre",
    &[
        pos("n", Ty::Any),
        pos("alpha", Ty::Any),
        pos("n_digits", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let n = a.int(ctx, 0)?;
        let alpha = ctx.sympify_expr(&a.value(1))?;
        let digits = a.int(ctx, 2)?;
        Ok(output(ctx.detached(|| {
            ctx.core.gauss_gen_laguerre(n, &alpha, digits)
        })?))
    },
);
pub static GAUSS_JACOBI: Op = Op::function(
    "gauss_jacobi",
    "sympy.integrals.quadrature.gauss_jacobi",
    &[
        pos("n", Ty::Any),
        pos("alpha", Ty::Any),
        pos("beta", Ty::Any),
        pos("n_digits", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let n = a.int(ctx, 0)?;
        let alpha = ctx.sympify_expr(&a.value(1))?;
        let beta = ctx.sympify_expr(&a.value(2))?;
        let digits = a.int(ctx, 3)?;
        Ok(output(ctx.detached(|| {
            ctx.core.gauss_jacobi(n, &alpha, &beta, digits)
        })?))
    },
);
pub static GAUSS_LOBATTO: Op = Op::function(
    "gauss_lobatto",
    "sympy.integrals.quadrature.gauss_lobatto",
    &[pos("n", Ty::Any), pos("n_digits", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = a.int(ctx, 0)?;
        let digits = a.int(ctx, 1)?;
        let ((nodes, weights), end) = ctx.detached(|| ctx.core.gauss_lobatto(n, digits))?;
        let mut xs = vec![Value::Int((-1).into())];
        xs.extend(nodes.into_iter().map(Value::Expr));
        xs.push(Value::Int(1.into()));
        let mut ws = vec![Value::Expr(end.clone())];
        ws.extend(weights.into_iter().map(Value::Expr));
        ws.push(Value::Expr(end));
        Ok(Value::Tuple(vec![Value::List(xs), Value::List(ws)]))
    },
);
