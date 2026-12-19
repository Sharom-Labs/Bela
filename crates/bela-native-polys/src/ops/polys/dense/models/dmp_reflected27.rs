//! Shared-table operations of `sympy.polys.polyclasses` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `__rtruediv__(f, g)`
pub static DMP_DUNDER_RTRUEDIV: Op = Op::method(
    "DMP.__rtruediv__",
    "sympy.polys.polyclasses.DMP.__rtruediv__",
    "DMP",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmp_dunder_rtruediv,
)
.borrow_objects();

fn dmp_dunder_rtruediv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let g = a.value(1);
    let predicate = base::global_value(
        c,
        "sympy.polys.polyclasses",
        "isinstance",
        Value::Builtin("isinstance"),
    )?;
    let class = base::global_value(
        c,
        "sympy.polys.polyclasses",
        "DMP",
        Value::Class("DMP".into()),
    )?;
    let polynomial = if matches!(predicate, Value::Builtin("isinstance")) {
        c.host.instance_of(&g, &class)?
    } else {
        c.truthy(&base::construct(
            c,
            &predicate,
            vec![g.clone(), class],
            vec![],
        )?)?
    };
    if polynomial {
        return attr::call(c, &g, "exquo", vec![f]);
    }
    let result = (|| {
        let one = attr::call(c, &f, "_one", vec![])?;
        let product = attr::call(c, &one, "mul_ground", vec![g])?;
        attr::call(c, &product, "exquo", vec![f])
    })();
    match result {
        Err(e) if c.host.is_coercion_error(&e) => Ok(Value::NotImplemented),
        result => result,
    }
}

crate::register_ops! {
    DMP_DUNDER_RTRUEDIV,
    DMP_ONE,
    DMP_PYTHON_ONE,
}

/// `_one(f)`
pub static DMP_ONE: Op = Op::method(
    "DMP._one",
    "sympy.polys.polyclasses.DMP._one",
    "DMP",
    &[pos("f", Ty::Any)],
    Ty::Any,
    dmp_one,
)
.borrow_objects();

fn dmp_one(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Err(Error::NotImplemented(String::new()).into())
}

/// `_one(f)`
pub static DMP_PYTHON_ONE: Op = Op::method(
    "DMP_Python._one",
    "sympy.polys.polyclasses.DMP_Python._one",
    "DMP_Python",
    &[pos("f", Ty::Any)],
    Ty::Any,
    dmp_python_one,
)
.borrow_objects();

fn dmp_python_one(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    attr::call_lazy(c, &f, "one", || {
        Ok(vec![attr::get(c, &f, "lev")?, attr::get(c, &f, "dom")?])
    })
}
