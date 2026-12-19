//! Shared-table operations of `sympy.polys.matrices.sdm` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::NativeError;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{
    attr, base,
    class::{ClassAttrs, ClassSpec, Layout, Shape},
    dict, iter, slot,
};
use crate::op::{Op, Ty, pos};
use crate::raw_ops::{negate, remainder};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `__init__(self, elemsdict, shape, domain)`
pub static SDM_DUNDER_INIT: Op = Op::method(
    "SDM.__init__",
    "sympy.polys.matrices.sdm.SDM.__init__",
    "SDM",
    &[
        pos("self", Ty::Any),
        pos("elemsdict", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    sdm_dunder_init,
)
.borrow_objects();

fn sdm_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    base::call_super(
        c,
        &this,
        base::Base::Native(&CLASS),
        "__init__",
        vec![crate::object::copy::adopt_snapshot(c, a.value(1))?],
        vec![],
    )?;
    let shape = a.value(2);
    attr::set(c, &this, "shape", shape.clone())?;
    let dims = super::ddm_object10::unpack_shape(c, &shape)?;
    attr::set(c, &this, "rows", dims[0].clone())?;
    attr::set(c, &this, "cols", dims[1].clone())?;
    let dims = super::ddm_object10::unpack_shape(c, &shape)?;
    attr::set(c, &this, "domain", a.value(3))?;
    let rows = iter::of(c, &this)?;
    while let Some(i) = c.host.next_object(&rows)? {
        if !between(c, &Value::int(0), &i, &dims[0])? {
            return Err(bad_input(c, "Row out of range"));
        }
    }
    let values = attr::call(c, &this, "values", vec![])?;
    let rows = iter::of(c, &values)?;
    while let Some(row) = c.host.next_object(&rows)? {
        let columns = iter::of(c, &row)?;
        while let Some(j) = c.host.next_object(&columns)? {
            if !between(c, &Value::int(0), &j, &dims[1])? {
                return Err(bad_input(c, "Column out of range"));
            }
        }
    }
    Ok(Value::None)
}

/// `__str__(self)`
pub static SDM_DUNDER_STR: Op = Op::method(
    "SDM.__str__",
    "sympy.polys.matrices.sdm.SDM.__str__",
    "SDM",
    &[pos("self", Ty::Any)],
    Ty::Any,
    sdm_dunder_str,
)
.borrow_objects();

fn sdm_dunder_str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let rows = iter::of(c, &attr::call(c, &a.value(0), "items", vec![])?)?;
    let mut output = vec![];
    while let Some(item) = c.host.next_object(&rows)? {
        let [i, row] = super::ddm_object10::unpack_shape(c, &item)?;
        let entries = iter::of(c, &attr::call(c, &row, "items", vec![])?)?;
        let mut values = vec![];
        while let Some(item) = c.host.next_object(&entries)? {
            let [j, e] = super::ddm_object10::unpack_shape(c, &item)?;
            values.push(format!("{}: {}", c.host.to_str(&j)?, c.host.to_str(&e)?));
        }
        output.push(format!("{}: {{{}}}", c.host.to_str(&i)?, values.join(", ")));
    }
    Ok(Value::str(&format!("{{{}}}", output.join(", "))))
}

/// `__repr__(self)`
pub static SDM_DUNDER_REPR: Op = Op::method(
    "SDM.__repr__",
    "sympy.polys.matrices.sdm.SDM.__repr__",
    "SDM",
    &[pos("self", Ty::Any)],
    Ty::Any,
    sdm_dunder_repr,
)
.borrow_objects();

fn sdm_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let cls = attr::get(c, &base::type_of(c, &this)?, "__name__")?;
    let rows = base::call_on_class(
        c,
        base::Base::Named("builtins", "dict"),
        "__repr__",
        vec![this.clone()],
        vec![],
    )?;
    let shape = attr::get(c, &this, "shape")?;
    let domain = attr::get(c, &this, "domain")?;
    Ok(Value::str(&format!(
        "{}({}, {}, {})",
        c.host.to_str(&cls)?,
        c.host.to_str(&rows)?,
        c.host.to_str(&shape)?,
        c.host.to_str(&domain)?
    )))
}

crate::register_ops! {
    SDM_DUNDER_INIT,
    SDM_DUNDER_STR,
    SDM_DUNDER_REPR,
    SDM_SETITEM,
    SDM_NEW,
    SDM_APPLYFUNC,
}

