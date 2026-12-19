//! Engine-owned Cartan state: scalar field access through either runtime view.
use crate::op::pos;
pub use crate::raw_ops::{binary, operand};
use crate::{Ctx, Op, Result, Ty, Value};
use bela_liealgebras::CartanType;
use bela_liealgebras::Series;

macro_rules! fields {
    ($($id:ident, $name:literal, $field:literal, $alias:expr;)*) => {$ (
        pub static $id: Op = Op::method(concat!("Standard_Cartan.", $name),
            concat!("sympy.liealgebras.cartan_type.Standard_Cartan.", $name),
            "Standard_Cartan", &[pos("self", Ty::Any)], Ty::Any,
            |c, a| {
                field(c, &a.value(0), $field)
            }).borrow_objects().instance_field($alias);
    )*};
}
fields! {
    RANK, "rank", "n", None;
    SERIES, "series", "series", Some("series");
}

fn field(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    crate::object::attr::get(c, value, name)
}

/// Project data only when the actual arithmetic slot is the default slot.
/// A user replacement remains opaque for the genuine runtime callback.

macro_rules! dimensions {
    ($($id:ident, $owner:literal, $module:literal;)*) => {$ (
        pub static $id: Op = Op::method(concat!($owner, ".dimension"),
            concat!("sympy.liealgebras.", $module, ".", $owner, ".dimension"),
            $owner, &[pos("self", Ty::Any)], Ty::Any,
            |c, a| field(c, &a.value(0), "n")).borrow_objects();
    )*};
}
dimensions! {
    B_DIMENSION, "TypeB", "type_b";
    C_DIMENSION, "TypeC", "type_c";
    D_DIMENSION, "TypeD", "type_d";
}

macro_rules! constants {
    ($($id:ident, $owner:literal, $module:literal, $series:ident, $n:literal, $method:ident;)*) => {$ (
        pub static $id: Op = Op::method(concat!($owner, ".", stringify!($method)),
            concat!("sympy.liealgebras.", $module, ".", $owner, ".", stringify!($method)),
            $owner, &[pos("self", Ty::Any)], Ty::Any,
            |_c, _a| {
                let ct = CartanType { series: Series::$series, n: $n };
                Ok(scalar(ct.$method().into()))
            }).borrow_objects();
    )*};
}
fn scalar(n: bela_liealgebras::Scalar) -> Value {
    match n {
        bela_liealgebras::Scalar::Int(n) => Value::Int(n.into()),
        bela_liealgebras::Scalar::Float(n) => Value::Float(n),
        bela_liealgebras::Scalar::Rational(_, _) => unreachable!("count is not a rational"),
    }
}
constants! {
    E_DIMENSION, "TypeE", "type_e", E, 6, dimension;
    F_DIMENSION, "TypeF", "type_f", F, 4, dimension;
    G_DIMENSION, "TypeG", "type_g", G, 2, dimension;
    F_BASIS, "TypeF", "type_f", F, 4, basis;
    F_ROOTS, "TypeF", "type_f", F, 4, roots;
    G_BASIS, "TypeG", "type_g", G, 2, basis;
    G_ROOTS, "TypeG", "type_g", G, 2, roots;
}
macro_rules! exceptional {
    ($($id:ident, $method:ident;)*) => {$ (
        pub static $id: Op = Op::method(concat!("TypeE.", stringify!($method)),
            concat!("sympy.liealgebras.type_e.TypeE.", stringify!($method)),
            "TypeE", &[pos("self", Ty::Any)], Ty::Any,
            |c, a| {
                let n = field(c, &a.value(0), "n")?;
                let data = operand(c, &n, "__eq__")?;
                for candidate in [6, 7, 8] {
                    let other = Value::Int(candidate.into());
                    let equal = match &data {
                        Some(data) => crate::context::native_eq(data, &other),
                        None => {
                            let result = c.host.runtime_equal(&n, &other)?.ok_or_else(||
                                bela_core::Error::Unsupported("runtime Cartan rank equality".into()))?;
                            c.host.truthy(&result)?
                        },
                    };
                    if equal {
                        let ct = CartanType { series: Series::E, n: candidate };
                        return Ok(scalar(ct.$method().into()));
                    }
                }
                Ok(Value::None)
            }).borrow_objects();
    )*};
}
exceptional! { E_BASIS, basis; E_ROOTS, roots; }

