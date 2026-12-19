//! `sympy.series.gruntz.SubsSet(dict)` on the generic object model: a
//! `dict` subclass (`Layout::DictSubclass`) with a `rewrites` attribute.
//! Each kernel follows SymPy's source: `dict.__getitem__(self, key)` is an
//! explicit base call, `super().__repr__()` reaches the builtin `dict`, and
//! `Dummy()`/`SubsSet()` are the module's live bindings.
use crate::object::base::{self, Base};
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, dict, iter, set, slot};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;

crate::register_ops! {
    SUBSSET_INIT, SUBSSET_REPR, SUBSSET_GETITEM, SUBSSET_DO_SUBS, SUBSSET_MEETS, SUBSSET_UNION,
    SUBSSET_COPY,
}
crate::register_classes! { SUBSSET, }
crate::register_shapes! { SUBSSET_SHAPE, }

pub static SUBSSET: ClassSpec = ClassSpec {
    key: "sympy.series.gruntz.SubsSet",
    name: "SubsSet",
    module: "sympy.series.gruntz",
    properties: &[],
    methods: &[
        &SUBSSET_INIT,
        &SUBSSET_REPR,
        &SUBSSET_GETITEM,
        &SUBSSET_DO_SUBS,
        &SUBSSET_MEETS,
        &SUBSSET_UNION,
        &SUBSSET_COPY,
    ],
};

static SUBSSET_SHAPE: Shape = Shape {
    class: &SUBSSET,
    mro: &[],
    layout: Layout::DictSubclass,
};

/// `Dummy()`: the module's live binding, or a native Dummy.
fn new_dummy(c: &Ctx<'_>) -> Result<Value> {
    base::call_global(c, SUBSSET.module, "Dummy", vec![], vec![], |c, _| {
        Ok(Value::Expr(c.core.dummy(None, &[], None)?))
    })
}

/// `SubsSet()`: the module's live binding, or the native class.
fn new_subsset(c: &Ctx<'_>) -> Result<Value> {
    base::call_global(c, SUBSSET.module, "SubsSet", vec![], vec![], |c, _| {
        base::construct(c, &Value::ClassIdentity(SUBSSET.identity()), vec![], vec![])
    })
}

/// `e.xreplace({k: v, ...})`.
fn xreplace(c: &Ctx<'_>, e: &Value, pairs: Vec<(Value, Value)>) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(root) = e.to_expr()
    {
        let mut map = bela_core::hash::ExprMap::default();
        for (k, v) in &pairs {
            let (Some(k), Some(v)) = (k.to_expr(), v.to_expr()) else {
                return Err(Error::Type("xreplace of non-expressions".into()).into());
            };
            map.insert(k, v);
        }
        let out = bela_core::subs::xreplace(&[root], &map)?;
        return Ok(Value::Expr(out.into_iter().next().expect("one root")));
    }
    let d = dict::new(dict::Flavor::Dict);
    for (k, v) in pairs {
        dict::set_item(c, &d, k, v)?;
    }
    attr::call(c, e, "xreplace", vec![Value::Shared(d.object())])
}

/// `for a, b in pairs` over the items of an iterable of 2-tuples.
fn pairs(c: &Ctx<'_>, v: &Value) -> Result<Vec<(Value, Value)>> {
    iter::items(c, v)?
        .into_iter()
        .map(|p| {
            let items = c.host.tuple_items(&c.host.tuple_value(&p)?)?;
            match <[Value; 2]>::try_from(items) {
                Ok([a, b]) => Ok((a, b)),
                Err(_) => Err(Error::InvalidArgument("expected a pair".into()).into()),
            }
        })
        .collect()
}

fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let rewrites = Value::Shared(dict::new(dict::Flavor::Dict).object());
    attr::set(c, &a.value(0), "rewrites", rewrites)?;
    Ok(Value::None)
}

fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mine = base::call_super(c, &this, Base::Native(&SUBSSET), "__repr__", vec![], vec![])?;
    let rewrites = attr::call(c, &attr::get(c, &this, "rewrites")?, "__repr__", vec![])?;
    let text = |v: &Value| match v {
        Value::Str(s) => Ok(s.to_string()),
        v => c.host.to_str(v),
    };
    Ok(Value::str(&format!(
        "{}, {}",
        text(&mine)?,
        text(&rewrites)?
    )))
}

fn get_item(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, key) = (a.value(0), a.value(1));
    if !slot::contains(c, &this, &key)? {
        slot::set_item(c, &this, key.clone(), new_dummy(c)?)?;
    }
    base::call_on_class(
        c,
        Base::Named("builtins", "dict"),
        "__getitem__",
        vec![this, key],
        vec![],
    )
}

fn do_subs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut e = a.value(1);
    let items = attr::call(c, &a.value(0), "items", vec![])?;
    for (expr, var) in pairs(c, &items)? {
        e = xreplace(c, &e, vec![(var, expr)])?;
    }
    Ok(e)
}

fn meets(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // `set(self.keys()).intersection(list(s2.keys())) != set()`
    let keys = attr::call(c, &a.value(0), "keys", vec![])?;
    let mine = Value::Shared(set::from_iterable(c, set::Flavor::Set, &keys)?.object());
    let other = attr::call(c, &a.value(1), "keys", vec![])?;
    let other = Value::List(iter::items(c, &other)?);
    let common = attr::call(c, &mine, "intersection", vec![other])?;
    // A builtin set differs from `set()` exactly when it is not empty.
    Ok(Value::Bool(slot::len(c, &common)? != 0))
}

fn union(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, s2) = (a.value(0), a.value(1));
    let mut exps = a.value(2);
    let res = attr::call(c, &this, "copy", vec![])?;
    let mut tr = Vec::new();
    let items = attr::call(c, &s2, "items", vec![])?;
    for (expr, var) in pairs(c, &items)? {
        if slot::contains(c, &this, &expr)? {
            if c.truthy(&exps)? {
                let r = slot::get_item(c, &res, &expr)?;
                exps = xreplace(c, &exps, vec![(var.clone(), r)])?;
            }
            tr.push((var, slot::get_item(c, &res, &expr)?));
        } else {
            slot::set_item(c, &res, expr, var)?;
        }
    }
    let rewrites = attr::call(c, &attr::get(c, &s2, "rewrites")?, "items", vec![])?;
    for (var, rewr) in pairs(c, &rewrites)? {
        let target = attr::get(c, &res, "rewrites")?;
        slot::set_item(c, &target, var, xreplace(c, &rewr, tr.clone())?)?;
    }
    Ok(Value::Tuple(vec![res, exps]))
}

fn copy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let r = new_subsset(c)?;
    let rewrites = attr::call(c, &attr::get(c, &this, "rewrites")?, "copy", vec![])?;
    attr::set(c, &r, "rewrites", rewrites)?;
    let items = attr::call(c, &this, "items", vec![])?;
    for (expr, var) in pairs(c, &items)? {
        slot::set_item(c, &r, expr, var)?;
    }
    Ok(r)
}

macro_rules! method {
    ($id:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("SubsSet.", $name),
            concat!("sympy.series.gruntz.SubsSet.", $name),
            "SubsSet",
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}

method!(SUBSSET_INIT, "__init__", &[pos("self", Ty::Any)], init);
method!(SUBSSET_REPR, "__repr__", &[pos("self", Ty::Any)], repr);
method!(
    SUBSSET_GETITEM,
    "__getitem__",
    &[pos("self", Ty::Any), pos("key", Ty::Any)],
    get_item
);
method!(
    SUBSSET_DO_SUBS,
    "do_subs",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    do_subs
);
method!(
    SUBSSET_MEETS,
    "meets",
    &[pos("self", Ty::Any), pos("s2", Ty::Any)],
    meets
);
method!(
    SUBSSET_UNION,
    "union",
    &[
        pos("self", Ty::Any),
        pos("s2", Ty::Any),
        opt("exps", Ty::Any, Lit::None)
    ],
    union
);
method!(SUBSSET_COPY, "copy", &[pos("self", Ty::Any)], copy);
