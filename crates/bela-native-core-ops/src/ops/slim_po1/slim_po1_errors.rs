//! Polynomial exception constructor protocols shared by both adapters.
use crate::object::{attr, base};
use crate::op::{Ty, pos, varargs, varkw};
use crate::ops::slim_po1::slim_po1_options::instance;
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;

fn missing(class: &str, names: &[&str]) -> crate::NativeError {
    let quoted: Vec<_> = names.iter().map(|n| format!("'{n}'")).collect();
    let list = match quoted.as_slice() {
        [a] => a.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
        [] => String::new(),
    };
    Error::Type(format!(
        "{class}.__init__() missing {} required positional argument{}: {list}",
        names.len(),
        if names.len() == 1 { "" } else { "s" }
    ))
    .into()
}
fn bind(
    class: &str,
    args: &[Value],
    kwargs: &[(String, Value)],
    names: &[&str],
    required: usize,
) -> Result<Vec<Option<Value>>> {
    if args.len() > names.len() {
        return Err(Error::Type(format!(
            "{class}.__init__() takes from {} to {} positional arguments but {} were given",
            required + 1,
            names.len() + 1,
            args.len() + 1
        ))
        .into());
    }
    let mut out: Vec<_> = args.iter().cloned().map(Some).collect();
    out.resize(names.len(), None);
    for (k, v) in kwargs {
        let Some(i) = names.iter().position(|n| *n == k) else {
            return Err(Error::Type(format!(
                "{class}.__init__() got an unexpected keyword argument '{k}'"
            ))
            .into());
        };
        if out[i].is_some() {
            return Err(Error::Type(format!(
                "{class}.__init__() got multiple values for argument '{k}'"
            ))
            .into());
        }
        out[i] = Some(v.clone());
    }
    let absent: Vec<_> = (0..required)
        .filter(|&i| out[i].is_none())
        .map(|i| names[i])
        .collect();
    if !absent.is_empty() {
        return Err(missing(class, &absent));
    }
    Ok(out)
}
fn exact_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.varkw.is_empty() && a.varargs.len() == 1 && instance(c, &a.varargs[0], "builtins.str")? {
        return Ok(Value::None);
    }
    let mut args = bind(
        "ExactQuotientFailed",
        &a.varargs,
        &a.varkw,
        &["f", "g", "dom"],
        2,
    )?;
    let dom = args.pop().flatten().unwrap_or(Value::None);
    let g = args.pop().flatten().unwrap();
    let f = args.pop().flatten().unwrap();
    let slf = a.value(0);
    attr::set(c, &slf, "f", f)?;
    attr::set(c, &slf, "g", g)?;
    attr::set(c, &slf, "domain", dom)?;
    Ok(Value::None)
}
fn polification_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.varkw.is_empty() && a.varargs.len() == 1 && instance(c, &a.varargs[0], "builtins.str")? {
        return Ok(Value::None);
    }
    let mut args = bind(
        "PolificationFailed",
        &a.varargs,
        &a.varkw,
        &["opt", "origs", "exprs", "seq"],
        3,
    )?;
    let seq = args.pop().flatten().unwrap_or(Value::Bool(false));
    let exprs = args.pop().flatten().unwrap();
    let origs = args.pop().flatten().unwrap();
    let opt = args.pop().flatten().unwrap();
    let slf = a.value(0);
    if !c.host.truthy(&seq)? {
        attr::set(c, &slf, "orig", origs.clone())?;
        attr::set(c, &slf, "expr", exprs.clone())?;
        attr::set(c, &slf, "origs", Value::List(vec![origs]))?;
        attr::set(c, &slf, "exprs", Value::List(vec![exprs]))?;
    } else {
        attr::set(c, &slf, "origs", origs)?;
        attr::set(c, &slf, "exprs", exprs)?;
    }
    attr::set(c, &slf, "opt", opt)?;
    attr::set(c, &slf, "seq", seq)?;
    Ok(Value::None)
}
fn exact_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let slf = a.value(0);
    let dom = c
        .host
        .optional_attribute(&slf, "domain")?
        .unwrap_or(Value::None);
    base::construct(
        c,
        &base::type_of(c, &slf)?,
        vec![a.value(1), a.value(2), dom],
        vec![],
    )
}
pub static EXACT_INIT: Op = Op::function(
    "exact_quotient_init",
    "sympy_bela._runtime._po1_exact_quotient_init",
    &[
        pos("slf", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    exact_init,
)
.borrow_objects()
.published_signature("(self, f, g, dom=None)");
pub static POLIFICATION_INIT: Op = Op::function(
    "polification_init",
    "sympy_bela._runtime._po1_polification_init",
    &[
        pos("slf", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    polification_init,
)
.borrow_objects()
.published_signature("(self, opt, origs, exprs, seq=False)");
pub static EXACT_NEW: Op = Op::function(
    "exact_quotient_new",
    "sympy_bela._runtime._po1_exact_quotient_new",
    &[pos("slf", Ty::Any), pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    exact_new,
)
.borrow_objects();
crate::register_ops! {EXACT_INIT,POLIFICATION_INIT,EXACT_NEW, AR4_EXACT_QUOTIENT_INIT, AR4_POLIFICATION_INIT, AR4_EXACT_QUOTIENT_NEW, }

// Preserve the legacy binding metadata; the kernel and protocol flags are shared.
pub static AR4_EXACT_QUOTIENT_INIT: Op = {
    let mut op = Op::function_alias(
        &EXACT_INIT,
        "_adapter.ar4.exact_quotient_init",
        "sympy_bela._runtime.adapter.ar4.exact_quotient_init",
    )
    .source_documentation(Some(
        "`ExactQuotientFailed.__init__(self, f, g, dom=None)`.",
    ));
    op.bind_policy.diagnostic_name = Some("exact_quotient_init");
    op
};

// Preserve the legacy binding metadata; the kernel and protocol flags are shared.
pub static AR4_POLIFICATION_INIT: Op = {
    let mut op = Op::function_alias(
        &POLIFICATION_INIT,
        "_adapter.ar4.polification_init",
        "sympy_bela._runtime.adapter.ar4.polification_init",
    )
    .source_documentation(Some(
        "`PolificationFailed.__init__(self, opt, origs, exprs, seq=False)`.",
    ));
    op.bind_policy.diagnostic_name = Some("polification_init");
    op
};

// Preserve the legacy binding metadata; the kernel and protocol flags are shared.
pub static AR4_EXACT_QUOTIENT_NEW: Op = {
    let mut op = Op::function_alias(
        &EXACT_NEW,
        "_adapter.ar4.exact_quotient_new",
        "sympy_bela._runtime.adapter.ar4.exact_quotient_new",
    )
    .source_documentation(Some(
        "`ExactQuotientFailed.new(self, f, g)`: the error for `f` and `g` in the\nsame domain.",
    ));
    op.bind_policy.diagnostic_name = Some("exact_quotient_new");
    op
};
