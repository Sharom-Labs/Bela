//! The `Function` value of one unknown (or one of its derivatives) in a
//! numeric solution: callable at points of its domain, with `.domain`,
//! `.error_estimate`, `.evidence` and `.derivative()`.
use std::sync::Arc;

use bela_core::function::FunctionHead;
use bela_core::{Error, Expr};
use bela_ode_numeric::{Reduced, Solution};

use crate::payload::{
    Attempt, Exposure, Payload, PayloadSpec, PayloadType, ValueFlags, ValueProtocols,
};
use crate::{Ctx, Items, NativeError, Result, Value};

pub(super) struct Shared {
    pub names: Vec<String>,
    pub reduced: Reduced,
    pub solution: Solution,
    pub domain: Expr,
}

pub struct View {
    shared: Arc<Shared>,
    unknown: usize,
    order: usize,
}

pub(super) fn value(shared: &Arc<Shared>, unknown: usize, order: usize) -> Value {
    NUMERIC_SOLUTION.value(Arc::new(View {
        shared: shared.clone(),
        unknown,
        order,
    }))
}

fn primes(order: usize) -> String {
    match order {
        0..=3 => "'".repeat(order),
        n => format!("^({n})"),
    }
}

/// The names of the initial values `y0` lacks, as `f'(0)`.
pub(super) fn missing(
    reduced: &Reduced,
    unknowns: &[FunctionHead],
    y0: &[Option<f64>],
    at: f64,
) -> Vec<String> {
    let mut out = Vec::new();
    for (k, u) in unknowns.iter().enumerate() {
        for order in 0..reduced.orders[k] {
            if reduced.index(k, order).is_some_and(|i| y0[i].is_none()) {
                out.push(format!("{}{}({at})", u.name(), primes(order)));
            }
        }
    }
    out
}

impl View {
    fn label(&self) -> String {
        format!("{}{}", self.shared.names[self.unknown], primes(self.order))
    }

    fn component(&self) -> Option<usize> {
        self.shared.reduced.index(self.unknown, self.order)
    }

    /// The value at one point.
    fn at(&self, t: f64) -> bela_core::Result<f64> {
        let state = self.shared.solution.evaluate(t)?;
        Ok(match self.component() {
            Some(i) => state[i],
            None => self.shared.reduced.highest(t, &state)?[self.unknown],
        })
    }

    /// None for the highest derivative: it is the right-hand side at the
    /// state, and its error is not estimated separately.
    fn error_estimate(&self) -> Option<f64> {
        self.component()
            .map(|i| self.shared.solution.error_estimate[i])
    }

    fn evidence(&self) -> Value {
        let s = &self.shared.solution;
        let mut methods = Vec::new();
        if !s.implicit {
            methods.push(Value::str("dormand_prince45"));
        }
        if s.implicit || s.switched_at.is_some() {
            methods.push(Value::str("rosenbrock23"));
        }
        Value::Dict(vec![
            (Value::str("methods"), Value::List(methods)),
            (
                Value::str("stiffness_detected_at"),
                s.switched_at
                    .or(s.detected_at)
                    .map_or(Value::None, Value::Float),
            ),
            (Value::str("steps"), Value::int_u64(s.steps as u64)),
        ])
    }
}

fn view(p: &Payload) -> &View {
    NUMERIC_SOLUTION
        .borrow(p)
        .expect("numeric solution payload")
}

fn point(c: &Ctx<'_>, v: &Value) -> bela_core::Result<f64> {
    match v {
        Value::Float(x) => Ok(*x),
        Value::Int(n) => Ok(n.to_f64()),
        Value::Bool(_) => Err(Error::Type("a numeric solution takes a real point".into())),
        Value::Expr(e) => bela_ball_eval::evaluate_at(e, 128)
            .map(|b| b.midpoint().round_f64())
            .map_err(|err| Error::Type(format!("a numeric solution takes a real point: {err}"))),
        other => {
            let e = c
                .sympify_expr(other)
                .map_err(|_| Error::Type("a numeric solution takes a real point".into()))?;
            point(c, &Value::Expr(e))
        }
    }
}

/// The value at `t`; outside the domain raises `OutsideDomainError`.
fn value_at(view: &View, c: &Ctx<'_>, t: &Value) -> Result<Value> {
    let t = point(c, t)?;
    let (a, b) = view.shared.solution.domain;
    if !(a <= t && t <= b) {
        let message = format!("t = {t} is outside the domain [{a}, {b}] of the numeric solution");
        return Err(NativeError::raised(
            c,
            "sympy_bela._errors",
            "OutsideDomainError",
            vec![Value::str(&message)],
        ));
    }
    Ok(Value::Float(view.at(t)?))
}

