//! Immutable symbolic dictionaries and their mapping views.

use crate::object::{
    attr, base,
    class::{self, ClassSpec, Layout, Property, Shape},
    dict, iter, slot,
};
use crate::op::{Lit, opt, pos, varargs};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::Error;

pub static DICT_NEW: Op = Op::method(
    "Dict.__new__",
    "sympy.core.containers.Dict.__new__",
    "Dict",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    construct,
)
.staticmethod()
.borrow_objects();

fn mapping(c: &Ctx<'_>, pairs: &[Value]) -> Result<Value> {
    let value = Value::Shared(dict::new(dict::Flavor::Dict).object());
    for (index, pair) in pairs.iter().enumerate() {
        let pair = iter::items(c, pair)?;
        if pair.len() != 2 {
            return Err(Error::InvalidArgument(format!(
                "dictionary update sequence element #{index} has length {}; 2 is required",
                pair.len()
            ))
            .into());
        }
        slot::set_item(c, &value, pair[0].clone(), pair[1].clone())?;
    }
    Ok(value)
}

fn unpack_pair(c: &Ctx<'_>, value: &Value) -> Result<[Value; 2]> {
    let iterator = iter::of(c, value)?;
    let mut values = Vec::with_capacity(2);
    for count in 0..2 {
        let Some(value) = c.host.next_object(&iterator)? else {
            return Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected 2, got {count})"
            ))
            .into());
        };
        values.push(value);
    }
    if c.host.next_object(&iterator)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into());
    }
    Ok([values.remove(0), values.remove(0)])
}

fn construct(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = &a.varargs;
    let pairs = if args.len() == 1
        && (c.host.instance_of(&args[0], &Value::Class("dict".into()))?
            || c.host.instance_of(&args[0], &Value::Class("Dict".into()))?)
    {
        iter::items(c, &attr::call(c, &args[0], "items", vec![])?)?
    } else {
        for arg in args {
            if slot::len(c, arg)? != 2 {
                return Err(Error::Type(
                    "Pass Dict args as Dict((k1, v1), ...) or Dict({k1: v1, ...})".into(),
                )
                .into());
            }
        }
        args.clone()
    };
    let mut items = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let pair = unpack_pair(c, &pair)?;
        let key = c.host.sympify(c.core, &pair[0])?;
        let value = c.host.sympify(c.core, &pair[1])?;
        items.push(Value::Expr(c.core.tuple(&[
            c.host.convert(c.core, &key)?,
            c.host.convert(c.core, &value)?,
        ])?));
    }
    let data = mapping(c, &items)?;
    let mut ordered = items
        .iter()
        .map(|v| c.basic(v))
        .collect::<Result<Vec<_>>>()?;
    bela_core::order::ordered(&mut ordered);
    let args: Vec<_> = ordered.into_iter().map(Value::Expr).collect();
    let cls = a.value(0);
    let obj = if c.host.exports_containers() {
        base::call_on_class(
            c,
            base::Base::Named("sympy.core.basic", "Basic"),
            "__new__",
            std::iter::once(cls).chain(args).collect(),
            vec![],
        )?
    } else {
        let identity = c.host.class_identity(&cls)?;
        class::basic_new(c, &CLASS, &identity, &args)?
    };
    attr::set(c, &obj, "_items", data)?;
    Ok(obj)
}

pub fn dictionary(c: &Ctx<'_>, obj: &Value) -> Result<Value> {
    if attr::has(c, obj, "_items")? {
        let value = attr::get(c, obj, "_items")?;
        if !matches!(value, Value::None) {
            return Ok(value);
        }
    }
    mapping(c, &iter::items(c, &attr::get(c, obj, "args")?)?)
}

pub static DICT_GET: Op = Op::method(
    "Dict.get",
    "sympy.core.containers.Dict.get",
    "Dict",
    &[
        pos("self", Ty::Any),
        pos("key", Ty::Any),
        opt("default", Ty::Any, Lit::None),
    ],
    Ty::Any,
    get,
)
.borrow_objects();

fn get(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let key = match c.host.sympify_with(
        c.core,
        &a.value(1),
        &crate::context::SympifyOptions {
            strict: true,
            ..Default::default()
        },
    ) {
        Ok(key) => key,
        Err(e) => {
            let class = base::global_value(
                c,
                "sympy.core.containers",
                "SympifyError",
                Value::Class("SympifyError".into()),
            )?;
            if c.host.exception_matches(&e, &class)? {
                return Ok(a.value(2));
            }
            return Err(e);
        }
    };
    let data = attr::get(c, &a.value(0), "_dict")?;
    attr::call(c, &data, "get", vec![key, a.value(2)])
}

macro_rules! view {
    ($op:ident, $name:literal) => {
        pub static $op: Op = Op::method(
            concat!("Dict.", $name),
            concat!("sympy.core.containers.Dict.", $name),
            "Dict",
            &[pos("self", Ty::Any)],
            Ty::Any,
            |c, a| attr::call(c, &attr::get(c, &a.value(0), "_dict")?, $name, vec![]),
        )
        .borrow_objects();
    };
}
view!(DICT_ITEMS, "items");
view!(DICT_KEYS, "keys");
view!(DICT_VALUES, "values");

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.core.containers.Dict",
    name: "Dict",
    module: "sympy.core.containers",
    properties: &[Property {
        name: "_dict",
        get: dictionary,
        set: None,
    }],
    methods: &[&DICT_NEW, &DICT_GET, &DICT_ITEMS, &DICT_KEYS, &DICT_VALUES],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::BasicBacked,
};
static KIND: class::NodeKind = class::NodeKind {
    class: &CLASS,
    kind: bela_core::opaque::OpaqueKind::Basic,
};
crate::register_ops! { DICT_NEW, DICT_GET, DICT_ITEMS, DICT_KEYS, DICT_VALUES, }
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_node_kinds! { KIND, }
