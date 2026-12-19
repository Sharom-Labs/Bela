//! Builtin complex value protocols, without symbolic-type fallback.
use crate::objects::Value;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use num_complex::Complex64;
use std::cmp::Ordering;

pub(in crate::objects) fn expression(c: &Context, n: Complex64) -> Result<Expr> {
    crate::number::python_complex_scalar::expression(c, n)
}
fn operand(value: &Value) -> Result<Option<Complex64>> {
    Ok(Some(match value {
        Value::Complex(n) => *n,
        Value::Float(n) => Complex64::new(*n, 0.0),
        Value::Bool(n) => Complex64::new(f64::from(u8::from(*n)), 0.0),
        Value::Int(n) => Complex64::new(*n as f64, 0.0),
        Value::BigInt(n) => Complex64::new(crate::number::python_float::from_integer(n)?, 0.0),
        _ => return Ok(None),
    }))
}
fn power(n: Complex64, name: &str, args: &[Value], kw: &[(String, Value)]) -> Result<Value> {
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "wrapper {name}() takes no keyword arguments"
        )));
    }
    if !(1..=2).contains(&args.len()) {
        return Err(Error::Type(format!(
            "expected 1 or 2 arguments, got {}",
            args.len()
        )));
    }
    let Some(other) = operand(&args[0])? else {
        return Ok(Value::NotImplemented);
    };
    if args
        .get(1)
        .is_some_and(|modulus| !matches!(modulus, Value::None))
    {
        return Err(Error::InvalidArgument("complex modulo".into()));
    }
    let (a, b) = if name == "__rpow__" {
        (other, n)
    } else {
        (n, other)
    };
    crate::number::python_complex_scalar::power(a, b).map(Value::Complex)
}
pub(in crate::objects) fn method(
    n: Complex64,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    if name == "__format__" {
        return bela_printing::complex_format::format(
            n,
            crate::objects::formatting::spec("complex", args, kw)?,
        )
        .map(Value::Str);
    }
    if matches!(name, "__pow__" | "__rpow__") {
        return power(n, name, args, kw);
    }
    let arithmetic = matches!(
        name,
        "__add__"
            | "__radd__"
            | "__sub__"
            | "__rsub__"
            | "__mul__"
            | "__rmul__"
            | "__truediv__"
            | "__rtruediv__"
    );
    let compare = matches!(
        name,
        "__eq__" | "__ne__" | "__lt__" | "__le__" | "__gt__" | "__ge__"
    );
    let builtin = matches!(name, "conjugate" | "__complex__" | "__getnewargs__");
    let wrapper = compare
        || arithmetic
        || matches!(
            name,
            "__bool__" | "__repr__" | "__str__" | "__neg__" | "__pos__" | "__abs__"
        );
    if !builtin && !wrapper && !matches!(name, "real" | "imag") {
        return Err(Error::Unsupported(format!(
            "builtin complex protocol '{name}' is not implemented"
        )));
    }
    if !kw.is_empty() {
        return Err(Error::Type(if wrapper {
            format!("wrapper {name}() takes no keyword arguments")
        } else {
            format!("complex.{name}() takes no keyword arguments")
        }));
    }
    let count = usize::from(compare || arithmetic);
    if args.len() != count {
        return Err(Error::Type(if wrapper {
            format!(
                "expected {count} {}, got {}",
                if count == 1 { "argument" } else { "arguments" },
                args.len()
            )
        } else {
            format!("complex.{name}() takes no arguments ({} given)", args.len())
        }));
    }
    if arithmetic {
        let Some(other) = operand(&args[0])? else {
            return Ok(Value::NotImplemented);
        };
        use crate::number::python_complex_scalar as kernel;
        let reverse = matches!(name, "__radd__" | "__rsub__" | "__rmul__" | "__rtruediv__");
        let subtract = matches!(name, "__sub__" | "__rsub__");
        if !matches!(&args[0], Value::Complex(_)) {
            return Ok(Value::Complex(match name {
                "__mul__" | "__rmul__" => kernel::multiply_real(n, other.re),
                "__truediv__" | "__rtruediv__" => kernel::divide_real(n, other.re, reverse)?,
                _ => kernel::add_sub_real(n, other.re, subtract, reverse),
            }));
        }
        let (a, b) = if reverse { (other, n) } else { (n, other) };
        return Ok(Value::Complex(match name {
            "__mul__" | "__rmul__" => crate::order::python_complex::multiply(a, b),
            "__truediv__" | "__rtruediv__" => kernel::divide(a, b)?,
            _ => kernel::add_sub(a, b, subtract),
        }));
    }
    if compare {
        if !matches!(name, "__eq__" | "__ne__") {
            return Ok(Value::NotImplemented);
        }
        let equal = match &args[0] {
            Value::Complex(m) => n.re == m.re && n.im == m.im,
            Value::Float(m) => n.im == 0.0 && n.re == *m,
            Value::Bool(m) => n.im == 0.0 && n.re == f64::from(u8::from(*m)),
            Value::Int(m) => {
                n.im == 0.0
                    && crate::number::python_float::compare_integer(n.re, &(*m).into())
                        == Some(Ordering::Equal)
            }
            Value::BigInt(m) => {
                n.im == 0.0
                    && crate::number::python_float::compare_integer(n.re, m)
                        == Some(Ordering::Equal)
            }
            _ => return Ok(Value::NotImplemented),
        };
        return Ok(Value::Bool(if name == "__eq__" { equal } else { !equal }));
    }
    Ok(match name {
        "real" => Value::Float(n.re),
        "imag" => Value::Float(n.im),
        "__pos__" | "__complex__" => Value::Complex(n),
        "__neg__" => Value::Complex(Complex64::new(-n.re, -n.im)),
        "conjugate" => Value::Complex(Complex64::new(n.re, -n.im)),
        "__bool__" => Value::Bool(n.re != 0.0 || n.im != 0.0),
        "__repr__" | "__str__" => Value::Str(crate::number::python_complex_scalar::repr(n)),
        "__abs__" => Value::Float(crate::number::python_complex_scalar::magnitude(n)?),
        "__getnewargs__" => Value::Tuple(vec![Value::Float(n.re), Value::Float(n.im)]),
        _ => unreachable!(),
    })
}