fn call(view: &View, c: &Ctx<'_>, args: &[Value]) -> Result<Value> {
    let [t] = args else {
        return Err(Error::Type(format!(
            "{} takes one point (or a list of points)",
            view.label()
        ))
        .into());
    };
    if matches!(
        t,
        Value::Float(_) | Value::Int(_) | Value::Expr(_) | Value::Bool(_)
    ) {
        return value_at(view, c, t);
    }
    match c.items(t)? {
        Some(Items::Sequence(ts)) => Ok(Value::List(
            ts.iter()
                .map(|t| value_at(view, c, t))
                .collect::<Result<_>>()?,
        )),
        _ => value_at(view, c, t),
    }
}

/// `derivative()`, `derivative(order=n)` and `derivative(at=t)`.
fn derivative(
    view: &View,
    c: &Ctx<'_>,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Value> {
    if !args.is_empty() {
        return Err(Error::Type(
            "derivative() takes keyword arguments only: order= and at=".into(),
        )
        .into());
    }
    let (mut order, mut at) = (1usize, None);
    for (name, value) in kwargs {
        match (name.as_str(), value) {
            ("order", Value::Int(n)) => {
                order = n
                    .to_i64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or_else(|| {
                        Error::InvalidArgument("order= must be a non-negative integer".into())
                    })?;
            }
            ("at", v) => at = Some(v.clone()),
            (name, _) => {
                return Err(Error::Type(format!(
                    "derivative() got an unexpected keyword argument {name:?}"
                ))
                .into());
            }
        }
    }
    let order = view.order + order;
    let highest = view.shared.reduced.orders[view.unknown];
    if order > highest {
        return Err(Error::NotImplemented(format!(
            "a numeric solution of an order-{highest} equation gives derivatives up to order {highest}"
        ))
        .into());
    }
    let result = View {
        shared: view.shared.clone(),
        unknown: view.unknown,
        order,
    };
    match at {
        Some(t) => call(&result, c, &[t]),
        None => Ok(NUMERIC_SOLUTION.value(Arc::new(result))),
    }
}

fn render(view: &View) -> String {
    let (a, b) = view.shared.solution.domain;
    match view.error_estimate() {
        Some(estimate) => format!(
            "<numeric solution {} on [{a}, {b}], error estimate {estimate:.1e}>",
            view.label()
        ),
        None => format!("<numeric solution {} on [{a}, {b}]>", view.label()),
    }
}

/// `.error_estimate`, raising (never NaN) for a derivative with none.
fn error_estimate(view: &View) -> Result<Value> {
    match view.error_estimate() {
        Some(estimate) => Ok(Value::Float(estimate)),
        None => Err(Error::NotImplemented(format!(
            "{} has no error estimate: the highest derivative is computed from the equation, \
             and its error is not estimated",
            view.label()
        ))
        .into()),
    }
}

const NAME: &str = "Function";

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::EMPTY,
    type_name: |_| NAME,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 0,
    render: |p, _, _| Ok(render(view(p))),
    to_expr: |_, _| Ok(None),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: Some(|p, _, name| {
        let v = view(p);
        Ok(match name {
            "domain" => Attempt::Handled(Value::Expr(v.shared.domain.clone())),
            "error_estimate" => Attempt::Handled(error_estimate(v)?),
            "evidence" => Attempt::Handled(v.evidence()),
            _ => Attempt::Declined,
        })
    }),
    call_method: Some(|p, c, name, args, kwargs| {
        let v = view(p);
        match name {
            "__call__" if kwargs.is_empty() => Ok(Attempt::Handled(call(v, c, &args)?)),
            "derivative" => Ok(Attempt::Handled(derivative(v, c, &args, &kwargs)?)),
            _ => Ok(Attempt::Declined),
        }
    }),
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

/// A numeric solution's `Function` (one unknown or derivative).
pub static NUMERIC_SOLUTION: PayloadType<View> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "sympy_bela.NumericSolutionFunction",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: |p, _| Ok(render(view(p))),
    debug: |p, f| f.write_str(&render(view(p))),
    legacy_expr: |_| None,
    legacy_truth: None,
    context: |_, _| Ok(()),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some(NAME),
});
