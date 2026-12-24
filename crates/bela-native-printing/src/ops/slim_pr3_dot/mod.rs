//! Graphviz traversal over live runtime objects. No Python printer dependency.
use super::slim_pr3_support::*;
use crate::object::{base, slot, sort};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_printing::slim_pr3::position;

fn args(c: &Ctx<'_>, x: &Value) -> Result<Vec<Value>> {
    items(c, &get(c, x, "args")?)
}
fn basic(c: &Ctx<'_>, x: &Value) -> Result<bool> {
    instance(c, x, "sympy.core.basic", "Basic")
}
/// The text of an object as `purestr` writes it, with those of its arguments.
struct Pure { text: String, args: Vec<Pure> }

fn pure(c: &Ctx<'_>, x: &Value) -> Result<Pure> {
    let atom = |text| Ok(Pure { text, args: vec![] });
    if !basic(c, x)? { return atom(c.host.to_str(x)?); }
    let a = args(c, x)?;
    if a.is_empty() {
        let text = base::call_global(c, "sympy.printing.repr", "srepr", vec![x.clone()], vec![], |c, _| {
            let e = c.host.native_expression(x)?.ok_or_else(|| Error::Type("expected a Basic".into()))?;
            Ok(Value::str(&bela_core::display::srepr(&e)))
        })?;
        return atom(c.host.to_str(&text)?);
    }
    c.host.check_runtime_signals()?;
    let args = a.iter().map(|a| bela_core::recursion::nested(|| pure(c, a))?).collect::<Result<Vec<_>>>()?;
    let texts: Vec<_> = args.iter().map(|a| a.text.as_str()).collect();
    Ok(Pure { text: format!("{}({})", class_name(c, x)?, texts.join(", ")), args })
}
fn style(c: &Ctx<'_>, expr: &Value, styles: &Value) -> Result<Value> {
    let out = dict(c)?;
    let iterator = c.host.iterator(styles)?;
    while let Some(entry) = c.host.next_item(&iterator)? {
        let (class, entry_style) = pair(c, &entry)?;
        if c.host.instance_of(expr, &class)? {
            method(c, &out, "update", vec![entry_style])?;
        }
    }
    Ok(out)
}
fn attributes(c: &Ctx<'_>, d: &Value, delimiter: &str) -> Result<String> {
    let entries = method(c, d, "items", vec![])?;
    let entries = sort::sorted(c, &entries, None, None)?;
    let mut texts = Vec::new();
    for pair in items(c, &entries)? {
        let (k, v) = super::slim_pr3_support::pair(c, &pair)?;
        texts.push(format!("\"{}\"=\"{}\"", c.host.to_str(&k)?, c.host.to_str(&v)?));
    }
    Ok(texts.join(delimiter))
}
fn node(c: &Ctx<'_>, e: &Value, pure: &Pure, styles: &Value, label: &Value, pos: &[usize], repeat: bool) -> Result<String> {
    let style = style(c, e, styles)?;
    let label = if basic(c, e)? && !c.host.truthy(&get(c, e, "is_Atom")?)? {
        Value::str(&class_name(c, e)?)
    } else { c.host.call_object(label, vec![e.clone()])? };
    slot::set_item(c, &style, Value::str("label"), label)?;
    let mut id = pure.text.clone();
    if repeat { id.push_str(&format!("_{}", position(pos))); }
    Ok(format!("\"{id}\" [{}];", attributes(c, &style, ", ")?))
}
fn positions(c: &Ctx<'_>, v: &Value) -> Result<Vec<usize>> {
    items(c, v)?.iter().map(|p| {
        unsigned(c, p, "pos")
    }).collect()
}
fn edges(c: &Ctx<'_>, e: &Value, pure: &Pure, atom: &Value, pos: &[usize], repeat: bool) -> Result<Vec<String>> {
    if c.host.truthy(&c.host.call_object(atom, vec![e.clone()])?)? { return Ok(vec![]); }
    let mut id = pure.text.clone();
    let mut children: Vec<_> = pure.args.iter().map(|a| a.text.clone()).collect();
    if repeat {
        id.push_str(&format!("_{}", position(pos)));
        for (i, child) in children.iter_mut().enumerate() {
            let mut p = pos.to_vec(); p.push(i);
            child.push_str(&format!("_{}", position(&p)));
        }
    }
    Ok(children.iter().map(|s| format!("\"{id}\" -> \"{s}\";")).collect())
}
fn pure_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let with_args = boolean(c, &a.value(1), "with_args")?;
    let Pure { text: s, args: xs } = pure(c, &a.value(0))?;
    Ok(if with_args { Value::Tuple(vec![Value::str(&s), Value::Tuple(xs.iter().map(|a| Value::str(&a.text)).collect())]) } else { Value::str(&s) })
}
fn style_op(c: &Ctx<'_>, a: &Args) -> Result<Value> { style(c, &a.value(0), &a.value(1)) }
fn attr_op(c: &Ctx<'_>, a: &Args) -> Result<Value> { Ok(Value::str(&attributes(c, &a.value(0), &text_arg(c, &a.value(1), "delimiter")?)?)) }
fn node_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let repeat = boolean(c, &a.value(4), "repeat")?;
    Ok(Value::str(&node(c, &a.value(0), &pure(c, &a.value(0))?, &a.value(1), &a.value(2), &positions(c, &a.value(3))?, repeat)?))
}
fn edges_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let repeat = boolean(c, &a.value(3), "repeat")?;
    Ok(Value::List(edges(c, &a.value(0), &pure(c, &a.value(0))?, &a.value(1), &positions(c, &a.value(2))?, repeat)?.iter().map(|s| Value::str(s)).collect()))
}
struct Walk<'a, 'b> {
    c: &'a Ctx<'b>, styles: Value, atom: Value, label: Value, maxdepth: Option<i64>, repeat: bool,
}
impl Walk<'_, '_> {
    fn traverse(&self, e: &Value, pure: &Pure, depth: i64, pos: &mut Vec<usize>, nodes: &mut Vec<String>, out: &mut Vec<String>) -> Result<()> {
        nodes.push(node(self.c, e, pure, &self.styles, &self.label, pos, self.repeat)?);
        if self.maxdepth.is_some_and(|m| depth >= m) { return Ok(()); }
        out.extend(edges(self.c, e, pure, &self.atom, pos, self.repeat)?);
        self.c.host.check_runtime_signals()?;
        for (i, (arg, pure)) in args(self.c, e)?.iter().zip(&pure.args).enumerate() {
            if !self.c.host.truthy(&self.c.host.call_object(&self.atom, vec![arg.clone()])?)? {
                pos.push(i);
                bela_core::recursion::nested(|| self.traverse(arg, pure, depth + 1, pos, nodes, out))??;
                pos.pop();
            }
        }
        Ok(())
    }
}
fn print_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let repeat = boolean(c, &a.value(4), "repeat")?;
    let maxdepth = a.value(3);
    let w = Walk { c, styles: a.value(1), atom: a.value(2), label: a.value(5),
        maxdepth: if c.truthy(&maxdepth)? { Some(c.index(&maxdepth, "maxdepth")?) } else { None }, repeat };
    let (mut nodes, mut edges) = (vec![], vec![]);
    w.traverse(&a.value(0), &pure(c, &a.value(0))?, 0, &mut vec![], &mut nodes, &mut edges)?;
    Ok(Value::str(&bela_printing::slim_pr3::dot_document(&attributes(c, &a.value(6), "\n")?, &nodes, &edges)))
}

