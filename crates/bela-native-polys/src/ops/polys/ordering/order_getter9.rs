//! The source ordering index selector uses ordinary dict-layout state.
use crate::bind::Args;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

const MODULE: &str = "sympy.polys.orderings";
pub static INIT: Op = Op::method(
    "_ItemGetter.__init__",
    "sympy.polys.orderings._ItemGetter.__init__",
    "_ItemGetter",
    &[pos("self", Ty::Any), pos("seq", Ty::Any)],
    Ty::Any,
    |c: &Ctx<'_>, a: &Args| {
        let seq = if c.host.exports_containers() {
            c.host.tuple_value(&a.value(1))?
        } else {
            Value::Tuple(iter::items(c, &a.value(1))?)
        };
        attr::set(c, &a.value(0), "seq", seq)?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static CALL: Op = Op::method(
    "_ItemGetter.__call__",
    "sympy.polys.orderings._ItemGetter.__call__",
    "_ItemGetter",
    &[pos("self", Ty::Any), pos("m", Ty::Any)],
    Ty::Any,
    |c: &Ctx<'_>, a: &Args| {
        let seq = attr::get(c, &a.value(0), "seq")?;
        let indexes = iter::of(c, &seq)?;
        let mut out = vec![];
        while let Some(index) = c.host.next_object(&indexes)? {
            out.push(slot::get_item(c, &a.value(1), &index)?);
        }
        c.host.tuple_value(&Value::Tuple(out))
    },
)
.borrow_objects();
pub static EQ: Op = Op::method(
    "_ItemGetter.__eq__",
    "sympy.polys.orderings._ItemGetter.__eq__",
    "_ItemGetter",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c: &Ctx<'_>, a: &Args| {
        let cls = base::global_value(
            c,
            MODULE,
            "_ItemGetter",
            Value::ClassIdentity(CLASS.identity()),
        )?;
        let matches = if c.host.exports_containers() {
            c.host.instance_of(&a.value(1), &cls)?
        } else if let Some(state) = crate::object::instance::of(&a.value(1)) {
            let spec = crate::object::instance::spec(&state)?;
            crate::object::class::mro(spec).any(|base| std::ptr::eq(base, &CLASS))
        } else {
            false
        };
        if !matches {
            return Ok(Value::Bool(false));
        }
        c.host.rich_compare(
            "==",
            &attr::get(c, &a.value(0), "seq")?,
            &attr::get(c, &a.value(1), "seq")?,
        )
    },
)
.borrow_objects();
crate::register_ops! { INIT, CALL, EQ, }
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.orderings._ItemGetter",
    name: "_ItemGetter",
    module: MODULE,
    properties: &[],
    methods: &[&INIT, &CALL, &EQ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[],
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }

static DEFAULTS: crate::object::class::ClassAttrs = crate::object::class::ClassAttrs {
    class: &CLASS,
    attrs: &[("__hash__", || Value::None)],
};
crate::register_class_attrs! { DEFAULTS, }
