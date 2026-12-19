//! CB1 BSGS utility kernels, including precomputed-table transport.
use crate::{Ctx, Result, Value};
use crate::op::{Op, Ty, pos, varargs};
use crate::ops::combinatorics::support as s;
use super::{slim_cb1_classes as classes, slim_cb1_support as t};
use bela_combinatorics::{group::{bsgs, dict::Transversal}, perm::Af};
use bela_core::Error;

fn afs(c: &Ctx<'_>, value: &Value) -> Result<Vec<Af>> {
    t::map_iter(c, value, |v| classes::af(c, &v))
}
fn usizes(c: &Ctx<'_>, value: &Value) -> Result<Vec<usize>> {
    s::items(c, value)?.iter().map(|v| t::usize_(c, v)).collect()
}
fn transversals(c: &Ctx<'_>, value: &Value) -> Result<Vec<Transversal>> {
    t::map_iter(c, value, |d| {
        if !c.host.instance_of(&d, &classes::builtin(c, "dict"))? {
            return Err(s::type_error("expected a dict"));
        }
        Ok(classes::dict_map(c, &d, |k, v| Ok((t::usize_(c, &k)?, classes::af(c, &v)?)))?.into_iter().collect())
    })
}
fn distribution(c: &Ctx<'_>, value: &Value) -> Result<Vec<Vec<Af>>> {
    s::items(c, value)?.iter().map(|v| afs(c, v)).collect()
}
fn distr_out(c: &Ctx<'_>, value: Vec<Vec<Af>>) -> Result<Value> {
    Ok(Value::List(value.iter().map(|v| s::perms(c, v)).collect::<Result<_>>()?))
}
fn trans_out(c: &Ctx<'_>, trs: &[Transversal]) -> Result<Value> {
    Ok(Value::List(trs.iter().map(|tr| {
        Ok(Value::Dict(tr.items().iter().map(|(k, v)| Ok((s::int(*k), s::perm(c, v)?))).collect::<Result<_>>()?))
    }).collect::<Result<_>>()?))
}
fn run(c: &Ctx<'_>, name: &str, args: &[Value]) -> Result<Value> {
    let a = |i| t::arg(args, i);
    let opt = |i| args.get(i).filter(|v| !t::is_none(c, v));
    Ok(match name {
        "check_cycles_alt_sym" => Value::Bool(bsgs::check_cycles_alt_sym(&classes::af(c, a(0)?)?)),
        "base_ordering" => s::ints(&bsgs::base_ordering(&usizes(c, a(0)?)?, t::usize_(c, a(1)?)?)),
        "distribute_gens_by_base" => {
            let base = usizes(c, a(0)?)?;
            let gens = afs(c, a(1)?)?;
            let degree = gens.first().map_or(0, |g| g.len());
            distr_out(c, bsgs::distribute_gens_by_base(&base, &gens, degree))?
        }
        "strong_gens_from_distr" => s::perms(c, &bsgs::strong_gens_from_distr(&distribution(c, a(0)?)?))?,
        "strip" => {
            let g = classes::af(c, a(0)?)?;
            let base = usizes(c, a(1)?)?;
            let trs = transversals(c, a(3)?)?;
            let (h, j) = bsgs::strip(&g, &base, &trs);
            Value::Tuple(vec![s::perm(c, &h)?, s::int(j)])
        }
        "orbits_transversals_from_bsgs" => {
            let base = usizes(c, a(0)?)?;
            let distr = distribution(c, a(1)?)?;
            let only = opt(2).map(|v| c.truthy(v)).transpose()?.unwrap_or(false);
            let slp = opt(3).map(|v| c.truthy(v)).transpose()?.unwrap_or(false);
            let (orbs, trs, slps) = bsgs::orbits_transversals_from_bsgs(&base, &distr);
            let trs = trans_out(c, &trs)?;
            if only { return Ok(trs); }
            let orbs = s::int_lists(&orbs);
            if !slp { return Ok(Value::Tuple(vec![orbs, trs])); }
            let slps = Value::List(slps.iter().map(|s| Value::Dict(s.items().iter().map(|(k, w)| (s::int(*k), s::ints(w))).collect())).collect());
            Value::Tuple(vec![orbs, trs, slps])
        }
        "handle_precomputed_bsgs" => {
            let base = usizes(c, a(0)?)?;
            let sg = afs(c, a(1)?)?;
            let degree = sg.first().map_or(0, |g| g.len());
            let distr = match opt(4) { Some(v) => distribution(c, v)?, None => bsgs::distribute_gens_by_base(&base, &sg, degree) };
            let (orbs, trs) = match opt(2) {
                Some(trs) => {
                    let parsed = transversals(c, trs)?;
                    let orbs = match opt(3) {
                        Some(v) => Value::List(s::items(c, v)?.iter().map(|row| usizes(c, row).map(|v| s::ints(&v))).collect::<Result<_>>()?),
                        None => s::int_lists(&parsed.iter().map(|t| t.keys().copied().collect()).collect::<Vec<_>>()),
                    };
                    (orbs, trs.clone())
                }
                None => {
                    let (orbs, trs, _) = bsgs::orbits_transversals_from_bsgs(&base, &distr);
                    let orbs = opt(3).cloned().unwrap_or_else(|| s::int_lists(&orbs));
                    (orbs, trans_out(c, &trs)?)
                }
            };
            Value::Tuple(vec![trs, orbs, distr_out(c, distr)?])
        }
        "remove_gens" => {
            let base = usizes(c, a(0)?)?;
            let sg = afs(c, a(1)?)?;
            let orbs = opt(2).map(|v| s::items(c, v)?.iter().map(|v| usizes(c, v)).collect::<Result<Vec<_>>>()).transpose()?;
            let distr = opt(3).map(|v| distribution(c, v)).transpose()?;
            s::perms(c, &bsgs::remove_gens(&base, &sg, orbs.as_deref(), distr))?
        }
        _ => return Err(Error::NotImplemented(name.into()).into()),
    })
}
pub static UTIL: Op = Op::function(
    "comb_util", "sympy_bela.ext._slim_cb1.comb_util",
    &[pos("op", Ty::Str), varargs("args", Ty::Any)], Ty::Any,
    |c, a| run(c, &c.string(&a.value(0), "op")?, &a.varargs),
).borrow_objects();
crate::register_ops! { UTIL, }
