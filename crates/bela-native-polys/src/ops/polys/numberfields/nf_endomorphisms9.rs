//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_morphism_support9::{MODULE, column, construct, get, is_class, items, method, set};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassSpec, Layout, Shape};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::Error;

/// `inner_endomorphism(self, multiplier)`
pub static ENDOMORPHISMRING_INNER_ENDOMORPHISM: Op = Op::method(
    "EndomorphismRing.inner_endomorphism",
    "sympy.polys.numberfields.modules.EndomorphismRing.inner_endomorphism",
    "EndomorphismRing",
    &[pos("self", Ty::Any), pos("multiplier", Ty::Any)],
    Ty::Any,
    endomorphismring_inner_endomorphism,
)
.borrow_objects();

fn endomorphismring_inner_endomorphism(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    construct(
        c,
        "InnerEndomorphism",
        vec![get(c, &a.value(0), "domain")?, a.value(1)],
        vec![],
    )
}

/// `represent(self, element)`
pub static ENDOMORPHISMRING_REPRESENT: Op = Op::method(
    "EndomorphismRing.represent",
    "sympy.polys.numberfields.modules.EndomorphismRing.represent",
    "EndomorphismRing",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    endomorphismring_represent,
)
.borrow_objects();

fn endomorphismring_represent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let element = a.value(1);
    if is_class(c, &element, "ModuleEndomorphism")?
        && crate::object::compare::equal(
            c,
            &get(c, &element, "domain")?,
            &get(c, &a.value(0), "domain")?,
        )?
    {
        let matrix = method(c, &element, "matrix", vec![])?;
        let shape = items(c, &get(c, &matrix, "shape")?)?;
        if shape.len() != 2 {
            return Err(Error::InvalidArgument("expected matrix shape".into()).into());
        }
        let n = &shape[1];
        if crate::object::compare::equal(c, n, &Value::int(0))? {
            return Ok(matrix);
        }
        let first = column(c, &matrix, Value::int(0))?;
        // Select vstack before evaluating the remaining column expressions.
        return super::nf_morphism_support9::method_lazy(c, &first, "vstack", || {
            let n = c.host.index_integer(n)?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C ssize_t".into())
            })?;
            (1..n).map(|j| column(c, &matrix, Value::int(j))).collect()
        });
    }
    Err(Error::NotImplemented(String::new()).into())
}

crate::register_ops! {
    ENDOMORPHISMRING_INNER_ENDOMORPHISM,
    ENDOMORPHISMRING_REPRESENT,
    ENDOMORPHISMRING_INIT,
}

/// `__init__(self, domain)`
pub static ENDOMORPHISMRING_INIT: Op = Op::method(
    "EndomorphismRing.__init__",
    "sympy.polys.numberfields.modules.EndomorphismRing.__init__",
    "EndomorphismRing",
    &[pos("self", Ty::Any), pos("domain", Ty::Any)],
    Ty::Any,
    endomorphismring_init,
)
.borrow_objects();

fn endomorphismring_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    set(c, &a.value(0), "domain", a.value(1))?;
    Ok(Value::None)
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.numberfields.modules.EndomorphismRing",
    name: "EndomorphismRing",
    module: MODULE,
    properties: &[],
    methods: &[
        &ENDOMORPHISMRING_INNER_ENDOMORPHISM,
        &ENDOMORPHISMRING_REPRESENT,
        &ENDOMORPHISMRING_INIT,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}