/// `setitem(self, i, j, value)`
pub static SDM_SETITEM: Op = Op::method(
    "SDM.setitem",
    "sympy.polys.matrices.sdm.SDM.setitem",
    "SDM",
    &[
        pos("self", Ty::Any),
        pos("i", Ty::Any),
        pos("j", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    sdm_setitem,
)
.borrow_objects();

fn sdm_setitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let [m, n] = super::ddm_object10::unpack_shape(c, &attr::get(c, &this, "shape")?)?;
    let mut i = a.value(1);
    let mut j = a.value(2);
    if !between(c, &negate(c, &m)?, &i, &m)? || !between(c, &negate(c, &n)?, &j, &n)? {
        return Err(bela_core::Error::Index("index out of range".into()).into());
    }
    i = remainder(c, &i, &m)?;
    j = remainder(c, &j, &n)?;
    let value = a.value(3);
    if c.host.truthy(&value)? {
        let set = (|| {
            let row = slot::get_item(c, &this, &i)?;
            slot::set_item(c, &row, j.clone(), value.clone())
        })();
        match set {
            Ok(()) => {}
            Err(error) if c.host.is_key_error(&error) => {
                let row = owned();
                slot::set_item(c, &row, j, value)?;
                slot::set_item(c, &this, i, row)?;
            }
            Err(error) => return Err(error),
        }
    } else {
        let row = attr::call(c, &this, "get", vec![i.clone(), Value::None])?;
        if !c.host.same_object(&row, &Value::None) {
            match slot::del_item(c, &row, &j) {
                Ok(()) => {
                    if !c.host.truthy(&row)? {
                        slot::del_item(c, &this, &i)?;
                    }
                }
                Err(error) if c.host.is_key_error(&error) => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(Value::None)
}

/// `new(cls, sdm, shape, domain)`
pub static SDM_NEW: Op = Op::method(
    "SDM.new",
    "sympy.polys.matrices.sdm.SDM.new",
    "SDM",
    &[
        pos("cls", Ty::Any),
        pos("sdm", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    sdm_new,
)
.classmethod()
.borrow_objects();

fn sdm_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    base::construct(
        c,
        &a.value(0),
        vec![a.value(1), a.value(2), a.value(3)],
        vec![],
    )
}

/// `applyfunc(self, func, domain)`
pub static SDM_APPLYFUNC: Op = Op::method(
    "SDM.applyfunc",
    "sympy.polys.matrices.sdm.SDM.applyfunc",
    "SDM",
    &[
        pos("self", Ty::Any),
        pos("func", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    sdm_applyfunc,
)
.borrow_objects();

fn sdm_applyfunc(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let output = owned();
    let rows = iter::of(c, &attr::call(c, &this, "items", vec![])?)?;
    while let Some(pair) = c.host.next_object(&rows)? {
        let [i, row] = super::ddm_object10::unpack_shape(c, &pair)?;
        let entries = iter::of(c, &attr::call(c, &row, "items", vec![])?)?;
        let values = owned();
        while let Some(pair) = c.host.next_object(&entries)? {
            let [j, e] = super::ddm_object10::unpack_shape(c, &pair)?;
            let value = c.host.call_object(&a.value(1), vec![e])?;
            slot::set_item(c, &values, j, value)?;
        }
        slot::set_item(c, &output, i, values)?;
    }
    attr::call_lazy(c, &this, "new", || {
        Ok(vec![output, attr::get(c, &this, "shape")?, a.value(2)])
    })
}

const MODULE: &str = "sympy.polys.matrices.sdm";
fn owned() -> Value {
    Value::Shared(dict::new(dict::Flavor::Dict).object())
}
fn bad_input(c: &Ctx<'_>, message: &str) -> NativeError {
    NativeError::raised(
        c,
        "sympy.polys.matrices.exceptions",
        "DMBadInputError",
        vec![Value::str(message)],
    )
}
fn between(c: &Ctx<'_>, lo: &Value, value: &Value, hi: &Value) -> Result<bool> {
    Ok(c.host.truthy(&c.host.rich_compare("<=", lo, value)?)?
        && c.host.truthy(&c.host.rich_compare("<", value, hi)?)?)
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.matrices.sdm.SDM",
    name: "SDM",
    module: MODULE,
    properties: &[],
    methods: &[
        &super::matrix_traversal17::SDM_EXTRACT_SLICE,
        &super::matrix_traversal17::SDM_ITER_VALUES,
        &super::matrix_traversal17::SDM_ITER_ITEMS,
        &SDM_DUNDER_INIT,
        &SDM_DUNDER_STR,
        &SDM_DUNDER_REPR,
        &SDM_SETITEM,
        &SDM_NEW,
        &SDM_APPLYFUNC,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::DictSubclass,
    mro: &[],
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[
        ("__hash__", || Value::None),
        ("fmt", || Value::str("sparse")),
        ("is_DFM", || Value::Bool(false)),
        ("is_DDM", || Value::Bool(false)),
    ],
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_class_attrs! { ATTRS, }
