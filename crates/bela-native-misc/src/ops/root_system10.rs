//! Root enumeration and root addition over the caller's live Cartan child.
use crate::object::{attr, base, iter, slot};
use crate::{Args, Ctx, Op, Result, Ty, Value, op::pos};
use bela_core::Error;

pub const MODULE: &str = "sympy.liealgebras.root_system";

pub static ROOTSYSTEM_ADD_AS_ROOTS: Op = Op::method(
    "RootSystem.add_as_roots",
    "sympy.liealgebras.root_system.RootSystem.add_as_roots",
    "RootSystem",
    &[
        pos("self", Ty::Any),
        pos("root1", Ty::Any),
        pos("root2", Ty::Any),
    ],
    Ty::Any,
    add_as_roots,
)
.borrow_objects();

pub fn add_as_roots(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let alpha = attr::call(c, &a.value(0), "all_roots", vec![])?;
    let newroot = crate::container_protocol::zip_map(c, &a.value(1), &a.value(2), |x, y| {
        crate::raw_ops::binary(c, crate::Arith::Add, &x, &y)
    })?;
    let newroot = retain(c, newroot)?;
    let values = attr::call(c, &alpha, "values", vec![])?;
    if slot::contains(c, &values, &newroot)? {
        Ok(newroot)
    } else {
        Ok(Value::str("The sum of these two roots is not a root"))
    }
}

pub static ROOTSYSTEM_ALL_ROOTS: Op = Op::method(
    "RootSystem.all_roots",
    "sympy.liealgebras.root_system.RootSystem.all_roots",
    "RootSystem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    all_roots,
)
.borrow_objects();

pub fn retain(c: &Ctx<'_>, value: Value) -> Result<Value> {
    crate::object::copy::adopt_snapshot(c, c.host.adopt(&value)?)
}

pub fn maximum(c: &Ctx<'_>, keys: &Value) -> Result<Value> {
    let iterator = iter::of(c, keys)?;
    let mut largest = c.host.next_object(&iterator)?.ok_or_else(|| {
        Error::InvalidArgument(if c.host.cpython_minor() >= 14 {
            "max() iterable argument is empty".into()
        } else {
            "max() arg is an empty sequence".into()
        })
    })?;
    while let Some(key) = c.host.next_object(&iterator)? {
        if c.truthy(&c.host.rich_compare(">", &key, &largest)?)? {
            largest = key;
        }
    }
    Ok(largest)
}

pub fn all_roots(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let child = attr::get(c, &a.value(0), "cartan_type")?;
    let alpha = attr::call(c, &child, "positive_roots", vec![])?;
    let alpha = retain(c, alpha)?;
    let view = attr::call(c, &alpha, "keys", vec![])?;
    let list = base::global_value(c, MODULE, "list", Value::Builtin("list"))?;
    let keys = if matches!(list, Value::Builtin("list")) {
        retain(c, Value::List(iter::items(c, &view)?))?
    } else {
        c.host.call_kw_preserving(&list, vec![view], vec![])?
    };
    let max = base::global_value(c, MODULE, "max", Value::Builtin("max"))?;
    let mut k = if matches!(max, Value::Builtin("max")) {
        maximum(c, &keys)?
    } else {
        c.host
            .call_kw_preserving(&max, vec![keys.clone()], vec![])?
    };
    let iterator = iter::of(c, &keys)?;
    // Python keeps these loop locals alive until their next assignment.
    let mut root = None;
    let mut newroot = None;
    while let Some(key) = c.host.next_object(&iterator)? {
        let one = Value::int(1);
        k = match c.host.inplace_operator("+", &k, &one)? {
            Some(value) => value,
            None => crate::raw_ops::binary(c, crate::Arith::Add, &k, &one)?,
        };
        let root = root.insert(slot::get_item(c, &alpha, &key)?);
        let roots = iter::of(c, root)?;
        let mut negatives = Vec::new();
        while let Some(value) = c.host.next_object(&roots)? {
            negatives
                .try_reserve(1)
                .map_err(|_| crate::NativeError::Memory)?;
            negatives.push(crate::raw_ops::negate(c, &value)?);
        }
        drop(roots);
        let newroot = newroot.insert(retain(c, Value::List(negatives))?);
        slot::set_item(c, &alpha, k.clone(), newroot.clone())?;
    }
    Ok(alpha)
}

crate::register_ops! {
    ROOTSYSTEM_ADD_AS_ROOTS,
    ROOTSYSTEM_ALL_ROOTS,
    ROOTSYSTEM_DUNDER_NEW,
}

/// `__new__(cls, cartantype)`
pub static ROOTSYSTEM_DUNDER_NEW: Op = Op::method(
    "RootSystem.__new__",
    "sympy.liealgebras.root_system.RootSystem.__new__",
    "RootSystem",
    &[pos("cls", Ty::Any), pos("cartantype", Ty::Any)],
    Ty::Any,
    rootsystem_dunder_new,
)
.staticmethod()
.borrow_objects();

pub fn rootsystem_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = a.value(0);
    let obj = if c.host.exports_containers() {
        base::call_on_class(
            c,
            base::Base::Named(MODULE, "Atom"),
            "__new__",
            vec![cls],
            vec![],
        )?
    } else {
        let identity = c.host.class_identity(&cls)?;
        let info = identity.info()?;
        let spec = crate::object::class::spec(&format!("{}.{}", info.module, info.name))
            .ok_or_else(|| Error::Type("unregistered native Basic class".into()))?;
        crate::object::class::basic_new(c, spec, &identity, &[])?
    };
    let child = if c.host.exports_containers() {
        let factory = base::global_value(c, MODULE, "CartanType", Value::None)?;
        c.host
            .call_kw_preserving(&factory, vec![a.value(1)], vec![])?
    } else {
        super::cartan_factory10::generate(c, &a.value(1))?
    };
    attr::set(c, &obj, "cartan_type", child)?;
    Ok(obj)
}

pub static CLASS: crate::object::class::ClassSpec = crate::object::class::ClassSpec {
    key: "sympy.liealgebras.root_system.RootSystem",
    name: "RootSystem",
    module: MODULE,
    properties: &[],
    methods: &[
        &ROOTSYSTEM_DUNDER_NEW,
        &ROOTSYSTEM_ALL_ROOTS,
        &ROOTSYSTEM_ADD_AS_ROOTS,
        &super::lie12::SIMPLE_ROOTS,
        &super::lie12::ADD_SIMPLE,
        &super::lie10::CARTAN_MATRIX,
        &super::lie10::DYNKIN_DIAGRAM,
        &super::lie11::ROOT_SPACE,
    ],
};
pub static SHAPE: crate::object::class::Shape = crate::object::class::Shape {
    class: &CLASS,
    mro: &[],
    layout: crate::object::class::Layout::BasicBacked,
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
pub static KIND: crate::object::class::NodeKind = crate::object::class::NodeKind {
    class: &CLASS,
    kind: bela_core::opaque::OpaqueKind::Basic,
};
crate::register_node_kinds! { KIND, }
