//! Scalar projection and codecs for the owning PythonMPQ constructor.
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Element, Op, Result, Value, ValueExt as _};
use num_bigint::BigInt;
use std::sync::Arc;
use bela_core::Error;
use bela_polys::domain::{Coef, Dom};
use bela_polys::pythonrational::{self as owner, Input, Metadata};

fn index(c: &Ctx<'_>, value: &Value) -> Result<BigInt> {
    c.host.index_integer(value).map(|n| n.to_big())
}
pub(crate) fn input(c: &Ctx<'_>, v: &Value, numeric: bool) -> Result<Input> {
    if let Value::Bool(b) = v {
        return Ok(Input::Boolean(*b));
    }
    if let Value::Int(n) = v {
        return Ok(Input::Integer(n.to_big()));
    }
    if c.host.instance_of(v, &Value::Builtin("bool"))? {
        return Ok(Input::Boolean(c.host.truthy(v)?));
    }
    if c.host.instance_of(v, &Value::Builtin("int"))? {
        return Ok(Input::Integer(index(c, v)?));
    }
    if !numeric {
        return Ok(Input::Other);
    }
    Ok(match v {
        Value::Bool(b) => Input::Boolean(*b),
        Value::Int(n) => Input::Integer(n.to_big()),
        Value::Float(f) => Input::Float(*f),
        Value::Str(s) => Input::String(s.to_string()),
        _ => {
            if let Some(e) = crate::models::transport::elem(v) {
                return Ok(match &e.coef {
                    Coef::Rat(q) if e.dom == Dom::QQ => {
                        Input::Rational(q.clone(), e.rational_source)
                    }
                    _ => Input::Other,
                });
            }
            if c.host.instance_of(v, &Value::Builtin("float"))? {
                return Ok(Input::Float(c.host.float(v)?));
            }
            if c.host.instance_of(v, &Value::Builtin("str"))? {
                return Ok(Input::String(c.string(v, "numerator")?));
            }
            match c.host.type_name(v).as_str() {
                "PythonMPQ" => {
                    if !c.host.instance_of(
                        v,
                        &Value::Class("sympy.external.pythonmpq.PythonMPQ".into()),
                    )? {
                        return Ok(Input::Other);
                    }
                    let n = crate::object::attr::get(c, v, "numerator")?;
                    let d = crate::object::attr::get(c, v, "denominator")?;
                    let source = Metadata {
                        boolean_numerator: if c.host.instance_of(&n, &Value::Builtin("bool"))? {
                            Some(c.host.truthy(&n)?)
                        } else {
                            None
                        },
                    };
                    Input::StoredRatio(index(c, &n)?, index(c, &d)?, source)
                }
                "Fraction" => {
                    let class = c.host.module_value(
                        "fractions",
                        "Fraction",
                        Value::Class("fractions.Fraction".into()),
                    )?;
                    if !c.host.instance_of(v, &class)? {
                        return Ok(Input::Other);
                    }
                    let n = crate::object::attr::get(c, v, "numerator")?;
                    let d = crate::object::attr::get(c, v, "denominator")?;
                    Input::Ratio(index(c, &n)?, index(c, &d)?)
                }
                "Decimal" => {
                    let class = c.host.module_value(
                        "decimal",
                        "Decimal",
                        Value::Class("decimal.Decimal".into()),
                    )?;
                    if !c.host.instance_of(v, &class)? {
                        return Ok(Input::Other);
                    }
                    let ratio = crate::object::attr::call(c, v, "as_integer_ratio", vec![])?;
                    let parts = crate::object::iter::items(c, &ratio)?;
                    Input::Ratio(index(c, &parts[0])?, index(c, &parts[1])?)
                }
                _ => Input::Other,
            }
        }
    })
}
pub(crate) struct Host<'a, 'b>(pub(crate) &'a Ctx<'b>);
impl owner::ConstructorHost for Host<'_, '_> {
    type Value = Value;
    type Error = crate::NativeError;
    fn is_none(&self, value: &Value) -> bool {
        self.0.host.same_object(value, &Value::None)
    }
    fn input(&self, value: &Value, numeric: bool) -> Result<Input> {
        input(self.0, value, numeric)
    }
    fn error(&self, error: owner::Error) -> crate::NativeError {
        let c = self.0;
        let error = match error {
            owner::Error::Type => {
                Error::Type("PythonMPQ() requires numeric or string argument".into())
            }
            owner::Error::ZeroDivision(message) => Error::ZeroDivision(message),
            owner::Error::Value(message) => Error::InvalidArgument(message),
            owner::Error::Overflow(message) => Error::Overflow(message),
            owner::Error::InvalidLiteral(value) => Error::InvalidArgument(format!(
                "Invalid literal for Fraction: {}",
                c.host
                    .repr(&Value::str(&value))
                    .unwrap_or_else(|_| format!("{value:?}"))
            )),
        };
        error.into()
    }
}
fn construct(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (q, source) = owner::construct_source(&Host(c), &a.value(1), &a.value(2))?;
    Ok(Value::Elem(Arc::new(Element {
        parent: None,
        dom: Dom::QQ,
        coef: Coef::Rat(q),
        rational_source: source,
    })))
}

pub static NEW: Op = Op::method(
    "PythonMPQ.__new__",
    "sympy.external.pythonmpq.PythonMPQ.__new__",
    "PythonMPQ",
    &[
        pos("cls", Ty::Any),
        pos("numerator", Ty::Any),
        opt("denominator", Ty::Any, Lit::None),
    ],
    Ty::Any,
    construct,
)
.borrow_objects();
crate::register_ops! { NEW }