pub static PURE: Op = Op::function("slim_pr3_dot_purestr", "sympy_bela._runtime.slim_pr3_dot_purestr", &[pos("x", Ty::Any), pos("with_args", Ty::Any)], Ty::Any, pure_op).borrow_objects();
pub static STYLE: Op = Op::function("slim_pr3_dot_styleof", "sympy_bela._runtime.slim_pr3_dot_styleof", &[pos("expr", Ty::Any), pos("styles", Ty::Any)], Ty::Any, style_op).borrow_objects();
pub static ATTR: Op = Op::function("slim_pr3_dot_attrprint", "sympy_bela._runtime.slim_pr3_dot_attrprint", &[pos("d", Ty::Any), pos("delimiter", Ty::Str)], Ty::Str, attr_op).borrow_objects();
pub static NODE: Op = Op::function("slim_pr3_dot_node", "sympy_bela._runtime.slim_pr3_dot_node", &[pos("expr", Ty::Any), pos("styles", Ty::Any), pos("labelfunc", Ty::Any), pos("pos", Ty::Any), pos("repeat", Ty::Any)], Ty::Str, node_op).borrow_objects();
pub static EDGES: Op = Op::function("slim_pr3_dot_edges", "sympy_bela._runtime.slim_pr3_dot_edges", &[pos("expr", Ty::Any), pos("atom", Ty::Any), pos("pos", Ty::Any), pos("repeat", Ty::Any)], Ty::Any, edges_op).borrow_objects();
pub static PRINT: Op = Op::function("slim_pr3_dot_print", "sympy_bela._runtime.slim_pr3_dot_print", &[pos("expr", Ty::Any), pos("styles", Ty::Any), pos("atom", Ty::Any), pos("maxdepth", Ty::Any), pos("repeat", Ty::Any), pos("labelfunc", Ty::Any), pos("graphstyle", Ty::Any)], Ty::Str, print_op).borrow_objects();
crate::register_ops! { PURE, STYLE, ATTR, NODE, EDGES, PRINT, }
