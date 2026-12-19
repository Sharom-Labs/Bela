//! Str/repr settings interpretation shared with the public native print op.
use super::slim_pr3_support::*;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Expr};
use bela_core::display::{PrintOrder, StrHook, StrSettings, TermsHook};
use bela_printing::slim_pr3::native::Root;

pub fn parse_order(c: &Ctx<'_>, value: &Value) -> Result<PrintOrder> {
    let name = if c.host.same_object(value, &Value::None) { None } else { Some(c.string(value, "order")?) };
    PrintOrder::from_name(name.as_deref()).ok_or_else(|| Error::InvalidArgument(format!("supported monomial orderings are 'lex', 'grlex' and 'grevlex', got {name:?}")).into())
}
pub fn str_settings(c: &Ctx<'_>, settings: &Value, str_repr: bool) -> Result<StrSettings> {
    let mut s = StrSettings { str_repr, ..StrSettings::default() };
    let iterator = c.host.iterator(settings)?;
    while let Some(k) = c.host.next_item(&iterator)? {
        let v = item(c, settings, &k)?;
        if c.host.same_object(&v, &Value::None) { continue; }
        match c.string(&k, "key")?.as_str() {
            "order" => s.order = parse_order(c, &v)?,
            "full_prec" => s.full_prec = if instance(c, &v, "builtins", "bool")? { Some(c.host.truthy(&v)?) } else { None },
            "sympy_integers" => s.sympy_integers = c.host.truthy(&v)?,
            "min" => s.min_fixed = Some(c.index(&v, "min")?), "max" => s.max_fixed = Some(c.index(&v, "max")?),
            "dps" => s.dps = Some(c.index(&v, "dps")?), "abbrev" => s.abbrev = c.host.truthy(&v)?,
            "perm_cyclic" => s.perm_cyclic = c.host.truthy(&v)?, _ => {},
        }
    }
    Ok(s)
}
pub fn print<'a>(c: &Ctx<'_>, e: &Expr, settings: Option<StrSettings>, order: PrintOrder, level: i64, root: &Root,
    hook: Option<StrHook<'a>>, terms: Option<TermsHook<'a>>, pure: bool,
) -> Result<String> {
    let _ = c;
    Ok(bela_printing::slim_pr3::native::print(e, settings, order, level, root, hook, terms, pure)?)
}
fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.convert(&a.value(0))?;
    let kind = c.string(&a.value(1), "kind")?;
    let settings = a.value(2);
    let settings = if c.host.same_object(&settings, &Value::None) { dict(c)? } else { settings };
    let mut root = Root::default();
    root.skip = c.host.truthy(&a.value(4))?;
    root.rational = c.host.truthy(&a.value(5))?;
    let (settings, order) = match kind.as_str() {
        "str" | "strrepr" => { let s = str_settings(c, &settings, kind == "strrepr")?; let order = s.order; (Some(s), order) },
        "repr" => {
            let order = match item(c, &settings, &Value::str("order")) { Ok(v) => parse_order(c, &v)?, Err(e) if c.host.is_key_error(&e) => PrintOrder::Default, Err(e) => return Err(e) };
            (None, order)
        }
        _ => return Err(Error::InvalidArgument(format!("unknown native printer kind {kind}")).into()),
    };
    Ok(Value::str(&print(c, &e, settings, order, c.index(&a.value(3), "level")?, &root, None, None, true)?))
}
pub static PRINT: Op = Op::function("slim_pr3_native_print", "sympy_bela._runtime.slim_pr3_native_print", &[pos("expr", Ty::Any), pos("kind", Ty::Str), opt("settings", Ty::Any, Lit::None), opt("level", Ty::Int, Lit::Int(0)), opt("skip", Ty::Any, Lit::Bool(false)), opt("rational", Ty::Any, Lit::Bool(false))], Ty::Str, run).borrow_objects();
crate::register_ops! { PRINT, }
