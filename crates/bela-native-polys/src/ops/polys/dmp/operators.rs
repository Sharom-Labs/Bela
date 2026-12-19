//! Operand selection and reflected-operation results belong to common policy.
//! Runtime hooks only snapshot known storage and invoke actual user replacements.
use super::{algebra, ground};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

pub fn invoke(
    ctx: &Ctx<'_>,
    f: &Value,
    op: &'static Op,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let name = op.name.rsplit('.').next().unwrap();
    if ctx.host.overrides(f, name) {
        return ctx.host.call_method_preserving(f, name, args, kwargs);
    }
    let f = ctx
        .host
        .dense_polynomial_snapshot(f)?
        .ok_or_else(|| Error::Type("dense polynomial expected".into()))?;
    let mut values = vec![Value::DensePolynomial(f)];
    for arg in args {
        values.push(match ctx.host.dense_polynomial_snapshot(&arg)? {
            Some(g) => Value::DensePolynomial(g),
            None => arg,
        });
    }
    op.run(ctx, &crate::bind(op, values, kwargs)?)
}

/// PRIVATE_FUNCTIONS: invoke the actual source descriptor, preserving caller
/// overrides, unbound receivers and result/exception identity.
fn method(ctx: &Ctx<'_>, f: &Value, op: &'static Op, g: Value) -> Result<Value> {
    crate::object::attr::call(ctx, f, op.short_name(), vec![g])
}

fn binary(
    ctx: &Ctx<'_>,
    f: Value,
    g: Value,
    polynomial: &'static Op,
    scalar: &'static Op,
    floor: bool,
) -> Result<Value> {
    let dmp =
        ctx.host
            .module_value("sympy.polys.polyclasses", "DMP", Value::Class("DMP".into()))?;
    if ctx.host.instance_of(&g, &dmp)? {
        return method(ctx, &f, polynomial, g);
    }
    match method(ctx, &f, scalar, g) {
        Err(error)
            if if floor {
                ctx.host.is_type_error(&error)
            } else {
                ctx.host.is_coercion_error(&error)
            } =>
        {
            Ok(Value::NotImplemented)
        }
        result => result,
    }
}

macro_rules! operator {
    ($id:ident, $name:literal, $poly:expr, $scalar:expr, $floor:expr) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any), pos("g", Ty::Any)],
            Ty::Any,
            |ctx, a| binary(ctx, a.value(0), a.value(1), $poly, $scalar, $floor),
        )
        .borrow_objects();
    };
}
operator!(ADD, "__add__", &super::ADD, &ground::ADD, false);
operator!(SUB, "__sub__", &super::SUB, &ground::SUB, false);
operator!(MUL, "__mul__", &super::MUL, &ground::MUL, false);
// Pinned DMP deliberately uses mul_ground here, not division. Preserve it.
operator!(
    TRUE_DIV,
    "__truediv__",
    &algebra::EXQUO,
    &ground::MUL,
    false
);
operator!(FLOOR_DIV, "__floordiv__", &algebra::QUO, &ground::QUO, true);

macro_rules! reflected {
    ($id:ident, $name:literal, $op:ident) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any), pos("g", Ty::Any)],
            Ty::Any,
            |ctx, a| method(ctx, &a.value(0), &$op, a.value(1)),
        )
        .borrow_objects();
    };
}
reflected!(RADD, "__radd__", ADD);
reflected!(RMUL, "__rmul__", MUL);
