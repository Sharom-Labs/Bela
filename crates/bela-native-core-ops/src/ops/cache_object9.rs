//! SymPy's cache registry list. Entries and wrapper chains stay caller-owned.
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, base, iter};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! { CACHE_PRINT_CACHE, CACHE_CLEAR_CACHE, }
crate::register_classes! { CACHE, }
crate::register_shapes! { CACHE_SHAPE, }

static CACHE: ClassSpec = ClassSpec {
    key: "sympy.core.cache._cache",
    name: "_cache",
    module: "sympy.core.cache",
    properties: &[],
    methods: &[&CACHE_PRINT_CACHE, &CACHE_CLEAR_CACHE],
};
static CACHE_SHAPE: Shape = Shape {
    class: &CACHE,
    mro: &[],
    layout: Layout::ListSubclass,
};

pub static CACHE_PRINT_CACHE: Op = Op::method(
    "_cache.print_cache",
    "sympy.core.cache._cache.print_cache",
    "_cache",
    &[pos("self", Ty::Any)],
    Ty::Any,
    cache_print_cache,
)
.borrow_objects();
pub static CACHE_CLEAR_CACHE: Op = Op::method(
    "_cache.clear_cache",
    "sympy.core.cache._cache.clear_cache",
    "_cache",
    &[pos("self", Ty::Any)],
    Ty::Any,
    cache_clear_cache,
)
.borrow_objects();

fn cache_print_cache(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let items = iter::of(c, &a.value(0))?;
    while let Some(item) = c.host.next_object(&items)? {
        let name = attr::get(c, &item, "__name__")?;
        let mut function = item;
        let info = loop {
            if !attr::has(c, &function, "__wrapped__")? {
                break Value::None;
            }
            if attr::has(c, &function, "cache_info")? {
                break attr::call(c, &function, "cache_info", vec![])?;
            }
            function = attr::get(c, &function, "__wrapped__")?;
        };
        let print = base::global_value(c, CACHE.module, "print", Value::Builtin("print"))?;
        if matches!(print, Value::Builtin("print")) {
            let name = c.host.format_object(&name)?;
            let info = c.host.format_object(&info)?;
            c.host.print_line(&format!("{name} {info}"))?;
        } else {
            c.host.call_object(&print, vec![name, info])?;
        }
    }
    Ok(Value::None)
}

fn cache_clear_cache(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let items = iter::of(c, &a.value(0))?;
    while let Some(item) = c.host.next_object(&items)? {
        let mut function = item;
        while attr::has(c, &function, "__wrapped__")? {
            if attr::has(c, &function, "cache_clear")? {
                attr::call(c, &function, "cache_clear", vec![])?;
                break;
            }
            function = attr::get(c, &function, "__wrapped__")?;
        }
    }
    Ok(Value::None)
}
