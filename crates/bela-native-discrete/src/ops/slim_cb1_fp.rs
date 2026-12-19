//! CB1 finite-presentation helpers and their Source random callback policy.
use crate::{Ctx, Result, Value};
use crate::op::{Op, Ty, pos};
use crate::ops::combinatorics::{group, support as s};
use super::{slim_cb1_classes as classes, slim_cb1_support as t};
use bela_combinatorics::{free_groups::Word, fp_groups::{Order, Presentation, low_index, reidemeister, reindex, simplify, subgroup}};
use bela_core::Error;
fn names(c: &Ctx<'_>, value: &Value) -> Result<Vec<String>> { t::map_iter(c, value, |v| c.string(&v, "name")) }
fn strings(values: Vec<String>) -> Value { Value::List(values.iter().map(|v| Value::str(v)).collect()) }
fn table(c: &Ctx<'_>, value: &Value) -> Result<crate::coset::State> {
    if let Some(object) = c.host.shared_object(value)? && let Some(state) = object.typed::<bela_combinatorics::coset_table::CosetTable>() { return Ok(state); }
    Err(s::type_error("expected coset table state"))
}
fn wrap_table(table: bela_combinatorics::coset_table::CosetTable) -> Value {
    Value::Shared(crate::coset::from_table(table).object())
}
macro_rules! function {
    ($id:ident,$name:literal,[$($p:expr),* $(,)?],$body:expr) => {
        pub static $id: Op = Op::function($name, concat!("sympy_bela.ext._slim_cb1.", $name), &[$($p),*], Ty::Any, $body);
    };
}
function!(LOW_INDEX, "fp_low_index", [pos("ngens", Ty::Any), pos("relators", Ty::Any), pos("n", Ty::Any), pos("y", Ty::Any), pos("limit", Ty::Any)], |c, a| {
    let ngens = t::usize_(c, &a.value(0))?; let n = t::usize_(c, &a.value(2))?; let limit = t::usize_(c, &a.value(4))?;
    let relators = t::words(c, &a.value(1))?; let y = t::words(c, &a.value(3))?;
    Ok(Value::List(low_index::low_index_subgroups(ngens, &relators, n, &y, limit).map_err(crate::rewriting::error)?.into_iter().map(wrap_table).collect()))
});
function!(SIMPLIFY, "fp_simplify", [pos("gens", Ty::Any), pos("rels", Ty::Any), pos("change_gens", Ty::Truthy)], |c, a| {
    let change = t::bool_(c, &a.value(2))?;
    let (g, r) = simplify::simplify_presentation(&t::words(c, &a.value(0))?, &t::words(c, &a.value(1))?, change);
    let indices = g.iter().map(|w| w.0[0].0).collect::<Vec<u32>>();
    let renumbered = r.iter().map(|w| reindex(w, &indices)).collect::<Vec<Word>>();
    Ok(Value::Tuple(vec![t::outs(&g), t::outs(&r), t::outs(&renumbered)]))
});
function!(REIDEMEISTER, "fp_reidemeister", [pos("st", Ty::Any), pos("names", Ty::Any)], |c, a| {
    let state = table(c, &a.value(0))?; let names = names(c, &a.value(1))?;
    let p = reidemeister::reidemeister_presentation(&mut *state.lock().map_err(|_| Error::Runtime("shared coset state poisoned".into()))?, &names).map_err(crate::rewriting::error)?;
    let gnames = p.gens.iter().map(|i| p.names[*i as usize].clone()).collect::<Vec<_>>();
    let rels = if gnames.is_empty() { Vec::new() } else { p.rels.iter().map(|w| reindex(w, &p.gens)).collect() };
    Ok(Value::Tuple(vec![strings(gnames), t::outs(&rels), t::outs(&p.elems)]))
});
function!(ORDER, "fp_order", [pos("ngens", Ty::Any), pos("relators", Ty::Any), pos("names", Ty::Any)], |c, a| {
    let n = t::usize_(c, &a.value(0))?; let names = names(c, &a.value(2))?;
    let p = Presentation::new(n, t::words(c, &a.value(1))?, names);
    let mut rng = t::Random::module(c, "random")?;
    Ok(match p.order(&mut rng).map_err(|e| rng.fail(e))? { Order::Finite(n) => s::big(n), Order::Infinite => Value::None })
});
function!(INFINITE, "fp_is_infinite", [pos("ngens", Ty::Any), pos("relators", Ty::Any)], |c, a| {
    let n = t::usize_(c, &a.value(0))?;
    Ok(Value::Bool(Presentation::new(n, t::words(c, &a.value(1))?, Vec::new()).is_infinite()))
});
function!(FREQUENT, "fp_most_frequent_generator", [pos("ngens", Ty::Any), pos("relators", Ty::Any)], |c, a| {
    let n = t::usize_(c, &a.value(0))?;
    Ok(t::out(&Presentation::new(n, t::words(c, &a.value(1))?, Vec::new()).most_frequent_generator()))
});
function!(RANDOM, "fp_random", [pos("ngens", Ty::Any)], |c, a| {
    let p = Presentation::new(t::usize_(c, &a.value(0))?, Vec::new(), Vec::new());
    let mut rng = t::Random::module(c, "random")?;
    Ok(t::out(&p.random(&mut rng).map_err(|e| rng.fail(e))?))
});
function!(FINITE_INDEX, "fp_finite_index_subgroup", [pos("ngens", Ty::Any), pos("relators", Ty::Any)], |c, a| {
    let n = t::usize_(c, &a.value(0))?;
    let p = Presentation::new(n, t::words(c, &a.value(1))?, Vec::new());
    let mut rng = t::Random::module(c, "random")?;
    Ok(match p.finite_index_subgroup(&mut rng).map_err(|e| rng.fail(e))? { Some((half, ct)) => Value::Tuple(vec![t::outs(&half), wrap_table(ct)]), None => Value::None })
});
function!(CONTAINS, "fp_contains", [pos("st", Ty::Any), pos("w", Ty::Any)], |c, a| {
    let state = table(c, &a.value(0))?; let word = t::word(c, &a.value(1))?;
    let contains = subgroup::contains(&*state.lock().map_err(|_| Error::Runtime("shared coset state poisoned".into()))?, &word).map_err(crate::rewriting::error)?;
    Ok(Value::Bool(contains))
});
function!(IMAGES, "fp_perm_images", [pos("st", Ty::Any)], |c, a| {
    let state = table(c, &a.value(0))?;
    let table = state.lock().map_err(|_| Error::Runtime("shared coset state poisoned".into()))?;
    Ok(s::int_lists(&subgroup::generator_permutations(&table)))
});
function!(PRESENTATION, "fp_perm_presentation", [pos("g", Ty::Any)], |c, a| {
    let state = group::group_ref(c, &classes::expression(c, &a.value(0))?)?;
    let mut g = state.snapshot();
    let p = bela_combinatorics::fp_groups::presentation::presentation(&mut g).map_err(crate::rewriting::error)?;
    Ok(match p { None => Value::None, Some(p) => Value::Tuple(vec![strings(p.names), t::outs(&p.relators)]) })
});
function!(STRONG_PRESENTATION, "fp_strong_presentation", [pos("g", Ty::Any)], |c, a| {
    let state = group::group_ref(c, &classes::expression(c, &a.value(0))?)?;
    let mut g = state.snapshot();
    let p = bela_combinatorics::fp_groups::strong_presentation::strong_presentation(&mut g).map_err(crate::rewriting::error)?;
    state.borrow_mut().g = g;
    Ok(Value::Tuple(vec![strings(p.names), t::outs(&p.relators)]))
});
crate::register_ops! { LOW_INDEX, SIMPLIFY, REIDEMEISTER, ORDER, INFINITE, FREQUENT, RANDOM, FINITE_INDEX, CONTAINS, IMAGES, PRESENTATION, STRONG_PRESENTATION, }
