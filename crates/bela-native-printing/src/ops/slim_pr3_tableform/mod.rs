//! TableForm's live view protocol, shared by the Python and C adapters.
use super::slim_pr3_support::*;
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_printing::slim_pr3::tableform::{std_align, text};

fn none(c: &Ctx<'_>, x: &Value) -> bool { c.host.same_object(x, &Value::None) }
fn kw(c: &Ctx<'_>, d: &Value, key: &str) -> Result<Option<Value>> {
    match item(c, d, &Value::str(key)) {
        Ok(v) => Ok(Some(v)), Err(e) if c.host.is_key_error(&e) => Ok(None), Err(e) => Err(e),
    }
}
fn module(c: &Ctx<'_>, m: &str, key: &'static str) -> Result<Value> {
    c.host.module_value(m, key, Value::Builtin(key))
}
fn symbol(c: &Ctx<'_>, f: &Value, x: Value) -> Result<Value> {
    if matches!(f, Value::Builtin("Symbol")) { return Ok(Value::Expr(c.core.symbol(&c.string(&x, "name")?))); }
    c.host.call_object(f, vec![x])
}
fn tuple(c: &Ctx<'_>, f: &Value, xs: Vec<Value>) -> Result<Value> {
    if matches!(f, Value::Builtin("Tuple")) {
        let es = xs.iter().map(|v| c.convert(v)).collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.tuple(&es)?));
    }
    c.host.call_object(f, xs)
}
fn range(c: &Ctx<'_>, n: usize) -> Result<Value> {
    base::call_global(c, "builtins", "range", vec![Value::int(1), Value::int((n + 1) as i64)], vec![], |_, _| {
        Ok(Value::List((1..=n).map(|v| Value::int(v as i64)).collect()))
    })
}
fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (obj, data, kwargs) = (a.value(0), a.value(1), a.value(2));
    let matrix = c.host.module_value("sympy.matrices.dense", "Matrix", Value::Class("MutableDenseMatrix".into()))?;
    let data = if c.host.instance_of(&data, &matrix)? { method(c, &data, "tolist", vec![])? } else { data };
    let h = c.host.len_object(&data)?;
    let (padding, ok_none) = match kw(c, &kwargs, "pad")? {
        Some(v) if !none(c, &v) => (v, false), _ => (Value::str(" "), true),
    };
    let symbol_ctor = module(c, "sympy", "Symbol")?;
    let padding = symbol(c, &symbol_ctor, padding)?;
    let mut w = 0;
    let iterator = c.host.iterator(&data)?;
    while let Some(row) = c.host.next_object(&iterator)? { w = w.max(c.host.len_object(&row)?); }
    let sympify = module(c, "sympy", "S")?;
    let sympify_error = c.host.module_value("sympy.core.sympify", "SympifyError", Value::Class("SympifyError".into()))?;
    let iterator = c.host.iterator(&data)?;
    let mut rows = Vec::with_capacity(h);
    let mut i = 0;
    while let Some(line) = c.host.next_object(&iterator)? {
        let n = c.host.len_object(&line)?;
        if n != w { method(c, &line, "extend", vec![Value::List(vec![padding.clone(); w - n])])?; }
        for j in 0..w {
            let x = item(c, &line, &Value::int(j as i64))?;
            let value = if none(c, &x) { if ok_none { x } else { padding.clone() } } else {
                let result = if matches!(sympify, Value::Builtin("S")) { c.convert(&x).map(Value::Expr) }
                    else { c.host.call_object(&sympify, vec![x.clone()]) };
                match result {
                    Ok(v) => v,
                    Err(e) if c.host.exception_matches(&e, &sympify_error)? => symbol(c, &symbol_ctor, str_value(c, &x)?)?,
                    Err(e) => return Err(e),
                }
            };
            slot::set_item(c, &line, Value::int(j as i64), value)?;
        }
        slot::set_item(c, &data, Value::int(i), line.clone())?;
        rows.push(items(c, &line)?);
        i += 1;
    }
    let has_none = rows.iter().any(|r| r.iter().any(|v| none(c, v)));
    let lines = if has_none { Value::Tuple(rows.into_iter().map(Value::Tuple).collect()) } else {
        let ctor = module(c, "sympy", "Tuple")?;
        let inner = rows.into_iter().map(|r| tuple(c, &ctor, r)).collect::<Result<Vec<_>>>()?;
        tuple(c, &ctor, inner)?
    };
    let automatic = |x: &Value| c.host.eq(x, &Value::str("automatic"));
    let headings = match kw(c, &kwargs, "headings")? {
        Some(hd) if automatic(&hd)? => list(c, vec![range(c, h)?, range(c, w)?])?,
        Some(hd) => {
            let parts = items(c, &hd)?;
            if parts.len() != 2 {
                let msg = if parts.len() < 2 { format!("not enough values to unpack (expected 2, got {})", parts.len()) }
                    else { format!("too many values to unpack (expected 2, got {})", parts.len()) };
                return Err(Error::InvalidArgument(msg).into());
            }
            let h1 = if automatic(&parts[0])? { range(c, h)? } else { parts[0].clone() };
            let h2 = if automatic(&parts[1])? { range(c, w)? } else { parts[1].clone() };
            list(c, vec![h1, h2])?
        }
        None => list(c, vec![Value::None, Value::None])?,
    };
    let alignments = kw(c, &kwargs, "alignments")?.unwrap_or_else(|| Value::str("l"));
    let whole = std_align(&as_string(c, &method(c, &alignments, "strip", vec![])?)?);
    let allowed = |a: &str| matches!(a, "l" | "r" | "c");
    let mut aligns = if allowed(&whole) { vec![whole; w] } else {
        let mut result = Vec::new();
        let iterator = c.host.iterator(&alignments)?;
        while let Some(a) = c.host.next_item(&iterator)? {
            let a = std_align(&as_string(c, &a)?);
            if !allowed(&a) { return Err(Error::InvalidArgument(format!("alignment \"{}\" unrecognized", c.host.to_str(&alignments)?)).into()); }
            result.push(a);
        }
        result
    };
    let head_align = if c.host.truthy(&item(c, &headings, &Value::int(0))?)? && aligns.len() == w + 1 {
        aligns.remove(0)
    } else { "r".into() };
    if aligns.len() != w { return Err(Error::InvalidArgument(format!("wrong number of alignments: expected {w} but got {}", aligns.len())).into()); }
    let formats = match kw(c, &kwargs, "formats")? { Some(v) => v, None => list(c, vec![Value::None; w])? };
    let wipe = kw(c, &kwargs, "wipe_zeros")?.unwrap_or(Value::Bool(true));
    attr::set(c, &obj, "_w", Value::int(w as i64))?;
    attr::set(c, &obj, "_h", Value::int(h as i64))?;
    attr::set(c, &obj, "_lines", lines)?;
    attr::set(c, &obj, "_headings", headings)?;
    attr::set(c, &obj, "_head_align", Value::str(&head_align))?;
    attr::set(c, &obj, "_alignments", list(c, aligns.iter().map(|s| Value::str(s)).collect())?)?;
    attr::set(c, &obj, "_column_formats", formats)?;
    attr::set(c, &obj, "_wipe_zeros", wipe)?;
    Ok(Value::None)
}
struct State { w: usize, lines: Vec<Vec<Value>>, headings: Value, head_align: char, alignments: Vec<char>, wipe: bool }
fn state(c: &Ctx<'_>, obj: &Value) -> Result<State> {
    let iterator = c.host.iterator(&get(c, obj, "_lines")?)?;
    let mut lines = Vec::new();
    while let Some(row) = c.host.next_item(&iterator)? { lines.push(items(c, &row)?); }
    let ch = |s: String| s.chars().next().unwrap_or('l');
    Ok(State {
        w: unsigned(c, &get(c, obj, "_w")?, "_w")?,
        lines, headings: get(c, obj, "_headings")?, head_align: ch(as_string(c, &get(c, obj, "_head_align")?)?),
        alignments: items(c, &get(c, obj, "_alignments")?)?.iter().map(|v| Ok(ch(as_string(c, v)?))).collect::<Result<_>>()?,
        wipe: c.host.truthy(&get(c, obj, "_wipe_zeros")?)?,
    })
}
fn headings(c: &Ctx<'_>, st: &State, k: usize, n: Option<usize>) -> Result<Option<Vec<String>>> {
    let hd = item(c, &st.headings, &Value::int(k as i64))?;
    if !c.host.truthy(&hd)? { return Ok(None); }
    let values = match n {
        None => { let iterator = c.host.iterator(&hd)?; let mut xs = Vec::new(); while let Some(v) = c.host.next_item(&iterator)? { xs.push(c.host.to_str(&v)?); } xs },
        Some(n) => (0..n).map(|i| c.host.to_str(&item(c, &hd, &Value::int(i as i64))?)).collect::<Result<_>>()?,
    };
    slot::set_item(c, &st.headings, Value::int(k as i64), list(c, values.iter().map(|s| Value::str(s)).collect())?)?;
    Ok(Some(values))
}
fn str_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let st = state(c, &a.value(0))?;
    let lines = st.lines.iter().map(|r| r.iter().take(st.w).map(|v| c.host.to_str(v)).collect::<Result<Vec<_>>>()).collect::<Result<Vec<_>>>()?;
    let rows = headings(c, &st, 0, None)?;
    let cols = headings(c, &st, 1, Some(st.w))?;
    Ok(Value::str(&text(st.w, lines, rows, cols, st.head_align, &st.alignments, st.wipe)))
}
fn latex_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (obj, printer) = (a.value(0), a.value(1));
    let st = state(c, &obj)?;
    let cols = headings(c, &st, 1, Some(st.w))?;
    let rows = headings(c, &st, 0, None)?;
    let mut aligns = Vec::new();
    if rows.is_some() { aligns.push(st.head_align.to_string()); }
    aligns.extend(st.alignments.iter().map(char::to_string));
    let mut s = format!("\\begin{{tabular}}{{{}}}\n", aligns.join(" "));
    if let Some(mut d) = cols { if rows.is_some() { d.insert(0, String::new()); } s.push_str(&format!("{} \\\\\n\\hline\n", d.join(" & "))); }
    let formats = get(c, &obj, "_column_formats")?;
    for (i, line) in st.lines.iter().enumerate() {
        let mut d = Vec::new();
        for (j, x) in line.iter().enumerate() {
            if st.wipe && (c.host.eq(x, &Value::int(0))? || c.host.eq(x, &Value::str("0"))?) { d.push(" ".into()); continue; }
            let f = item(c, &formats, &Value::int(j as i64))?;
            if c.host.truthy(&f)? {
                if instance(c, &f, "types", "FunctionType")? {
                    let v = c.host.call_object(&f, vec![x.clone(), Value::int(i as i64), Value::int(j as i64)])?;
                    d.push(if none(c, &v) { print(c, &printer, x)? } else { as_string(c, &v)? });
                } else { d.push(as_string(c, &method(c, &f, "__mod__", vec![x.clone()])?)?); }
            } else { d.push(format!("${}$", print(c, &printer, x)?)); }
        }
        if let Some(h) = &rows { d.insert(0, h[i].clone()); }
        s.push_str(&format!("{} \\\\\n", d.join(" & ")));
    }
    s.push_str("\\end{tabular}");
    Ok(Value::str(&s))
}
pub static INIT: Op = Op::function("slim_pr3_tableform_init", "sympy_bela._runtime.slim_pr3_tableform_init", &[pos("obj", Ty::Any), pos("data", Ty::Any), pos("kw", Ty::Any)], Ty::Any, init).borrow_objects();
pub static STR: Op = Op::function("slim_pr3_tableform_str", "sympy_bela._runtime.slim_pr3_tableform_str", &[pos("obj", Ty::Any)], Ty::Str, str_op).borrow_objects();
pub static LATEX: Op = Op::function("slim_pr3_tableform_latex", "sympy_bela._runtime.slim_pr3_tableform_latex", &[pos("obj", Ty::Any), pos("printer", Ty::Any)], Ty::Str, latex_op).borrow_objects();
crate::register_ops! { INIT, STR, LATEX, }
