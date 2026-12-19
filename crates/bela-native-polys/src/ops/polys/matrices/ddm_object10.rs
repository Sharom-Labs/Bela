//! Shared-table operations of `sympy.polys.matrices.ddm` and related.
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
    instance, iter, list, slot,
};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `applyfunc(self, func, domain)`
pub static DDM_APPLYFUNC: Op = Op::method(
    "DDM.applyfunc",
    "sympy.polys.matrices.ddm.DDM.applyfunc",
    "DDM",
    &[
        pos("self", Ty::Any),
        pos("func", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    ddm_applyfunc,
)
.borrow_objects();

fn ddm_applyfunc(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let outer = iter::of(c, &this)?;
    let mut rows = vec![];
    while let Some(row) = c.host.next_object(&outer)? {
        let inner = iter::of(c, &row)?;
        let mut values = vec![];
        if c.host.exports_containers() {
            // map owns callback StopIteration: it ends this row, not the
            // outer comprehension. It also retains the caller's callable.
            let mapped = c.host.mapping(&a.value(1), inner)?;
            let mapped = iter::of(c, &mapped)?;
            while let Some(value) = c.host.next_object(&mapped)? {
                values.push(value);
            }
        } else {
            while let Some(value) = c.host.next_object(&inner)? {
                values.push(c.host.call_object(&a.value(1), vec![value])?);
            }
        }
        rows.push(owned(values));
    }
    construct(c, || {
        Ok(vec![owned(rows), attr::get(c, &this, "shape")?, a.value(2)])
    })
}

/// `flat(self)`
pub static DDM_FLAT: Op = Op::method(
    "DDM.flat",
    "sympy.polys.matrices.ddm.DDM.flat",
    "DDM",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ddm_flat,
)
.borrow_objects();

fn ddm_flat(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let outer = iter::of(c, &a.value(0))?;
    let output = owned(vec![]);
    while let Some(row) = c.host.next_object(&outer)? {
        attr::call(c, &output, "extend", vec![row])?;
    }
    Ok(output)
}

/// `setitem(self, i, j, value)`
pub static DDM_SETITEM: Op = Op::method(
    "DDM.setitem",
    "sympy.polys.matrices.ddm.DDM.setitem",
    "DDM",
    &[
        pos("self", Ty::Any),
        pos("i", Ty::Any),
        pos("j", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    ddm_setitem,
)
.borrow_objects();

fn ddm_setitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let row = slot::get_item(c, &a.value(0), &a.value(1))?;
    slot::set_item(c, &row, a.value(2), a.value(3))?;
    Ok(Value::None)
}

crate::register_ops! {
    DDM_APPLYFUNC,
    DDM_FLAT,
    DDM_SETITEM,
    DDM_DUNDER_INIT,
    DDM_DUNDER_STR,
    DDM_DUNDER_REPR,
    DDM_DUNDER_EQ,
    DDM_DUNDER_NE,
}

/// `__init__(self, rowslist, shape, domain)`
pub static DDM_DUNDER_INIT: Op = Op::method(
    "DDM.__init__",
    "sympy.polys.matrices.ddm.DDM.__init__",
    "DDM",
    &[
        pos("self", Ty::Any),
        pos("rowslist", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    ddm_dunder_init,
)
.borrow_objects();

fn ddm_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    use bela_polys::matrices::ddm::construction::{DenseRowsError, prepare_rows};
    let plan =
        prepare_rows(&RowsHost(c), &a.value(1), &a.value(2)).map_err(|error| match error {
            DenseRowsError::Protocol(error) => error,
            DenseRowsError::BadInput(message) => bad_input(c, message),
        })?;
    let dimensions = plan.shape;
    base::call_super(
        c,
        &this,
        base::Base::Native(&CLASS),
        "__init__",
        vec![owned(plan.rows)],
        vec![],
    )?;
    attr::set(c, &this, "shape", Value::Tuple(dimensions.to_vec()))?;
    attr::set(c, &this, "rows", dimensions[0].clone())?;
    attr::set(c, &this, "cols", dimensions[1].clone())?;
    attr::set(c, &this, "domain", a.value(3))?;
    Ok(Value::None)
}

/// `__str__(self)`
pub static DDM_DUNDER_STR: Op = Op::method(
    "DDM.__str__",
    "sympy.polys.matrices.ddm.DDM.__str__",
    "DDM",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ddm_dunder_str,
)
.borrow_objects();

fn ddm_dunder_str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let outer = iter::of(c, &a.value(0))?;
    let mut rows = vec![];
    while let Some(row) = c.host.next_object(&outer)? {
        let inner = iter::of(c, &row)?;
        let mut entries = vec![];
        if c.host.exports_containers() {
            let str_class = c
                .host
                .module_value("builtins", "str", Value::Builtin("str"))?;
            let mapped = c.host.mapping(&str_class, inner)?;
            let mapped = iter::of(c, &mapped)?;
            while let Some(value) = c.host.next_object(&mapped)? {
                entries.push(c.host.to_str(&value)?);
            }
        } else {
            while let Some(value) = c.host.next_object(&inner)? {
                entries.push(c.host.to_str(&value)?);
            }
        }
        rows.push(format!("[{}]", entries.join(", ")));
    }
    Ok(Value::str(&format!("[{}]", rows.join(", "))))
}

/// `__repr__(self)`
pub static DDM_DUNDER_REPR: Op = Op::method(
    "DDM.__repr__",
    "sympy.polys.matrices.ddm.DDM.__repr__",
    "DDM",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ddm_dunder_repr,
)
.borrow_objects();

fn ddm_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let cls = attr::get(c, &base::type_of(c, &this)?, "__name__")?;
    let rows = base::call_on_class(
        c,
        base::Base::Named("builtins", "list"),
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

const MODULE: &str = "sympy.polys.matrices.ddm";
fn owned(values: Vec<Value>) -> Value {
    Value::Shared(list::new(values).object())
}
fn bad_input(c: &Ctx<'_>, message: &str) -> NativeError {
    NativeError::raised(
        c,
        "sympy.polys.matrices.exceptions",
        "DMBadInputError",
        vec![Value::str(message)],
    )
}
struct RowsHost<'a, 'ctx>(&'a Ctx<'ctx>);

impl bela_polys::matrices::ddm::construction::DenseRowsHost for RowsHost<'_, '_> {
    type Value = Value;
    type Iter = Value;
    type Error = NativeError;

    fn is_list(&self, value: &Value, exact: bool) -> Result<bool> {
        is_list(self.0, value, exact)
    }
    fn iter(&self, value: &Value) -> Result<Value> {
        iter::of(self.0, value)
    }
    fn next(&self, iterator: &mut Value) -> Result<Option<Value>> {
        self.0.host.next_object(iterator)
    }
    fn unpack_pair(&self, value: &Value) -> Result<[Value; 2]> {
        unpack_shape(self.0, value)
    }
    fn len(&self, value: &Value) -> Result<usize> {
        slot::len(self.0, value)
    }
    fn length_unequal(&self, length: usize, dimension: &Value) -> Result<bool> {
        let comparison = self
            .0
            .host
            .rich_compare("!=", &Value::int(length as i64), dimension)?;
        self.0.host.truthy(&comparison)
    }
    fn copy_list(&self, value: Value) -> Result<Value> {
        match value {
            Value::List(values) => Ok(owned(values)),
            other => attr::call(self.0, &other, "copy", vec![]),
        }
    }
}

fn is_list(c: &Ctx<'_>, v: &Value, exact: bool) -> Result<bool> {
    if c.host.exports_containers() {
        let cls = c
            .host
            .module_value("builtins", "list", Value::Builtin("list"))?;
        return if exact {
            Ok(c.host.same_object(&base::type_of(c, v)?, &cls))
        } else {
            c.host.instance_of(v, &cls)
        };
    }
    if matches!(v, Value::List(_)) || list::of(v).is_some() {
        return Ok(true);
    }
    Ok(!exact
        && instance::base(v)?
            .as_ref()
            .is_some_and(|base| list::of(base).is_some()))
}
pub fn unpack_shape(c: &Ctx<'_>, shape: &Value) -> Result<[Value; 2]> {
    let exact_length = if let Some(items) = c.host.exact_unpack_items(shape)? {
        Some(items.len())
    } else if c.host.exports_containers() {
        let dict = c
            .host
            .module_value("builtins", "dict", Value::Builtin("dict"))?;
        if c.host.same_object(&base::type_of(c, shape)?, &dict) {
            Some(c.host.sequence_len(shape)?)
        } else {
            None
        }
    } else if let Some(state) = list::of(shape) {
        Some(list::len(&state)?)
    } else if let Value::Dict(items) = shape {
        Some(items.len())
    } else if let Some(state) = crate::object::dict::of(shape) {
        if crate::object::dict::flavor(&state)? == crate::object::dict::Flavor::Dict {
            Some(crate::object::dict::len(c, &state)?)
        } else {
            None
        }
    } else {
        None
    };
    let iterator = c.host.unpack_iterator(shape)?;
    let mut parts = vec![];
    for _ in 0..3 {
        match c.host.next_object(&iterator)? {
            Some(value) => parts.push(value),
            None => break,
        }
    }
    if parts.len() != 2 {
        return Err(Error::InvalidArgument(if parts.len() > 2 {
            if c.host.cpython_minor() >= 14
                && let Some(n) = exact_length
            {
                format!("too many values to unpack (expected 2, got {n})")
            } else {
                "too many values to unpack (expected 2)".into()
            }
        } else {
            format!(
                "not enough values to unpack (expected 2, got {})",
                parts.len()
            )
        })
        .into());
    }
    Ok([parts.remove(0), parts.remove(0)])
}
fn construct(c: &Ctx<'_>, args: impl FnOnce() -> Result<Vec<Value>>) -> Result<Value> {
    let cls = base::global_value(c, MODULE, "DDM", Value::ClassIdentity(CLASS.identity()))?;
    base::construct(c, &cls, args()?, vec![])
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.matrices.ddm.DDM",
    name: "DDM",
    module: MODULE,
    properties: &[],
    methods: &[
        &super::matrix_traversal17::DDM_EXTRACT_SLICE,
        &super::matrix_traversal17::DDM_FLATITER,
        &super::matrix_traversal17::DDM_ITER_VALUES,
        &super::matrix_traversal17::DDM_ITER_ITEMS,
        &DDM_APPLYFUNC,
        &DDM_FLAT,
        &DDM_SETITEM,
        &DDM_DUNDER_INIT,
        &DDM_DUNDER_STR,
        &DDM_DUNDER_REPR,
        &DDM_DUNDER_EQ,
        &DDM_DUNDER_NE,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::ListSubclass,
    mro: &[],
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[
        ("__hash__", || Value::None),
        ("fmt", || Value::str("dense")),
        ("is_DFM", || Value::Bool(false)),
        ("is_DDM", || Value::Bool(true)),
    ],
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_class_attrs! { ATTRS, }

/// `__eq__(self, other)`
pub static DDM_DUNDER_EQ: Op = Op::method(
    "DDM.__eq__",
    "sympy.polys.matrices.ddm.DDM.__eq__",
    "DDM",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    ddm_dunder_eq,
)
.borrow_objects();

fn ddm_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    let ours = if c.host.exports_containers() {
        let cls = base::global_value(c, MODULE, "DDM", Value::ClassIdentity(CLASS.identity()))?;
        c.host.instance_of(&other, &cls)?
    } else if let Some(state) = instance::of(&other) {
        crate::object::class::mro(instance::spec(&state)?).any(|s| std::ptr::eq(s, &CLASS))
    } else {
        false
    };
    if !ours {
        return Ok(Value::Bool(false));
    }
    let same = if c.host.exports_containers() {
        base::call_super(
            c,
            &this,
            base::Base::Native(&CLASS),
            "__eq__",
            vec![other.clone()],
            vec![],
        )?
    } else {
        let left = instance::base(&this)?.unwrap_or(this.clone());
        let right = instance::base(&other)?.unwrap_or(other.clone());
        crate::object::compare::rich_equal(c, &left, &right)?
    };
    if !c.host.truthy(&same)? {
        return Ok(same);
    }
    c.host.rich_compare(
        "==",
        &attr::get(c, &this, "domain")?,
        &attr::get(c, &other, "domain")?,
    )
}

/// `__ne__(self, other)`
pub static DDM_DUNDER_NE: Op = Op::method(
    "DDM.__ne__",
    "sympy.polys.matrices.ddm.DDM.__ne__",
    "DDM",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    ddm_dunder_ne,
)
.borrow_objects();

fn ddm_dunder_ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = attr::call(c, &a.value(0), "__eq__", vec![a.value(1)])?;
    Ok(Value::Bool(!c.host.truthy(&value)?))
}
