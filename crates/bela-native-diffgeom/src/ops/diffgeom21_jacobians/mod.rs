//! Source composition over shared Rust matrix calculus/substitution operations.
use crate::bind::Args;
use crate::object::{attr, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Result, Value};

pub static COORDSYSTEM_JACOBIAN: Op = Op::method(
    "CoordSystem.jacobian",
    "sympy.diffgeom.diffgeom.CoordSystem.jacobian",
    "CoordSystem",
    &[
        pos("self", Ty::Any),
        pos("sys", Ty::Any),
        opt("coordinates", Ty::Any, Lit::None),
    ],
    Ty::Any,
    jacobian,
)
.borrow_objects();
fn jacobian(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let transformed = attr::call(c, &a.value(0), "transform", vec![a.value(1)])?;
    // Resolve the bound matrix method before reading self.symbols.
    let method = if c.host.exports_containers() {
        Some(attr::get(c, &transformed, "jacobian")?)
    } else {
        None
    };
    let symbols = attr::get(c, &a.value(0), "symbols")?;
    let mut result = if let Some(method) = method {
        c.host.call_object(&method, vec![symbols])?
    } else {
        c.host
            .call_operation(c, crate::find("MatrixBase.jacobian").expect("registered N17 operation"), vec![transformed, symbols])?
    };
    if !c.host.same_object(&a.value(2), &Value::None) {
        let method = if c.host.exports_containers() {
            Some(attr::get(c, &result, "subs")?)
        } else {
            None
        };
        let symbols = attr::get(c, &a.value(0), "symbols")?;
        let left = iter::of(c, &symbols)?;
        let right = iter::of(c, &a.value(2))?;
        let mut pairs = Vec::new();
        while let Some(old) = c.host.next_object(&left)? {
            let Some(new) = c.host.next_object(&right)? else {
                break;
            };
            pairs.push(Value::Tuple(vec![old, new]));
        }
        result = if let Some(method) = method {
            c.host.call_object(&method, vec![Value::List(pairs)])?
        } else {
            c.host
                .call_operation(c, crate::find("MatrixBase.subs").expect("registered N17 operation"), vec![result, Value::List(pairs)])?
        };
    }
    Ok(result)
}

pub static COORDSYSTEM_JACOBIAN_DETERMINANT: Op = Op::method(
    "CoordSystem.jacobian_determinant",
    "sympy.diffgeom.diffgeom.CoordSystem.jacobian_determinant",
    "CoordSystem",
    &[
        pos("self", Ty::Any),
        pos("sys", Ty::Any),
        opt("coordinates", Ty::Any, Lit::None),
    ],
    Ty::Any,
    determinant,
)
.borrow_objects();
fn determinant(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = attr::call(c, &a.value(0), "jacobian", vec![a.value(1), a.value(2)])?;
    if c.host.exports_containers() {
        attr::call(c, &matrix, "det", vec![])
    } else {
        c.host
            .call_operation(c, crate::find("MatrixBase.det").expect("registered N17 operation"), vec![matrix])
    }
}
crate::register_ops! { COORDSYSTEM_JACOBIAN, COORDSYSTEM_JACOBIAN_DETERMINANT }
