//! CB1 brute-force test helpers; callbacks and randomness use generic hosts.
use crate::{Ctx, Result, Value};
use crate::object::{iter, poisoned};
use crate::op::{Op, Ty, pos, varargs};
use crate::ops::combinatorics::{group, support as s};
use super::{slim_cb1_classes as classes, slim_cb1_support as t};
use bela_combinatorics::{group::PermGroup, testutil as tu};
use bela_core::Error;

fn state(c: &Ctx<'_>, value: &Value) -> Result<PermGroup> {
    Ok(group::group_ref(c, &classes::expression(c, value)?)?.borrow().g.clone())
}
fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
    match iterator { Value::Iter(f) => (f.lock().map_err(poisoned)?)(), _ => c.host.next_object(iterator) }
}
fn arrays(c: &Ctx<'_>, sequence: &Value) -> Result<Vec<Vec<usize>>> {
    let iterator = iter::of(c, sequence)?;
    let mut result = Vec::new();
    while let Some(value) = next(c, &iterator)? {
        if classes::exact_perm(c, &value)? {
            result.push(classes::af(c, &value)?);
        } else {
            let iterator = iter::of(c, &value)?;
            let mut array = Vec::new();
            while let Some(v) = next(c, &iterator)? { array.push(t::usize_(c, &v)?); }
            result.push(array);
        }
    }
    Ok(result)
}
fn afs(c: &Ctx<'_>, value: &Value) -> Result<Vec<Vec<usize>>> {
    let iterator = iter::of(c, value)?;
    let mut result = Vec::new();
    while let Some(v) = next(c, &iterator)? { result.push(classes::af(c, &v)?); }
    Ok(result)
}
fn run(c: &Ctx<'_>, name: &str, args: &[Value]) -> Result<Value> {
    let a = |i| t::arg(args, i);
    let opt = |i| args.get(i).filter(|v| !t::is_none(c, v));
    Ok(match name {
        "cmp_perm_lists" => Value::Bool(tu::cmp_perm_lists(&arrays(c, a(0)?)?, &arrays(c, a(1)?)?)),
        "naive_list_centralizer" => {
            let mut g = state(c, a(0)?)?;
            let other = state(c, a(1)?)?;
            let af = opt(2).map(|v| c.truthy(v)).transpose()?.unwrap_or(false);
            let v = tu::naive_list_centralizer(&mut g, &other.gens);
            if af { s::int_lists(&v) } else { s::perms(c, &v)? }
        }
        "verify_bsgs" => {
            let g = state(c, a(0)?)?;
            let base = s::items(c, a(1)?)?.iter().map(|v| t::usize_(c, v)).collect::<Result<Vec<_>>>()?;
            let gens = afs(c, a(2)?)?;
            Value::Bool(tu::verify_bsgs(&g, &base, &gens))
        }
        "verify_centralizer" => {
            let mut g = state(c, a(0)?)?;
            let mut arg = state(c, a(1)?)?;
            let centr = opt(2).map(|v| state(c, v)).transpose()?;
            Value::Bool(tu::verify_centralizer(&mut g, &mut arg, centr).map_err(s::cerr)?)
        }
        "verify_normal_closure" => {
            let mut g = state(c, a(0)?)?;
            let gens = afs(c, a(1)?)?;
            let closure = opt(2).map(|v| state(c, v)).transpose()?;
            let mut rng = t::Random::global(c)?;
            let result = tu::verify_normal_closure(&mut g, &gens, closure, &mut rng);
            Value::Bool(result.map_err(|e| rng.fail(e))?)
        }
        _ => return Err(Error::NotImplemented(name.into()).into()),
    })
}
pub static TESTUTIL: Op = Op::function(
    "comb_testutil", "sympy_bela.ext._slim_cb1.comb_testutil",
    &[pos("op", Ty::Str), varargs("args", Ty::Any)], Ty::Any,
    |c, a| run(c, &c.string(&a.value(0), "op")?, &a.varargs),
).borrow_objects();
crate::register_ops! { TESTUTIL, }
