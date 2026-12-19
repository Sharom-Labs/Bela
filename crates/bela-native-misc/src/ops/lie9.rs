//! Simple roots compose portable basic-root kernels and genuine overrides.
use crate::{Arith, Ctx, Host, Op, Result, Ty, Value, op::pos};
use bela_core::Error;
use bela_liealgebras::Series;

fn series(name: &str) -> Option<Series> {
    Some(match name {
        "TypeA.basic_root" | "TypeA" => Series::A,
        "TypeB.basic_root" | "TypeB" => Series::B,
        "TypeC.basic_root" | "TypeC" => Series::C,
        "TypeD.basic_root" | "TypeD" => Series::D,
        "TypeE.basic_root" | "TypeE" => Series::E,
        "TypeF.basic_root" | "TypeF" => Series::F,
        _ => return None,
    })
}
fn call_basic(
    c: &Ctx<'_>,
    receiver: &Value,
    arguments: impl FnOnce() -> Result<(Value, Value)>,
) -> Result<Value> {
    if let Value::Shared(object) = receiver
        && crate::object::instance::of(receiver).is_none()
        && let Some(series) = series(object.kind())
    {
        let (i, j) = arguments()?;
        return super::lie8::basic(c, receiver, &i, &j, series);
    }
    let function = crate::object::attr::get(c, receiver, "basic_root")?;
    let (i, j) = arguments()?;
    if let Some((name, actual_receiver)) = c.host.native_bound_operation(&function)?
        && let Some(series) = series(name)
    {
        return super::lie8::basic(c, &actual_receiver, &i, &j, series);
    }
    c.host.call_object(&function, vec![i, j])
}
fn sub(c: &Ctx<'_>, value: &Value, n: i64) -> Result<Value> {
    let right = Value::int(n);
    if let Some(data) = c.host.primitive_scalar(value)? {
        return super::lie7::binary(c, Arith::Sub, &data, &right);
    }
    if matches!(value, Value::Foreign(_))
        && c.host.basic_expr(value)?.is_none()
        && let Some(result) = c.host.binary_object("-", value, &right)?
    {
        return Ok(result);
    }
    super::lie7::binary(c, Arith::Sub, value, &right)
}
fn eq(c: &Ctx<'_>, value: &Value, n: i64) -> Result<bool> {
    let right = Value::int(n);
    let data = c.host.primitive_scalar(value)?;
    match data.as_ref().unwrap_or(value) {
        Value::Int(value) => return Ok(value.to_i64() == Some(n)),
        Value::Bool(value) => return Ok(i64::from(*value) == n),
        Value::Float(value) => return Ok(*value == n as f64),
        _ => {}
    }
    match c.host.runtime_equal(value, &right)? {
        Some(result) => c.host.truthy(&result),
        None => c.host.eq(value, &right),
    }
}
fn lt(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    if let (Some(a), Some(b)) = (c.host.primitive_scalar(a)?, c.host.primitive_scalar(b)?) {
        return match (&a, &b) {
            (Value::Int(a), Value::Int(b)) => Ok(a < b),
            _ => crate::NativeHost.compare("<", &a, &b),
        };
    }
    // Library expression slots use engine math, not their Python algorithms.
    if c.host.basic_expr(a)?.is_some() || c.host.basic_expr(b)?.is_some() {
        if let (Some(a), Some(b)) = (
            super::lie7::operand(c, a, "__lt__")?,
            super::lie7::operand(c, b, "__gt__")?,
        ) {
            return crate::NativeHost.compare("<", &a, &b);
        }
    }
    // Builtin comparison and genuine user slots never snapshot containers.
    c.host.compare("<", a, b)
}
fn fixed_root(c: &Ctx<'_>, series: Series, i: i64) -> Value {
    use bela_liealgebras::CartanType;
    use bela_liealgebras::Scalar;
    let root = CartanType {
        series,
        n: if series == Series::E { 6 } else { 4 },
    }
    .simple_root(i)
    .expect("fixed simple root")
    .expect("known fixed branch");
    Value::List(
        root.into_iter()
            .map(|n| match n {
                Scalar::Int(n) => Value::int(n),
                Scalar::Float(n) => Value::Float(n),
                Scalar::Rational(p, q) => Value::Expr(
                    c.core
                        .rational(p, q)
                        .expect("fixed nonzero root denominator"),
                ),
            })
            .collect(),
    )
}

