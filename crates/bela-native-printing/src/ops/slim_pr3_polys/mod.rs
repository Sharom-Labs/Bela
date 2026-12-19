//! Polynomial printer methods over the shared runtime protocol.
use super::slim_pr3_support::*;
use crate::object::sort;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::display::precedence::{ATOM, MUL};

fn parenthesize(c: &Ctx<'_>, p: &Value, x: &Value, level: u32) -> Result<String> {
    as_string(c, &c.host.call_method(p, "parenthesize", vec![x.clone(), Value::int(level as i64)], vec![("strict".into(), Value::Bool(true))])?)
}
fn sorted_terms(c: &Ctx<'_>, poly: &Value, order: &Value) -> Result<Value> {
    let terms = method(c, poly, "terms", vec![])?;
    require_list(c, sort::sorted(c, &terms, Some(order.clone()), Some(Value::Bool(true)))?)
}
fn ring_repr(c: &Ctx<'_>, p: &Value, r: &Value) -> Result<String> {
    Ok(format!("{}({}, {}, {})", class_name(c, r)?, print(c, p, &get(c, r, "symbols")?)?, print(c, p, &get(c, r, "domain")?)?, print(c, p, &get(c, r, "order")?)?))
}
fn repr(c: &Ctx<'_>, name: &str, p: &Value, e: &Value) -> Result<String> {
    Ok(match name {
        "PolyRing" | "FracField" => ring_repr(c, p, e)?,
        "PolyElement" => {
            let ring = get(c, e, "ring")?;
            let terms = sorted_terms(c, e, &get(c, &ring, "order")?)?;
            format!("{}({}, {})", class_name(c, e)?, print(c, p, &ring)?, print(c, p, &terms)?)
        }
        "FracElement" => {
            let field = get(c, e, "field")?;
            let order = get(c, &field, "order")?;
            let numer = sorted_terms(c, &get(c, e, "numer")?, &order)?;
            let denom = sorted_terms(c, &get(c, e, "denom")?, &order)?;
            format!("{}({}, {}, {})", class_name(c, e)?, print(c, p, &field)?, print(c, p, &numer)?, print(c, p, &denom)?)
        }
        "FractionField" => { let field = get(c, e, "field")?; format!("{}({})", class_name(c, e)?, print(c, p, &field)?) }
        _ => return Err(bela_core::Error::Unsupported(format!("repr method {name}")).into()),
    })
}
fn basis(c: &Ctx<'_>, p: &Value, b: &Value) -> Result<String> {
    let order = get(c, b, "order")?;
    let order_string = c.host.to_str(&order)?;
    let mut args = Vec::new();
    let iterator = c.host.iterator(&get(c, b, "exprs")?)?;
    let mut exprs = Vec::new();
    while let Some(e) = c.host.next_item(&iterator)? {
        exprs.push(as_string(c, &c.host.call_method(p, "_print_Add", vec![e], vec![("order".into(), Value::str(&order_string))])?)?);
    }
    args.push(format!("[{}]", exprs.join(", ")));
    let iterator = c.host.iterator(&get(c, b, "gens")?)?;
    while let Some(g) = c.host.next_item(&iterator)? { args.push(print(c, p, &g)?); }
    args.push(format!("domain='{}'", print(c, p, &get(c, b, "domain")?)?));
    args.push(format!("order='{}'", print(c, p, &order)?));
    Ok(format!("{}({})", class_name(c, b)?, args.join(", ")))
}
fn latex(c: &Ctx<'_>, name: &str, p: &Value, e: &Value) -> Result<String> {
    Ok(match name {
        "PolyElement" => {
            let settings = get(c, p, "_settings")?;
            let mul = as_string(c, &item(c, &settings, &Value::str("mul_symbol_latex"))?)?;
            element(c, p, e, &mul)?
        }
        "FracElement" => {
            let numer = get(c, e, "numer")?;
            let denom = get(c, e, "denom")?;
            if c.host.eq(&denom, &Value::int(1))? { return print(c, p, &numer); }
            format!("\\frac{{{}}}{{{}}}", print(c, p, &numer)?, print(c, p, &denom)?)
        }
        "PrimeIdeal" => {
            let prime = print(c, p, &get(c, e, "p")?)?;
            if c.host.truthy(&get(c, e, "is_inert")?)? { return Ok(format!("\\left({prime}\\right)")); }
            let alpha = method(c, &get(c, e, "alpha")?, "as_expr", vec![])?;
            format!("\\left({prime}, {}\\right)", print(c, p, &alpha)?)
        }
        _ => return Err(bela_core::Error::Unsupported(format!("latex method {name}")).into()),
    })
}
fn element(c: &Ctx<'_>, p: &Value, poly: &Value, mul: &str) -> Result<String> {
    let ring = get(c, poly, "ring")?;
    let domain = get(c, &ring, "domain")?;
    if !c.host.truthy(poly)? { return print(c, p, &get(c, &domain, "zero")?); }
    let one = get(c, &domain, "one")?;
    let symbols = items(c, &get(c, &ring, "symbols")?)?;
    let mut parts = Vec::<String>::new();
    let iterator = c.host.iterator(&method(c, poly, "terms", vec![])?)?;
    while let Some(term) = c.host.next_item(&iterator)? {
        let (expv, coeff) = pair(c, &term)?;
        let expv = items(c, &expv)?.iter().map(|v| c.index(v, "exponent")).collect::<Result<Vec<_>>>()?;
        let negative = c.host.truthy(&method(c, &domain, "is_negative", vec![coeff.clone()])?)?;
        parts.push(if negative { " - " } else { " + " }.into());
        let scoeff = if expv.iter().all(|&x| x == 0) {
            let s = print(c, p, &coeff)?;
            match s.strip_prefix('-') { Some(r) if negative => r.to_string(), _ => s }
        } else {
            let coeff = if negative { crate::raw_ops::negate(c, &coeff)? } else { coeff };
            if c.host.truthy(&c.host.rich_compare("!=", &coeff, &one)?)? { parenthesize(c, p, &coeff, MUL)? } else { String::new() }
        };
        let mut sexpv = Vec::new();
        for (i, &x) in expv.iter().enumerate() {
            if x == 0 { continue; }
            let symbol = parenthesize(c, p, &symbols[i], ATOM)?;
            sexpv.push(if x != 1 { format!("{{{symbol}}}^{{{x}}}") } else { symbol });
        }
        if !scoeff.is_empty() { sexpv.insert(0, scoeff); }
        parts.push(sexpv.join(mul));
    }
    if parts[0] == " + " || parts[0] == " - " {
        let head = parts.remove(0); if head == " - " { parts.insert(0, "-".into()); }
    }
    Ok(parts.concat())
}
fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mode = c.string(&a.value(0), "mode")?;
    let name = c.string(&a.value(1), "name")?;
    let (p, e) = (a.value(2), a.value(3));
    let text = match mode.as_str() {
        "repr" => repr(c, &name, &p, &e)?, "latex" => latex(c, &name, &p, &e)?, "str" => basis(c, &p, &e)?,
        _ => return Err(bela_core::Error::InvalidArgument(mode).into()),
    };
    Ok(Value::str(&text))
}
pub static METHOD: Op = Op::function("slim_pr3_polys_method", "sympy_bela._runtime.slim_pr3_polys_method", &[pos("mode", Ty::Str), pos("name", Ty::Str), pos("printer", Ty::Any), pos("expr", Ty::Any)], Ty::Str, run).borrow_objects();
crate::register_ops! { METHOD, }