fn square(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let Some(data) = operand(c, value, "__pow__")? else {
        return c
            .host
            .binary_object("**", value, &Value::int(2))?
            .ok_or_else(|| {
                bela_core::Error::Unsupported("runtime Cartan rank power".into()).into()
            });
    };
    match data {
        Value::Expr(e) => Ok(Value::Expr(if bela_core::parameters::evaluate() {
            c.core.pow(&e, &c.core.integer(2))?
        } else {
            c.core.pow_unevaluated(&e, &c.core.integer(2))?
        })),
        Value::Float(number) => {
            let result = number.powf(2.0);
            if number.is_finite() && result.is_infinite() {
                let message = if cfg!(windows) {
                    "Result too large".to_string()
                } else {
                    let error = std::io::Error::from_raw_os_error(34).to_string();
                    error.trim_end_matches(" (os error 34)").to_string()
                };
                return Err(bela_core::Error::Overflow(format!("(34, '{message}')")).into());
            }
            Ok(Value::Float(result))
        }
        Value::Int(_) | Value::Bool(_) => binary(c, crate::Arith::Mul, &data, &data),
        _ => Err(bela_core::Error::Type(format!(
            "unsupported operand type(s) for ** or pow(): '{}' and 'int'",
            crate::Host::type_name(&crate::NativeHost, &data)
        ))
        .into()),
    }
}
fn half(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let Some(data) = operand(c, value, "__truediv__")? else {
        return c
            .host
            .binary_object("/", value, &Value::int(2))?
            .ok_or_else(|| {
                bela_core::Error::Unsupported("runtime Cartan rank division".into()).into()
            });
    };
    match data {
        Value::Expr(e) => Ok(Value::Expr(if bela_core::parameters::evaluate() {
            c.core.div(&e, &c.core.integer(2))?
        } else {
            let inverse = c
                .core
                .pow_unevaluated(&c.core.integer(2), &c.core.integer(-1))?;
            c.core.mul_unevaluated(vec![e, inverse])?
        })),
        Value::Int(n) => {
            use num_traits::ToPrimitive;
            let result = num_rational::BigRational::new(n.to_big(), 2.into())
                .to_f64()
                .filter(|value| value.is_finite())
                .ok_or_else(|| {
                    bela_core::Error::Overflow(
                        "integer division result too large for a float".into(),
                    )
                })?;
            Ok(Value::Float(result))
        }
        Value::Bool(n) => Ok(Value::Float(if n { 0.5 } else { 0.0 })),
        Value::Float(n) => Ok(Value::Float(n / 2.0)),
        _ => Err(bela_core::Error::Type(format!(
            "unsupported operand type(s) for /: '{}' and 'int'",
            crate::Host::type_name(&crate::NativeHost, &data)
        ))
        .into()),
    }
}
fn classical(c: &Ctx<'_>, series: Series, method: &str, value: &Value) -> Result<Value> {
    let n = field(c, value, "n")?;
    let data = c.host.primitive_value(&n)?;
    // Existing kernels cover the ordinary integral receiver without the
    // unchecked i64 products overflowing. Larger/live non-integral fields use
    // the same scalar formulas over the existing unbounded arithmetic kernel.
    let small = match &data {
        Some(Value::Int(n)) => n.to_i64().filter(|n| n.unsigned_abs() <= 1_000_000_000),
        Some(Value::Bool(n)) => Some(i64::from(*n)),
        _ => None,
    };
    if let Some(n) = small {
        let ct = CartanType { series, n };
        let result = match method {
            "dimension" => scalar(ct.dimension().into()),
            "roots" => scalar(ct.roots().into()),
            "basis" => scalar(ct.basis()),
            "lie_algebra" => Value::str(&ct.lie_algebra().expect("classical series")),
            _ => unreachable!(),
        };
        return if let Value::Float(number) = result {
            c.host.float_value(number)
        } else {
            Ok(result)
        };
    }
    use crate::Arith::{Add, Mul, Sub};
    let one = Value::int(1);
    let two = Value::int(2);
    let result = match (series, method) {
        (Series::A, "dimension" | "lie_algebra") => binary(c, Add, &n, &one)?,
        (Series::A, "roots") => binary(c, Mul, &n, &binary(c, Add, &n, &one)?)?,
        (Series::A, "basis") => binary(c, Sub, &square(c, &n)?, &one)?,
        (Series::B | Series::C, "roots") => binary(c, Mul, &two, &square(c, &n)?)?,
        (Series::B, "basis") => half(c, &binary(c, Sub, &square(c, &n)?, &n)?)?,
        (Series::D, "basis") => half(c, &binary(c, Mul, &n, &binary(c, Sub, &n, &one)?)?)?,
        (Series::D, "roots") => binary(
            c,
            Mul,
            &binary(c, Mul, &two, &n)?,
            &binary(c, Sub, &n, &one)?,
        )?,
        (Series::C, "basis") => binary(
            c,
            Mul,
            &n,
            &binary(c, Add, &binary(c, Mul, &two, &n)?, &one)?,
        )?,
        (_, "lie_algebra") => binary(c, Mul, &two, &n)?,
        _ => unreachable!(),
    };
    let result = if let Value::Float(number) = result {
        c.host.float_value(number)?
    } else {
        result
    };
    if method == "lie_algebra" {
        let prefix = match series {
            Series::A => "su",
            Series::C => "sp",
            _ => "so",
        };
        return Ok(Value::str(&format!(
            "{prefix}({})",
            c.host.to_str(&result)?
        )));
    }
    Ok(result)
}
macro_rules! classical {
    ($($id:ident, $owner:literal, $module:literal, $series:ident, $method:ident;)*) => {$ (
        pub static $id: Op = Op::method(concat!($owner, ".", stringify!($method)),
            concat!("sympy.liealgebras.", $module, ".", $owner, ".", stringify!($method)),
            $owner, &[pos("self", Ty::Any)], Ty::Any,
            |c, a| classical(c, Series::$series, stringify!($method), &a.value(0))).borrow_objects();
    )*};
}
classical! {
    A_DIMENSION, "TypeA", "type_a", A, dimension;
    A_ROOTS, "TypeA", "type_a", A, roots;
    A_BASIS, "TypeA", "type_a", A, basis;
    B_BASIS, "TypeB", "type_b", B, basis;
    D_BASIS, "TypeD", "type_d", D, basis;
    B_ROOTS, "TypeB", "type_b", B, roots;
    C_ROOTS, "TypeC", "type_c", C, roots;
    D_ROOTS, "TypeD", "type_d", D, roots;
    C_BASIS, "TypeC", "type_c", C, basis;
    A_LIE_ALGEBRA, "TypeA", "type_a", A, lie_algebra;
    B_LIE_ALGEBRA, "TypeB", "type_b", B, lie_algebra;
    C_LIE_ALGEBRA, "TypeC", "type_c", C, lie_algebra;
    D_LIE_ALGEBRA, "TypeD", "type_d", D, lie_algebra;
}

