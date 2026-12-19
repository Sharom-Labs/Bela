//! Methods single function classes declare: `meijerg.integrand`,
//! `meijerg.get_period`, `DiracDelta.is_simple`, `LeviCivita.doit` and
//! `Piecewise.as_expr_set_pairs`.
#[allow(unused_imports)]
use bela_integrals::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;
use bela_special::prelude::HyperContext as _;
#[allow(unused_imports)]
use bela_special::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::value::Value;

/// `meijerg.integrand(self, s)`: the Mellin-Barnes integrand.
pub static MEIJERG_INTEGRAND: Op = Op::method(
    "meijerg.integrand",
    "sympy.functions.special.hyper.meijerg.integrand",
    "meijerg",
    &[pos("self", Ty::Basic), pos("s", Ty::Expr)],
    Ty::Expr,
    |ctx, a| {
        let (e, s) = (a.basic(ctx, 0)?, a.expr(ctx, 1)?);
        let c = ctx.core;
        Ok(Value::Expr(ctx.detached(|| c.meijerg_integrand(&e, &s))?))
    },
);

/// `meijerg.get_period(self)`: the period in `log(z)`, `oo` without one.
pub static MEIJERG_GET_PERIOD: Op = Op::method(
    "meijerg.get_period",
    "sympy.functions.special.hyper.meijerg.get_period",
    "meijerg",
    &[pos("self", Ty::Basic)],
    Ty::Expr,
    |ctx, a| {
        let e = a.basic(ctx, 0)?;
        // C dispatches on the name: another receiver lacks the method.
        if !matches!(
            e.node(),
            bela_core::Node::Func(bela_core::Func::Meijerg, _)
        ) {
            return Err(bela_core::Error::Attribute(format!(
                "'{}' object has no attribute 'get_period'",
                ctx.host.type_name(&a.value(0))
            ))
            .into());
        }
        Ok(Value::Expr(ctx.core.meijerg_get_period(&e)?))
    },
);

/// `DiracDelta.is_simple(self, x)`: whether the argument is linear in `x`.
pub static DIRACDELTA_IS_SIMPLE: Op = Op::method(
    "DiracDelta.is_simple",
    "sympy.functions.special.delta_functions.DiracDelta.is_simple",
    "DiracDelta",
    &[pos("self", Ty::Basic), pos("x", Ty::Expr)],
    Ty::Any,
    |ctx, a| {
        let (e, x) = (a.basic(ctx, 0)?, a.expr(ctx, 1)?);
        let c = ctx.core;
        Ok(Value::Bool(ctx.detached(|| c.delta_is_simple(&e, &x))?))
    },
);

/// `LeviCivita.doit(self, **hints)`: the symbol's value, a product of
/// index differences for symbolic indices (the hints are not read).
pub static LEVICIVITA_DOIT: Op = Op::method(
    "LeviCivita.doit",
    "sympy.functions.special.tensor_functions.LeviCivita.doit",
    "LeviCivita",
    &[pos("self", Ty::Basic), varkw("hints")],
    Ty::Expr,
    |ctx, a| {
        let e = a.basic(ctx, 0)?;
        let c = ctx.core;
        Ok(Value::Expr(ctx.detached(|| c.levicivita_doit(&e))?))
    },
);

/// `Piecewise.as_expr_set_pairs(self, domain=None)`: each expression with
/// the set, within `domain` (the reals), where it is the value.
pub static PIECEWISE_AS_EXPR_SET_PAIRS: Op = Op::method(
    "Piecewise.as_expr_set_pairs",
    "sympy.functions.elementary.piecewise.Piecewise.as_expr_set_pairs",
    "Piecewise",
    &[pos("self", Ty::Basic), opt("domain", Ty::Any, Lit::None)],
    Ty::Any,
    as_expr_set_pairs,
);

fn as_expr_set_pairs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pw = a.basic(ctx, 0)?;
    let domain = match a.value(1) {
        v if v.is_none() => None,
        v => Some(ctx.sympify_expr(&v)?),
    };
    let c = ctx.core;
    let pairs = ctx.detached(|| c.piecewise_as_expr_set_pairs(&pw, domain.as_ref()))?;
    Ok(Value::List(
        pairs
            .into_iter()
            .map(|(e, s)| Value::Tuple(vec![Value::Expr(e), Value::Expr(s)]))
            .collect(),
    ))
}
