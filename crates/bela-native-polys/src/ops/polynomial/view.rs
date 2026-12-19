//! The polynomial view: an expression, its variables and a ring floor.
//!
//! Equality and hashing are the expression's; the variables and the ring are
//! metadata. Algorithms build a `Poly` from the view when they need one.
use std::sync::Arc;

use bela_core::traverse::has;
use bela_core::{Context, Error, Expr, Node, Number};
use bela_polytools::poly::Poly;
use bela_polytools::prelude::*;

use super::ring::Floor;
use crate::payload::{
    Attempt, CompareOp, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags,
    ValueProtocols,
};
use crate::{Ctx, NativeError, Result, Value};

#[derive(Debug)]
pub struct Polynomial {
    pub expression: Expr,
    /// The indeterminates, in the order calls and `degrees()` use.
    pub variables: Arc<[Expr]>,
    pub floor: Floor,
}

fn view(p: &Payload) -> &Polynomial {
    POLYNOMIAL.borrow(p).expect("polynomial descriptor")
}

fn render(p: &Payload, _: Render) -> Result<String> {
    Ok(bela_core::display::to_str(&view(p).expression))
}

fn compare(p: &Payload, c: &Ctx<'_>, other: &Value, op: CompareOp) -> Result<Attempt<Value>> {
    let Some(other) = expression_of(c, other)? else {
        return Ok(Attempt::Declined);
    };
    let equal = view(p).expression == other;
    Ok(match op {
        CompareOp::Eq => Attempt::Handled(Value::Bool(equal)),
        CompareOp::Ne => Attempt::Handled(Value::Bool(!equal)),
        _ => Attempt::Declined,
    })
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "Polynomial",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 185,
    render: |p, _, mode| render(p, mode),
    to_expr: |p, _| Ok(Some(view(p).expression.clone())),
    truth: None,
    hash: Some(|p, _| Ok(view(p).expression.structural_hash() as i64)),
    compare: Some(compare),
    binary: Some(super::arithmetic::binary),
    unary: Some(super::arithmetic::unary),
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static POLYNOMIAL: PayloadType<Polynomial> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.Polynomial",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |p, f| std::fmt::Debug::fmt(view(p), f),
    legacy_expr: |p| Some(view(p).expression.clone()),
    legacy_truth: None,
    context: |p, c| Ok(c.check(&view(p).expression)?),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("Polynomial"),
});

impl Polynomial {
    pub fn value(self) -> Value {
        POLYNOMIAL.value(Arc::new(self))
    }

    /// The engine polynomial over the inferred ring, widened to the floor.
    pub fn poly(&self, c: &Context) -> Result<Poly> {
        let p = c.poly_new(&self.expression, &self.variables, None)?;
        Ok(match (&p.dom, self.floor) {
            (bela_polys::domain::Dom::ZZ, Floor::Rationals) => {
                c.poly_set_domain(&p, &bela_polys::domain::Dom::QQ)?
            }
            _ => p,
        })
    }

    /// A view of `expression` in the same variables, if it is a polynomial
    /// in them; otherwise the plain expression.
    pub fn same_variables(&self, c: &Context, expression: Expr, floor: Floor) -> Result<Value> {
        make(
            c,
            expression,
            self.variables.clone(),
            self.floor.join(floor),
        )
    }

    /// The variable named by `x` (an index into `variables`).
    pub fn index_of(&self, x: &Expr) -> Result<usize> {
        self.variables.iter().position(|v| v == x).ok_or_else(|| {
            Error::InvalidArgument(format!(
                "{} is not a variable of this polynomial",
                bela_core::display::to_str(x)
            ))
            .into()
        })
    }

    /// The one variable of a univariate polynomial.
    pub fn univariate(&self, what: &str) -> Result<()> {
        if self.variables.len() == 1 {
            return Ok(());
        }
        Err(Error::InvalidArgument(format!(
            "{what} needs a polynomial in one variable; this one has {}",
            self.variables.len()
        ))
        .into())
    }
}

/// The polynomial a value views, if it is one.
pub fn get(value: &Value) -> Option<&Polynomial> {
    POLYNOMIAL.get(value)
}

/// The receiver (`self`, slot 0) of a `Polynomial` method call.
pub fn this(a: &crate::Args) -> Result<&Polynomial> {
    a.given(0)
        .and_then(get)
        .ok_or_else(|| Error::Type("expected a Polynomial".into()).into())
}

/// The expression of a polynomial, expression or Python number; `None` for
/// anything else.
pub fn expression_of(c: &Ctx<'_>, value: &Value) -> Result<Option<Expr>> {
    Ok(match value {
        Value::Payload(_) if get(value).is_some() => get(value).map(|p| p.expression.clone()),
        Value::Expr(e) => Some(c.core.import(e)?),
        Value::Int(n) => Some(c.core.integer(n.clone())),
        Value::Float(x) if x.is_finite() => Some(c.core.float(*x)),
        _ => None,
    })
}

/// Why `e` is not a polynomial in `variables`, or `None` if it is one.
pub fn obstacle(e: &Expr, variables: &[Expr]) -> Option<String> {
    let involves = |e: &Expr| variables.iter().any(|v| has(e, v));
    if !involves(e) {
        return None;
    }
    let shown = || bela_core::display::to_str(e);
    match e.node() {
        Node::Symbol(_) => None,
        Node::Add(xs) | Node::Mul(xs) => xs.iter().find_map(|x| obstacle(x, variables)),
        Node::Pow([base, exponent]) => {
            if involves(exponent) {
                return Some(format!("{} has a variable in an exponent", shown()));
            }
            match exponent.as_number() {
                Some(Number::Integer(n)) if !n.is_negative() => obstacle(base, variables),
                _ => Some(format!(
                    "{} raises a variable to a power that is not a nonnegative integer",
                    shown()
                )),
            }
        }
        _ => Some(format!("{} has a variable inside a function", shown())),
    }
}

/// `NotPolynomial`, saying why.
pub fn not_polynomial(c: &Ctx<'_>, e: &Expr, variables: &[Expr], why: &str) -> NativeError {
    let names = variables
        .iter()
        .map(bela_core::display::to_str)
        .collect::<Vec<_>>()
        .join(", ");
    NativeError::raised(
        c,
        "sympy_bela._polynomial",
        "NotPolynomial",
        vec![Value::str(&format!(
            "{} is not a polynomial in {names}: {why}",
            bela_core::display::to_str(e)
        ))],
    )
}

/// A polynomial view of `expression` in `variables`, kept in expanded
/// canonical form; the plain expression when it is not a polynomial in them.
pub fn make(c: &Context, expression: Expr, variables: Arc<[Expr]>, floor: Floor) -> Result<Value> {
    if obstacle(&expression, &variables).is_some() {
        return Ok(Value::Expr(expression));
    }
    Ok(Polynomial {
        expression: c.expand(&expression)?,
        variables,
        floor,
    }
    .value())
}

/// The result of an inherited `Expression` method called on `view`: a
/// polynomial in the same variables when it still is one and is already in
/// expanded form (the ring floor carries over); otherwise the plain
/// expression, so that a method returning another form (`factor()`, a
/// nested form) keeps that form.
pub fn retain(view: &Value, result: Value) -> Value {
    let (Some(p), Value::Expr(e)) = (get(view), &result) else {
        return result;
    };
    if obstacle(e, &p.variables).is_some() {
        return result;
    }
    let c = e.context();
    match c.expand(e) {
        Ok(expanded) if expanded == *e => Polynomial {
            expression: expanded,
            variables: p.variables.clone(),
            floor: p.floor,
        }
        .value(),
        _ => result,
    }
}
