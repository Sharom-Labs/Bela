//! Formal-series entry policies over the engine's class-preserving records.
use bela_series::prelude::FormalOpsContext as _;
use bela_series::prelude::FormalFiniteContext as _;
use bela_series::prelude::FormalContext as _;
use bela_series::prelude::FormalTermsContext as _;
#[allow(unused_imports)]
use bela_series::prelude::*;
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Value};
use bela_core::{Error, Expr};
fn expr(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<Expr> {
    ctx.sympify_expr(&a.value(i))
}
fn compute(ctx: &Ctx<'_>, a: &Args, parts: bool) -> Result<Value> {
    let f = expr(ctx, a, 0)?;
    let x = if a.value(1).is_none() {
        None
    } else {
        Some(expr(ctx, a, 1)?)
    };
    // SymPy's `sympify(None)` is None, which `_compute_fps` then treats as
    // a falsy point: the expansion about 0.
    let x0 = if parts && a.value(2).is_none() {
        ctx.core.zero()
    } else {
        expr(ctx, a, 2)?
    };
    let direction = a.value(3);
    let dir = match ctx.string_value(&direction).as_deref() {
        Some("+") => ctx.core.one(),
        Some("-") => ctx.core.integer(-1),
        // `dir not in [S.One, -S.One]` holds for any other string and None.
        Some(_) => return Err(Error::InvalidArgument("Dir must be '+' or '-'".into()).into()),
        None if direction.is_none() => {
            return Err(Error::InvalidArgument("Dir must be '+' or '-'".into()).into());
        }
        None => expr(ctx, a, 3)?,
    };
    let hyper = a.truthy(ctx, 4)?;
    let order = usize::try_from(a.int(ctx, 5)?)
        .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?;
    let rational = a.truthy(ctx, 6)?;
    let full = a.truthy(ctx, 7)?;
    ctx.detached(|| -> Result<Value> {
        if !parts {
            return Ok(Value::Expr(ctx.core.fps(
                &f,
                x.as_ref(),
                &x0,
                &dir,
                hyper,
                order,
                rational,
                full,
            )?));
        }
        let d = if dir.is_one() {
            1
        } else if dir == ctx.core.integer(-1) {
            -1
        } else {
            return Err(Error::InvalidArgument("Dir must be '+' or '-'".into()).into());
        };
        let x = x.ok_or_else(|| {
            Error::Attribute("'NoneType' object has no attribute 'is_Symbol'".into())
        })?;
        Ok(ctx
            .core
            .compute_fps(&f, &x, &x0, d, hyper, order, rational, full)?
            .map_or(Value::None, |(a, b, c)| {
                Value::Tuple(vec![Value::Expr(a), Value::Expr(b), Value::Expr(c)])
            }))
    })
}
macro_rules! compute_shape {
    ($id:ident, $name:literal, $parts:literal, $x:expr) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.series.formal.", $name),
            &[
                pos("f", Ty::Any),
                $x,
                opt("x0", Ty::Any, Lit::Int(0)),
                opt("dir", Ty::Any, Lit::Int(1)),
                opt("hyper", Ty::Any, Lit::Bool(true)),
                opt("order", Ty::Any, Lit::Int(4)),
                opt("rational", Ty::Any, Lit::Bool(true)),
                opt("full", Ty::Any, Lit::Bool(false)),
            ],
            Ty::Any,
            |ctx, a| compute(ctx, a, $parts),
        );
    };
}
compute_shape!(FPS, "fps", false, opt("x", Ty::Any, Lit::None));
compute_shape!(COMPUTE_FPS, "compute_fps", true, pos("x", Ty::Any));
pub static COEFF_EVAL: Op = Op::method(
    "Coeff.eval",
    "sympy.series.formal.Coeff.eval",
    "Coeff",
    &[
        pos("cls", Ty::Any),
        pos("p", Ty::Any),
        pos("x", Ty::Any),
        pos("n", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        Ok(ctx
            .core
            .fps_coeff_eval(&expr(ctx, a, 1)?, &expr(ctx, a, 2)?, &expr(ctx, a, 3)?)?
            .map_or(Value::None, Value::Expr))
    },
)
.classmethod();

fn terms(ctx: &Ctx<'_>, e: Expr) -> Value {
    let c = ctx.core.clone();
    let mut i = 0_i64;
    Value::Iter(std::sync::Arc::new(std::sync::Mutex::new(Box::new(
        move || {
            let term = c.fps_term(&e, &c.integer(i))?;
            i = i
                .checked_add(1)
                .ok_or_else(|| Error::Overflow("series index overflow".into()))?;
            Ok(Some(Value::Expr(term)))
        },
    ))))
}
fn truncate(ctx: &Ctx<'_>, a: &Args, finite: bool) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    if !finite && a.value(1).is_none() {
        return Ok(terms(ctx, e));
    }
    let n = a.int(ctx, 1)?;
    Ok(Value::Expr(ctx.detached(|| ctx.core.fps_truncate(&e, n))?))
}
macro_rules! truncation_shape {
    ($id:ident, $class:literal, $finite:literal) => {
        pub static $id: Op = Op::method(
            concat!($class, ".truncate"),
            concat!("sympy.series.formal.", $class, ".truncate"),
            $class,
            &[pos("self", Ty::Any), opt("n", Ty::Any, Lit::Int(6))],
            Ty::Any,
            |ctx, a| truncate(ctx, a, $finite),
        );
    };
}
truncation_shape!(FORMAL_TRUNCATE, "FormalPowerSeries", false);
truncation_shape!(FINITE_TRUNCATE, "FiniteFormalPowerSeries", true);
macro_rules! polynomial_shape {
    ($id:ident, $class:literal, $n:expr) => {
        pub static $id: Op = Op::method(
            concat!($class, ".polynomial"),
            concat!("sympy.series.formal.", $class, ".polynomial"),
            $class,
            &[pos("self", Ty::Any), $n],
            Ty::Any,
            |ctx, a| {
                let e = expr(ctx, a, 0)?;
                let n = a.int(ctx, 1)?;
                Ok(Value::Expr(
                    ctx.detached(|| ctx.core.fps_polynomial(&e, n))?,
                ))
            },
        );
    };
}
polynomial_shape!(
    FORMAL_POLYNOMIAL,
    "FormalPowerSeries",
    opt("n", Ty::Any, Lit::Int(6))
);
polynomial_shape!(
    FINITE_POLYNOMIAL,
    "FiniteFormalPowerSeries",
    pos("n", Ty::Any)
);
pub static FORMAL_ZERO_COEFF: Op = Op::method(
    "FormalPowerSeries.zero_coeff",
    "sympy.series.formal.FormalPowerSeries.zero_coeff",
    "FormalPowerSeries",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        Ok(Value::Expr(
            ctx.core
                .fps_eval_term(&expr(ctx, a, 0)?, &ctx.core.zero())?,
        ))
    },
);
pub static FORMAL_COEFF_BELL: Op = Op::method(
    "FormalPowerSeries.coeff_bell",
    "sympy.series.formal.FormalPowerSeries.coeff_bell",
    "FormalPowerSeries",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let e = expr(ctx, a, 0)?;
        let n = a.int(ctx, 1)?;
        Ok(Value::Expr(
            ctx.detached(|| ctx.core.fps_coeff_bell(&e, n))?,
        ))
    },
);
macro_rules! pair_shape {
    ($id:ident, $name:literal, $method:ident) => {
        pub static $id: Op = Op::method(
            concat!("FormalPowerSeries.", $name),
            concat!("sympy.series.formal.FormalPowerSeries.", $name),
            "FormalPowerSeries",
            &[
                pos("self", Ty::Any),
                pos("other", Ty::Any),
                opt("x", Ty::Any, Lit::None),
                opt("n", Ty::Any, Lit::Int(6)),
            ],
            Ty::Any,
            |ctx, a| {
                let e = expr(ctx, a, 0)?;
                if a.value(3).is_none() {
                    return Ok(terms(ctx, e));
                }
                let other = expr(ctx, a, 1)?;
                Ok(Value::Expr(ctx.detached(|| ctx.core.$method(&e, &other))?))
            },
        );
    };
}
pair_shape!(FORMAL_PRODUCT, "product", fps_product);
pair_shape!(FORMAL_COMPOSE, "compose", fps_compose);
pub static FORMAL_INVERSE: Op = Op::method(
    "FormalPowerSeries.inverse",
    "sympy.series.formal.FormalPowerSeries.inverse",
    "FormalPowerSeries",
    &[
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::None),
        opt("n", Ty::Any, Lit::Int(6)),
    ],
    Ty::Any,
    |ctx, a| {
        let e = expr(ctx, a, 0)?;
        if a.value(2).is_none() {
            return Ok(terms(ctx, e));
        }
        Ok(Value::Expr(ctx.detached(|| ctx.core.fps_inverse(&e))?))
    },
);
pub static FORMAL_INTEGRATE: Op = Op::method(
    "FormalPowerSeries.integrate",
    "sympy.series.formal.FormalPowerSeries.integrate",
    "FormalPowerSeries",
    &[
        pos("self", Ty::Any),
        opt("x", Ty::Any, Lit::None),
        crate::op::varkw("kwargs"),
    ],
    Ty::Any,
    |ctx, a| {
        let e = expr(ctx, a, 0)?;
        let value = a.value(1);
        let x = if value.is_none() {
            None
        } else {
            Some(expr(ctx, a, 1)?)
        };
        let (symbol, limits) = match x {
            Some(x)
                if matches!(
                    x.node(),
                    bela_core::Node::Compound(bela_core::Compound::Tuple, _)
                ) =>
            {
                (None, Some(x))
            }
            other => (other, None),
        };
        Ok(Value::Expr(ctx.detached(|| {
            ctx.core.fps_integrate(&e, symbol.as_ref(), limits.as_ref())
        })?))
    },
);
