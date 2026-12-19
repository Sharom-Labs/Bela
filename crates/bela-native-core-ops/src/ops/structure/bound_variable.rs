//! `BoundVariable(variable, over)`: one limit of an integral, sum or
//! product (`e.limits`). `over` is exactly what was given: the `(a, b)`
//! pair with its direction, a set or region, or None when indefinite, so
//! `expr.integral(b.variable, over=b.over)` rebuilds the same object.
//! Design: docs/design/native-api-and-dialects.md, "Limits of integrals,
//! sums and products".

use std::sync::Arc;

use bela_core::{Error, Expr};

use crate::op::{Op, Ty, pos};
use crate::payload::{
    Attempt, CompareOp, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags,
    ValueProtocols,
};
use crate::{Ctx, Result, Value};

/// A bound variable and what it runs over.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct BoundVariable {
    pub variable: Expr,
    /// Empty: indefinite; one: a set or a single endpoint; two: (a, b).
    pub over: Vec<Expr>,
}

impl BoundVariable {
    pub fn value(variable: Expr, over: Vec<Expr>) -> Value {
        BOUND_VARIABLE.value(Arc::new(BoundVariable { variable, over }))
    }

    /// The bound variable of one limit tuple `(x[, a[, b]])`.
    pub fn of_limit(tuple: &Expr) -> Result<Value> {
        let Some((variable, over)) = tuple.args().split_first() else {
            return Err(Error::Type("a limit has a variable".into()).into());
        };
        Ok(Self::value(variable.clone(), over.to_vec()))
    }

    fn over_value(&self) -> Value {
        match self.over.as_slice() {
            [] => Value::None,
            [one] => Value::Expr(one.clone()),
            both => Value::Tuple(both.iter().cloned().map(Value::Expr).collect()),
        }
    }
}

fn this(p: &Payload) -> &BoundVariable {
    BOUND_VARIABLE.borrow(p).expect("bound variable descriptor")
}

fn render(p: &Payload, _: Render) -> Result<String> {
    let b = this(p);
    let show = bela_core::display::to_str;
    let over = match b.over.as_slice() {
        [] => "None".to_owned(),
        [one] => show(one),
        both => format!(
            "({})",
            both.iter().map(show).collect::<Vec<_>>().join(", ")
        ),
    };
    Ok(format!("BoundVariable({}, {over})", show(&b.variable)))
}

fn compare(p: &Payload, _: &Ctx<'_>, other: &Value, op: CompareOp) -> Result<Attempt<Value>> {
    let Some(other) = BOUND_VARIABLE.get(other) else {
        return Ok(Attempt::Declined);
    };
    let equal = *this(p) == *other;
    Ok(match op {
        CompareOp::Eq => Attempt::Handled(Value::Bool(equal)),
        CompareOp::Ne => Attempt::Handled(Value::Bool(!equal)),
        _ => Attempt::Declined,
    })
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "BoundVariable",
    class: |_| None,
    identity: |p| Some(this(p) as *const BoundVariable as usize),
    c_kind: |_| 326,
    render: |p, _, mode| render(p, mode),
    to_expr: |_, _| Ok(None),
    truth: Some(|_, _| Ok(true)),
    hash: Some(|p, _| {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        this(p).hash(&mut h);
        Ok(h.finish() as i64)
    }),
    compare: Some(compare),
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: Some(|p, _, name| {
        let b = this(p);
        Ok(match name {
            "variable" => Attempt::Handled(Value::Expr(b.variable.clone())),
            "over" => Attempt::Handled(b.over_value()),
            _ => Attempt::Declined,
        })
    }),
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static BOUND_VARIABLE: PayloadType<BoundVariable> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.BoundVariable",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |p, f| std::fmt::Debug::fmt(this(p), f),
    legacy_expr: |_| None,
    legacy_truth: Some(|_| Ok(true)),
    context: |p, c| {
        let b = this(p);
        c.check(&b.variable)?;
        for e in &b.over {
            c.check(e)?;
        }
        Ok(())
    },
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("BoundVariable"),
});

/// `BoundVariable(variable, over)`: `over` is None, a pair `(a, b)`, or a
/// set or region, kept exactly as given.
pub static BOUND_VARIABLE_OP: Op = Op::function(
    "native.BoundVariable",
    "sympy_bela.ext.native.BoundVariable",
    &[pos("variable", Ty::Expr), pos("over", Ty::Any)],
    Ty::Any,
    |c, a| {
        let variable = a.expr(c, 0)?;
        let over = match a.value(1) {
            Value::None => Vec::new(),
            Value::Tuple(items) | Value::List(items) => {
                if items.len() != 2 {
                    return Err(Error::InvalidArgument(format!(
                        "over is a pair (a, b), a set or None, not a sequence of {}",
                        items.len()
                    ))
                    .into());
                }
                items
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?
            }
            v => vec![c.sympify_expr(&v)?],
        };
        Ok(BoundVariable::value(variable, over))
    },
);

crate::register_ops! { BOUND_VARIABLE_OP }