fn simple(c: &Ctx<'_>, receiver: &Value, i: &Value, series: Series) -> Result<Value> {
    match series {
        Series::A => call_basic(c, receiver, || Ok((sub(c, i, 1)?, i.clone()))),
        Series::B | Series::C | Series::D => {
            let n = super::lie8::rank(c, receiver)?;
            if lt(c, i, &n)? {
                return call_basic(c, receiver, || Ok((sub(c, i, 1)?, i.clone())));
            }
            // B/C perform a second attribute read; D repeats the original n.
            let count = if series == Series::D {
                n.clone()
            } else {
                super::lie8::rank(c, receiver)?
            };
            let mut root = super::lie8::repeat(c, &count)?;
            if series == Series::D {
                c.host
                    .set_item_object(c, &mut root, &sub(c, &n, 2)?, Value::int(1))?;
            }
            c.host.set_item_object(
                c,
                &mut root,
                &sub(c, &n, 1)?,
                Value::int(if series == Series::C { 2 } else { 1 }),
            )?;
            Ok(root)
        }
        Series::E => {
            let n = super::lie8::rank(c, receiver)?;
            if eq(c, i, 1)? {
                return Ok(fixed_root(c, series, 1));
            }
            if eq(c, i, 2)? {
                return Ok(fixed_root(c, series, 2));
            }
            if (eq(c, i, 7)? || eq(c, i, 8)?) && eq(c, &n, 6)? {
                return Err(Error::InvalidArgument("E6 only has six simple roots!".into()).into());
            }
            if eq(c, i, 8)? && eq(c, &n, 7)? {
                return Err(
                    Error::InvalidArgument("E7 only has seven simple roots!".into()).into(),
                );
            }
            call_basic(c, receiver, || Ok((sub(c, i, 3)?, sub(c, i, 2)?)))
        }
        Series::F => {
            if lt(c, i, &Value::int(3))? {
                return call_basic(c, receiver, || Ok((sub(c, i, 1)?, i.clone())));
            }
            if eq(c, i, 3)? {
                return Ok(fixed_root(c, series, 3));
            }
            if eq(c, i, 4)? {
                return Ok(fixed_root(c, series, 4));
            }
            Ok(Value::None)
        }
        Series::G => unreachable!("G has its own shared simple-root kernel"),
    }
}
macro_rules! roots {
    ($($id:ident, $owner:literal, $module:literal, $series:ident;)*) => {$ (
        pub static $id: Op = Op::method(concat!($owner, ".simple_root"),
            concat!("sympy.liealgebras.", $module, ".", $owner, ".simple_root"), $owner,
            &[pos("self", Ty::Any), pos("i", Ty::Any)], Ty::Any,
            |c,a| simple(c, &a.value(0), &a.value(1), Series::$series)).borrow_objects();
    )*};
}
roots! {
    A_SIMPLE, "TypeA", "type_a", A;
    B_SIMPLE, "TypeB", "type_b", B;
    C_SIMPLE, "TypeC", "type_c", C;
    D_SIMPLE, "TypeD", "type_d", D;
    E_SIMPLE, "TypeE", "type_e", E;
    F_SIMPLE, "TypeF", "type_f", F;
}
pub static A_HIGHEST: Op = Op::method(
    "TypeA.highest_root",
    "sympy.liealgebras.type_a.TypeA.highest_root",
    "TypeA",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let receiver = a.value(0);
        // Source resolves the method before evaluating self.n.
        let known_record = crate::object::instance::of(&receiver).is_none()
            && matches!(&receiver, Value::Shared(object) if series(object.kind()).is_some());
        let function = if !known_record {
            Some(crate::object::attr::get(c, &receiver, "basic_root")?)
        } else {
            None
        };
        let n = super::lie8::rank(c, &receiver)?;
        if let Some(function) = function {
            if let Some((name, receiver)) = c.host.native_bound_operation(&function)?
                && let Some(series) = series(name)
            {
                return super::lie8::basic(c, &receiver, &Value::int(0), &n, series);
            }
            return c.host.call_object(&function, vec![Value::int(0), n]);
        }
        call_basic(c, &receiver, || Ok((Value::int(0), n)))
    },
)
.borrow_objects();
