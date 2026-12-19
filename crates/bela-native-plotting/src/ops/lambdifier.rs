//! Shared codecs for the runtime-independent plotting translator.
use crate::object::iter;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_plotting::lambdifier::{self as engine, Table, Translator, Tree};

fn items(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let iterator = iter::of(c, value)?;
    let mut out = vec![];
    while let Some(item) = c.host.iter_next_object(&iterator)? {
        out.push(item);
    }
    Ok(out)
}
pub fn tree_value(tree: &Tree) -> Value {
    match tree {
        Tree::Str(s) => Value::str(s),
        Tree::Func(f, a) => Value::Tuple(vec![Value::str(f), tree_value(a)]),
        Tree::Seq(h, f, r) => Value::Tuple(vec![Value::str(h), tree_value(f), tree_value(r)]),
    }
}
pub fn tree(c: &Ctx<'_>, value: &Value) -> Result<Tree> {
    if c.host.builtin_type_is(value, "str", false)? {
        return Ok(Tree::Str(c.string(value, "tree")?));
    }
    let items = items(c, value)?;
    match items.as_slice() {
        [f, a] => Ok(Tree::Func(c.string(f, "function")?, Box::new(tree(c, a)?))),
        [h, f, r] => Ok(Tree::Seq(
            c.string(h, "head")?,
            Box::new(tree(c, f)?),
            Box::new(tree(c, r)?),
        )),
        _ => Err(Error::InvalidArgument("malformed expression tree".into()).into()),
    }
}
fn table_value(table: &Table) -> Value {
    Value::Dict(
        table
            .0
            .iter()
            .map(|(k, v)| (Value::str(k), Value::str(v)))
            .collect(),
    )
}
fn translator<'a>(
    c: &Ctx<'_>,
    flags: &Value,
    strings: &'a Table,
    functions: &'a Table,
) -> Result<Translator<'a>> {
    let flags = items(c, flags)?;
    if flags.len() != 7 {
        return Err(Error::InvalidArgument("expected seven translator flags".into()).into());
    }
    Ok(Translator {
        use_evalf: c.truthy(&flags[0])?,
        float_wrap_evalf: c.truthy(&flags[1])?,
        complex_wrap_evalf: c.truthy(&flags[2])?,
        use_np: c.truthy(&flags[3])?,
        use_python_math: c.truthy(&flags[4])?,
        use_python_cmath: c.truthy(&flags[5])?,
        use_interval: c.truthy(&flags[6])?,
        dict_str: strings,
        dict_fun: functions,
    })
}
fn parse(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(tree_value(&engine::str2tree(
        &c.string(&a.value(0), "source")?.chars().collect::<Vec<_>>(),
    )))
}
fn render(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&engine::tree2str(&tree(c, &a.value(0))?)))
}
fn tables(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let empty = Table::default();
    let t = translator(c, &a.value(0), &empty, &empty)?;
    Ok(Value::Tuple(vec![
        table_value(&t.make_dict_str()),
        table_value(&t.make_dict_fun()),
    ]))
}
fn read_table(c: &Ctx<'_>, value: &Value) -> Result<Table> {
    let mut table = Table::default();
    for key in items(c, value)? {
        let value = crate::object::slot::get_item(c, value, &key)?;
        table.set(&c.string(&key, "key")?, &c.string(&value, "value")?);
    }
    Ok(table)
}
fn translate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let empty = Table::default();
    let t = translator(c, &a.value(1), &empty, &empty)?;
    let saved = a.value(2);
    let (strings, functions) = if c.host.same_object(&saved, &Value::None) {
        (t.make_dict_str(), t.make_dict_fun())
    } else {
        let saved = items(c, &saved)?;
        let [strings, functions] = saved.as_slice() else {
            return Err(Error::InvalidArgument("expected two translation tables".into()).into());
        };
        (read_table(c, strings)?, read_table(c, functions)?)
    };
    let mut t = translator(c, &a.value(1), &strings, &functions)?;
    Ok(Value::str(&t.translate(&tree(c, &a.value(0))?)))
}
static PARSE: Op = Op::function(
    "slim_pl1_str2tree",
    "sympy_bela._runtime.slim_pl1_str2tree",
    &[pos("source", Ty::Str)],
    Ty::Any,
    parse,
);
static RENDER: Op = Op::function(
    "slim_pl1_tree2str",
    "sympy_bela._runtime.slim_pl1_tree2str",
    &[pos("tree", Ty::Any)],
    Ty::Any,
    render,
)
.borrow_objects();
static TABLES: Op = Op::function(
    "slim_pl1_translation_tables",
    "sympy_bela._runtime.slim_pl1_translation_tables",
    &[pos("flags", Ty::Any)],
    Ty::Any,
    tables,
)
.borrow_objects();
static TRANSLATE: Op = Op::function(
    "slim_pl1_translate",
    "sympy_bela._runtime.slim_pl1_translate",
    &[
        pos("tree", Ty::Any),
        pos("flags", Ty::Any),
        opt("tables", Ty::Any, Lit::None),
    ],
    Ty::Any,
    translate,
)
.borrow_objects();
crate::register_ops! { PARSE, RENDER, TABLES, TRANSLATE }
