//! Hypergeometric plans and recognizers, with typed differential operators.
use crate::op::{Op, Ty, pos};
use crate::runtime_object::RuntimeObject;
use crate::{Ctx, Result, Value};
use std::sync::Arc;
use bela_core::Expr;
use bela_simplify::hyperexpand::GFn;
use bela_simplify::hyperexpand::HyperFn;
use bela_simplify::hyperexpand::Op as DifferentialOp;
use bela_simplify::prelude::HyperexpandContext as _;
use bela_simplify::prelude::HyperexpandExpandCasesContext as _;
use bela_simplify::prelude::HyperexpandExpandContext as _;
use bela_simplify::prelude::HyperexpandMeijerContext as _;
use bela_simplify::prelude::HyperexpandPlanContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

pub const PREFIX: &str = "sympy.simplify.hyperexpand.";
pub fn operator_class(class: &str) -> bool {
    matches!(
        class.strip_prefix(PREFIX),
        Some(
            "ShiftA"
                | "ShiftB"
                | "UnShiftA"
                | "UnShiftB"
                | "MeijerShiftA"
                | "MeijerShiftB"
                | "MeijerShiftC"
                | "MeijerShiftD"
                | "MeijerUnShiftA"
                | "MeijerUnShiftB"
                | "MeijerUnShiftC"
                | "MeijerUnShiftD"
                | "ReduceOrder"
                | "MultOperator"
        )
    )
}
fn hyper(c: &Ctx<'_>, v: &Value) -> Result<HyperFn> {
    let mut fields = super::hyper_helpers::parameters(c, v, "Hyper_Function", &["ap", "bq"])?;
    let bq = fields.pop().unwrap();
    Ok(c.core.hx_fn(fields.pop().unwrap(), bq))
}
fn meijer(c: &Ctx<'_>, v: &Value) -> Result<GFn> {
    let fields = super::hyper_helpers::parameters(c, v, "G_Function", &["an", "ap", "bm", "bq"])?;
    let mut fields = fields.into_iter();
    Ok(c.core.hx_gfn(
        fields.next().unwrap(),
        fields.next().unwrap(),
        fields.next().unwrap(),
        fields.next().unwrap(),
    ))
}
fn operators(c: &Ctx<'_>, ops: Vec<DifferentialOp>, x: &Expr) -> Result<Value> {
    static FROM_LIST: crate::operation_ref::OperationRef =
        crate::operation_ref::OperationRef::new("Poly.from_list");
    let constructor = &*FROM_LIST;
    let mut out = Vec::new();
    for op in ops {
        let coefficients = Value::List(op.coeffs.into_iter().rev().map(Value::Expr).collect());
        let args = crate::bind(
            constructor,
            vec![
                Value::Class("Poly".into()),
                coefficients,
                Value::Expr(x.clone()),
            ],
            Vec::<(&str, Value)>::new(),
        )?;
        let poly = constructor.run(c, &args)?;
        out.push(Value::RuntimeObject(Arc::new(RuntimeObject {
            class: format!("{PREFIX}{}", op.kind),
            fields: vec![
                ("_poly".into(), poly),
                (
                    "_label".into(),
                    op.label
                        .as_ref()
                        .map(|s| Value::str(s))
                        .unwrap_or(Value::None),
                ),
            ],
            text: op.label,
            original: None,
        })));
    }
    Ok(Value::List(out))
}
fn hyper_value(f: HyperFn) -> Value {
    Value::RuntimeObject(Arc::new(RuntimeObject {
        class: format!("{PREFIX}Hyper_Function"),
        fields: vec![
            (
                "ap".into(),
                Value::Tuple(f.ap.into_iter().map(Value::Expr).collect()),
            ),
            (
                "bq".into(),
                Value::Tuple(f.bq.into_iter().map(Value::Expr).collect()),
            ),
        ],
        text: None,
        original: None,
    }))
}
pub static DEVISE_PLAN: Op = Op::function(
    "devise_plan",
    "sympy.simplify.hyperexpand.devise_plan",
    &[
        pos("target", Ty::Any),
        pos("origin", Ty::Any),
        pos("z", Ty::Expr),
    ],
    Ty::Any,
    |c, a| {
        let (target, origin, z) = (
            hyper(c, &a.value(0))?,
            hyper(c, &a.value(1))?,
            a.expr(c, 2)?,
        );
        let x = c.core.hx_coll()?.1;
        operators(c, c.core.hx_devise_plan(&target, &origin, &z, &x)?, &x)
    },
);
pub static DEVISE_PLAN_MEIJER: Op = Op::function(
    "devise_plan_meijer",
    "sympy.simplify.hyperexpand.devise_plan_meijer",
    &[pos("fro", Ty::Any), pos("to", Ty::Any), pos("z", Ty::Expr)],
    Ty::Any,
    |c, a| {
        let (fro, to, z) = (
            meijer(c, &a.value(0))?,
            meijer(c, &a.value(1))?,
            a.expr(c, 2)?,
        );
        let x = c.core.hx_coll()?.1;
        operators(c, c.core.hx_devise_plan_meijer(&fro, &to, &z, &x)?, &x)
    },
);
pub static TRY_POLYNOMIAL: Op = Op::function(
    "try_polynomial",
    "sympy.simplify.hyperexpand.try_polynomial",
    &[pos("func", Ty::Any), pos("z", Ty::Expr)],
    Ty::Any,
    |c, a| {
        Ok(c.core
            .hx_try_polynomial(&hyper(c, &a.value(0))?, &a.expr(c, 1)?)?
            .map(Value::Expr)
            .unwrap_or(Value::None))
    },
);
pub static TRY_SHIFTED_SUM: Op = Op::function(
    "try_shifted_sum",
    "sympy.simplify.hyperexpand.try_shifted_sum",
    &[pos("func", Ty::Any), pos("z", Ty::Expr)],
    Ty::Any,
    |c, a| {
        let (func, z) = (hyper(c, &a.value(0))?, a.expr(c, 1)?);
        let x = c.core.hx_coll()?.1;
        Ok(match c.core.hx_try_shifted(&func, &z, &x)? {
            Some((func, ops, p)) => Value::Tuple(vec![
                hyper_value(func),
                operators(c, ops, &x)?,
                Value::Expr(p),
            ]),
            None => Value::None,
        })
    },
);
crate::register_ops! { DEVISE_PLAN, DEVISE_PLAN_MEIJER, TRY_POLYNOMIAL, TRY_SHIFTED_SUM, }

// Move the existing legacy snapshot formatter without new public registrations.
static SNAPSHOT_REPRS: &[&crate::runtime_object::Repr] = &[
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.ShiftA",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.ShiftB",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.UnShiftA",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.UnShiftB",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.MeijerShiftA",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.MeijerShiftB",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.MeijerShiftC",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.MeijerShiftD",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.MeijerUnShiftA",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.MeijerUnShiftB",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.MeijerUnShiftC",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.MeijerUnShiftD",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.ReduceOrder",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
    &crate::runtime_object::Repr {
        class: "sympy.simplify.hyperexpand.MultOperator",
        repr: |o| Ok(format!("<{} object>", o.class)),
    },
];
static SNAPSHOT_EXTENSIONS: crate::registry::RuntimeExtensions =
    crate::registry::RuntimeExtensions {
        snapshot_reprs: SNAPSHOT_REPRS,
        ..crate::registry::RuntimeExtensions::EMPTY
    };
crate::register_runtime_extensions! { SNAPSHOT_EXTENSIONS }
