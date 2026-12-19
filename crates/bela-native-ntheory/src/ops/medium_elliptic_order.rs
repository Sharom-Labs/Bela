//! Point order from live Weierstrass coefficients and projective coordinates.
use crate::op::{Op, Ty, pos};
use crate::{Ctx, NativeError, Result, Value};
use num_rational::BigRational;
use bela_core::{Error, Number, Special};
use bela_ntheory::elliptic::{Curve, Elem, Field, FieldError, Order, Point};

pub static ELLIPTICCURVEPOINT_ORDER: Op = Op::method(
    "EllipticCurvePoint.order",
    "sympy.ntheory.elliptic_curve.EllipticCurvePoint.order",
    "EllipticCurvePoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let receiver = a.value(0);
        let source = field(c, &receiver, "_curve")?;
        let modulus = c.host.index_integer(&field(c, &source, "modulus")?)?;
        let coefficient = |name| element(c, &field(c, &source, name)?);
        let curve = Curve::new(
            Field::new(&modulus.to_big()),
            coefficient("_a1")?,
            coefficient("_a2")?,
            coefficient("_a3")?,
            coefficient("_a4")?,
            coefficient("_a6")?,
        );
        let coordinate =
            |name| -> Result<Elem> { Ok(curve.field.el(element(c, &field(c, &receiver, name)?)?)) };
        let point = Point::new(coordinate("x")?, coordinate("y")?, coordinate("z")?);
        let mut interrupted = None;
        let order = curve.order_checked(&point, &mut || match c.host.check_runtime_signals() {
            Ok(()) => true,
            Err(error) => {
                interrupted = Some(error);
                false
            }
        });
        if let Some(error) = interrupted {
            return Err(error);
        }
        Ok(match order.map_err(error)? {
            Order::Finite(n) => Value::Int(num_bigint::BigInt::from(n).into()),
            Order::Infinite => Value::Expr(c.core.special(Special::Infinity)),
        })
    },
)
.borrow_objects();

/// Runtime records carry constructor fields; hosted instances carry live attrs.
fn field(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    if let Value::RuntimeObject(object) = value {
        if object.class == "sympy.ntheory.elliptic_curve.EllipticCurve"
            || object.class == "sympy.ntheory.elliptic_curve.EllipticCurvePoint"
        {
            return object.attribute(name.trim_start_matches('_'));
        }
    }
    crate::object::attr::get(c, value, name)
}

/// Copy field data, not a domain's mathematical methods.
fn element(c: &Ctx<'_>, value: &Value) -> Result<Elem> {
    let value = if c.host.type_name(value) == "_GF" {
        c.host.get_attr(value, "v")?
    } else {
        value.clone()
    };
    let expression = c.sympify_expr(&value)?;
    match expression.as_number() {
        Some(Number::Integer(n)) => Ok(BigRational::from_integer(n.to_big())),
        Some(Number::Rational(q)) => Ok(BigRational::new(q.numer().to_big(), q.denom().to_big())),
        _ => Err(Error::Type("expected a rational field element".into()).into()),
    }
}

fn error(error: FieldError) -> NativeError {
    match error {
        FieldError::ZeroDivision(value) => {
            Error::ZeroDivision(format!("Fraction({}, 0)", value.numer())).into()
        }
        FieldError::NotInvertible => {
            Error::InvalidArgument("base is not invertible for the given modulus".into()).into()
        }
        FieldError::Value(message) => Error::InvalidArgument(message).into(),
        FieldError::Overflow => Error::Overflow("int too large to convert to float".into()).into(),
        FieldError::Interrupted => Error::Runtime("interrupted".into()).into(),
    }
}

crate::register_ops! { ELLIPTICCURVEPOINT_ORDER, }
