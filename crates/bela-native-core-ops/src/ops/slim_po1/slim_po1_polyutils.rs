//! Generator and factor list protocols formerly implemented in the Python binding.
use crate::object::{attr, base, slot};
use crate::op::{Ty, pos, varkw};
use crate::ops::slim_po1::slim_po1_options::items;
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;

fn sort_gens(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (wrt, sort) = if c.host.exports_containers() {
        let args = Value::Dict(
            a.varkw
                .iter()
                .map(|(k, v)| (Value::str(k), v.clone()))
                .collect(),
        );
        let opt = base::call_global(
            c,
            "sympy.polys.polyoptions",
            "build_options",
            vec![args],
            vec![],
            |_, _| unreachable!(),
        )?;
        let strings = |name| -> Result<Vec<String>> {
            let value = attr::get(c, &opt, name)?;
            if c.host.same_object(&value, &Value::None) {
                return Ok(vec![]);
            }
            items(c, &value)?
                .iter()
                .map(|v| c.string(v, name))
                .collect()
        };
        (strings("wrt")?, strings("sort")?)
    } else {
        let opt = crate::ops::polys::options::Options::build(c, &[], &a.varkw)?.poly_opts();
        (opt.wrt, opt.sort)
    };
    let mut keyed = vec![];
    for g in items(c, &a.value(0))? {
        let key = bela_polytools::options_schema::order_key(&c.host.to_str(&g)?, &wrt, &sort);
        keyed.push((g, key));
    }
    keyed.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(Value::Tuple(keyed.into_iter().map(|(g, _)| g).collect()))
}
fn unify_gens(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = items(c, &a.value(0))?
        .iter()
        .map(|v| c.basic(v))
        .collect::<Result<Vec<_>>>()?;
    let g = items(c, &a.value(1))?
        .iter()
        .map(|v| c.basic(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Tuple(
        bela_polys::rings::unify_gens(&f, &g)
            .into_iter()
            .map(Value::Expr)
            .collect(),
    ))
}
fn analyze_gens(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut values = items(c, &a.value(0))?;
    if values.len() == 1 && attr::has(c, &values[0], "__iter__")? {
        values = items(c, &values[0])?;
    }
    Ok(Value::Tuple(values))
}
fn sort_factors(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let multiple = match a.varkw.iter().find(|(k, _)| k == "multiple") {
        Some((_, m)) => c.host.truthy(m)?,
        None => true,
    };
    let mut keyed = vec![];
    for f in items(c, &a.value(0))? {
        let key = if multiple {
            if !c.host.is_tuple(&f)? {
                return Err(Error::Type(format!(
                    "'{}' object is not an instance of 'tuple'",
                    c.host.type_name(&f)
                ))
                .into());
            }
            let mut pair = c.host.tuple_items(&f)?;
            if pair.len() != 2 {
                return Err(Error::InvalidArgument(format!(
                    "expected tuple of length 2, but got tuple of length {}",
                    pair.len()
                ))
                .into());
            }
            let n = pair.pop().unwrap();
            let g = pair.pop().unwrap();
            Value::Tuple(vec![Value::int(slot::len(c, &g)? as i64), n, g])
        } else {
            Value::Tuple(vec![Value::int(slot::len(c, &f)? as i64), f.clone()])
        };
        keyed.push((key, f));
    }
    let mut failed = None;
    keyed.sort_by(|a, b| {
        let compare = || -> Result<std::cmp::Ordering> {
            if c.host.eq(&a.0, &b.0)? {
                return Ok(std::cmp::Ordering::Equal);
            }
            if c.host.compare("<", &a.0, &b.0)? {
                return Ok(std::cmp::Ordering::Less);
            }
            if c.host.compare(">", &a.0, &b.0)? {
                return Ok(std::cmp::Ordering::Greater);
            }
            Err(Error::Type("PyAny::compare(): All comparisons returned false".into()).into())
        };
        match compare() {
            Ok(v) => v,
            Err(e) => {
                failed.get_or_insert(e);
                std::cmp::Ordering::Equal
            }
        }
    });
    if let Some(e) = failed {
        return Err(e);
    }
    Ok(Value::List(keyed.into_iter().map(|(_, f)| f).collect()))
}
pub static SORT_GENS: Op = Op::function(
    "_sort_gens",
    "sympy_bela._runtime._po1_sort_gens",
    &[pos("gens", Ty::Any), varkw("args")],
    Ty::Any,
    sort_gens,
)
.borrow_objects();
pub static UNIFY_GENS: Op = Op::function(
    "_unify_gens",
    "sympy_bela._runtime._po1_unify_gens",
    &[pos("f_gens", Ty::Any), pos("g_gens", Ty::Any)],
    Ty::Any,
    unify_gens,
)
.borrow_objects();
pub static ANALYZE_GENS: Op = Op::function(
    "_analyze_gens",
    "sympy_bela._runtime._po1_analyze_gens",
    &[pos("gens", Ty::Any)],
    Ty::Any,
    analyze_gens,
)
.borrow_objects();
pub static SORT_FACTORS: Op = Op::function(
    "_sort_factors",
    "sympy_bela._runtime._po1_sort_factors",
    &[pos("factors", Ty::Any), varkw("args")],
    Ty::Any,
    sort_factors,
)
.borrow_objects();
crate::register_ops! {SORT_GENS,UNIFY_GENS,ANALYZE_GENS,SORT_FACTORS, AR4_UNIFY_GENS, }

// Preserve the legacy binding metadata; the kernel and protocol flags are shared.
pub static AR4_UNIFY_GENS: Op = {
    let mut op = Op::function_alias(
        &UNIFY_GENS,
        "_adapter.ar4._unify_gens",
        "sympy_bela._runtime.adapter.ar4._unify_gens",
    )
    .source_documentation(Some("`_unify_gens(f_gens, g_gens)`."));
    op.bind_policy.diagnostic_name = Some("_unify_gens");
    op
};