pub static G_SIMPLE_ROOT: Op = Op::method(
    "TypeG.simple_root",
    "sympy.liealgebras.type_g.TypeG.simple_root",
    "TypeG",
    &[pos("self", Ty::Any), pos("i", Ty::Any)],
    Ty::Any,
    |c, a| {
        let index = a.value(1);
        let one = Value::int(1);
        let equal = match operand(c, &index, "__eq__")? {
            Some(data) => crate::context::native_eq(&data, &one),
            None => {
                let result = c.host.runtime_equal(&index, &one)?.ok_or_else(|| {
                    bela_core::Error::Unsupported("runtime simple-root equality".into())
                })?;
                c.host.truthy(&result)?
            }
        };
        let ct = CartanType {
            series: Series::G,
            n: 2,
        };
        let root = ct
            .simple_root(if equal { 1 } else { 2 })
            .expect("fixed G roots")
            .expect("fixed G root");
        Ok(Value::List(root.into_iter().map(scalar).collect()))
    },
)
.borrow_objects();

pub static G_POSITIVE_ROOTS: Op = Op::method(
    "TypeG.positive_roots",
    "sympy.liealgebras.type_g.TypeG.positive_roots",
    "TypeG",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |_c, _a| {
        static ROOTS: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
        // The engine's immutable data are cached, not the returned containers:
        // Value::clone recursively copies every dict/list allocation.
        Ok(ROOTS
            .get_or_init(|| {
                let ct = CartanType {
                    series: Series::G,
                    n: 2,
                };
                Value::Dict(
                    ct.positive_roots()
                        .into_iter()
                        .enumerate()
                        .map(|(i, root)| {
                            (
                                Value::int(i as i64 + 1),
                                Value::List(root.into_iter().map(scalar).collect()),
                            )
                        })
                        .collect(),
                )
            })
            .clone())
    },
)
.borrow_objects();
