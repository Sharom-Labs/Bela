//! CB1 permutation constructors, cached properties and legacy entry points.
use num_traits::ToPrimitive;
use crate::{Ctx, Result, Value};
use crate::object::{attr, poisoned};
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::ops::{combinatorics::support as s, slim_cb1_perm_state as ps};
use super::{slim_cb1_classes as classes, slim_cb1_support as t};
use bela_combinatorics::{perm::{self, Af, forms, rank, stats}, pyset::{int_hash, tuple_hash}};
use bela_core::Error;

fn integer(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    s::py_int(c, v)?.to_i64().ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()).into())
}
fn as_int(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    let f = c.host.module_value("sympy.ntheory._util", "as_int", Value::Builtin("as_int"))?;
    t::i64_(c, &c.call_value(&f, vec![v.clone()])?)
}
fn array(c: &Ctx<'_>, v: &Value) -> Result<Af> { t::map_iter(c, v, |v| t::usize_(c, &v)) }
pub fn of_class(c: &Ctx<'_>, class: &Value, af: Af) -> Result<Value> {
    let value = ps::node(c, class, &af)?;
    ps::constructed(c, value, af)
}
fn like(c: &Ctx<'_>, obj: &Value, af: Af) -> Result<Value> {
    if c.host.exports_containers() { of_class(c, &c.host.class_of(obj)?, af) }
    else { let value = s::perm_like(c, obj, &af)?; ps::constructed(c, value, af) }
}
fn optional(c: &Ctx<'_>, obj: &Value, af: Option<Af>) -> Result<Value> { af.map_or(Ok(Value::None), |a| like(c, obj, a)) }
fn new(c: &Ctx<'_>, cls: &Value, args: &Value, size: &Value) -> Result<Value> {
    let size = if t::is_none(c, size) { None } else { Some(integer(c, size)?) };
    let args = c.host.tuple_items(args)?;
    if args.is_empty() {
        let size = size.unwrap_or(0).max(0);
        forms::check_size(size).map_err(s::cerr)?;
        return of_class(c, cls, perm::identity(size as usize));
    }
    if args.len() > 1 {
        let pts = args.iter().map(|v| as_int(c, v)).collect::<Result<Vec<_>>>()?;
        return of_class(c, cls, forms::from_cycle_args(&pts, size).map_err(s::cerr)?);
    }
    let a = &args[0];
    let instance = if c.host.exports_containers() { c.host.instance_of(a, cls)? } else { s::try_af(c, a)?.is_some() };
    if instance {
        let af = ps::state(c, a)?.lock().map_err(poisoned)?.af.clone();
        if size.is_none_or(|s| s == af.len() as i64) { return Ok(a.clone()); }
        return of_class(c, cls, forms::from_array(&af.iter().map(|x| *x as i64).collect::<Vec<_>>(), size).map_err(s::cerr)?);
    }
    if classes::is_cycle(c, a)? { return of_class(c, cls, classes::cycle(c, a)?.list(size).map_err(s::cerr)?); }
    if !c.host.is_sequence(a)? {
        let n = t::i64_(c, a).or_else(|_| integer(c, a))?;
        return of_class(c, cls, forms::identity_upto(n, size).map_err(s::cerr)?);
    }
    let items = crate::object::iter::items(c, a)?;
    let seqs = items.iter().map(|v| c.host.is_sequence(v)).collect::<Result<Vec<_>>>()?;
    if seqs.iter().any(|s| *s) && seqs.iter().any(|s| !s) {
        return Err(s::value_error("Permutation argument must be a list of ints, a list of lists, Permutation or Cycle."));
    }
    let af = if seqs.first() == Some(&true) {
        let cycles = items.iter().map(|v| t::map_iter(c, v, |v| integer(c, &v))).collect::<Result<Vec<_>>>()?;
        forms::from_cycles(&cycles, size).map_err(s::cerr)?
    } else { forms::from_array(&items.iter().map(|v| integer(c, v)).collect::<Result<Vec<_>>>()?, size).map_err(s::cerr)? };
    of_class(c, cls, af)
}
fn run(c: &Ctx<'_>, obj: &Value, name: &str, arg: &Value) -> Result<Value> {
    let state = ps::state(c, obj)?;
    let a = state.lock().map_err(poisoned)?.af.clone();
    let n = a.len();
    let arg_int = || if t::is_none(c, arg) { Ok(None) } else { integer(c, arg).map(Some) };
    Ok(match name {
        "array_form" => s::ints(&a), "size" => s::int(n),
        "list" if a.is_empty() && arg_int()?.is_none() => Value::List(Vec::new()),
        "list" => s::ints(&forms::list(&a, arg_int()?).map_err(s::cerr)?),
        "cyclic_form" => s::int_lists(&state.lock().map_err(poisoned)?.cyclic()),
        "_cyclic_form" => state.lock().map_err(poisoned)?.cyclic.as_ref().map_or(Value::None, |v| s::int_lists(v)),
        "_rank" => state.lock().map_err(poisoned)?.rank.clone().map_or(Value::None, s::big),
        "full_cyclic_form" => s::int_lists(&forms::full_cyclic_form(&a)),
        "cycle_structure" => Value::Dict(forms::cycle_structure(&a).into_iter().map(|(k, v)| (s::int(k), s::int(v))).collect()),
        "cycles" => s::int(forms::full_cyclic_form(&a).len()),
        "support" => s::ints(&forms::support(&a)),
        "invert" => like(c, obj, perm::invert(&a))?,
        "pow" if t::is_none(c, arg) => like(c, obj, a)?,
        "pow" => like(c, obj, perm::pow_big(&a, &s::py_int(c, arg)?))?,
        "transpositions" => Value::List(stats::transpositions(&a).into_iter().map(|(a, b)| Value::Tuple(vec![s::int(a), s::int(b)])).collect()),
        "next_lex" if a.is_empty() => return Err(s::index_error()),
        "next_lex" => optional(c, obj, rank::next_lex(&a))?,
        "next_nonlex" => optional(c, obj, rank::next_nonlex(&a))?,
        "next_trotterjohnson" => optional(c, obj, rank::next_trotterjohnson(&a))?,
        "rank" => s::big(state.lock().map_err(poisoned)?.rank()),
        "add" => {
            use num_integer::Integer as _;
            let other = t::bigint(c, arg).map_err(|_| s::type_error(format!("unsupported operand type(s) for +: 'int' and '{}'", c.host.type_name(arg))))?;
            let r = state.lock().map_err(poisoned)?.rank();
            let k = (r + other).mod_floor(&rank::factorial(n));
            let p = like(c, obj, rank::unrank_lex(n, &k))?;
            ps::state(c, &p)?.lock().map_err(poisoned)?.rank = Some(k);
            p
        }
        "rank_nonlex" => {
            let inv = if t::is_none(c, arg) { None } else { Some(array(c, arg)?) };
            if inv.as_ref().is_some_and(|inv| inv.len() != n) {
                return Err(s::value_error("The permutations must be of equal size."));
            }
            s::big(rank::rank_nonlex(&a, inv.as_deref()))
        }
        "rank_trotterjohnson" => s::big(rank::rank_trotterjohnson(&a)),
        "cardinality" => s::big(rank::factorial(n)),
        "parity" => s::int(if state.lock().map_err(poisoned)?.cyclic.is_some() { (n - forms::full_cyclic_form(&a).len()) % 2 } else { perm::parity(&a) }),
        "is_identity" => Value::Bool(perm::is_identity(&a)),
        "ascents" => s::ints(&stats::ascents(&a)), "descents" => s::ints(&stats::descents(&a)),
        "max" => s::int(stats::max(&a).map_err(s::cerr)?), "min" => s::int(stats::min(&a).map_err(s::cerr)?),
        "inversions" => s::int(rank::inversions(&a)),
        "order" if perm::is_identity(&a) => Value::int(1),
        "order" => s::integer(c, stats::order(&a)), "index" => s::int(stats::index(&a)),
        "runs" => s::int_lists(&stats::runs(&a)), "inversion_vector" => s::ints(&rank::inversion_vector(&a)),
        "precedence_matrix" | "adjacency_matrix" => {
            let matrix = if name == "precedence_matrix" { stats::precedence_matrix(&a) } else { stats::adjacency_matrix(&a) };
            Value::List(matrix.iter().map(|row| Value::List(row.iter().map(|v| Value::int(i64::from(*v))).collect())).collect())
        }
        "resize" => {
            let k = arg_int()?.unwrap_or(n as i64);
            if k < 0 { return Err(s::value_error("negative size")); }
            match forms::resize(&a, k as usize).map_err(s::cerr)? { Some(af) => of_class(c, &classes::perm_class(), af)?, None => obj.clone() }
        }
        "call" => {
            let i = as_int(c, arg)?;
            if i < 0 || i >= n as i64 { return Err(s::type_error(format!("{} should be an integer between 0 and {}", i, n as i64 - 1))); }
            s::int(*a.get(i as usize).ok_or_else(s::index_error)?)
        }
        "hash" => {
            let name = if c.host.exports_containers() { attr::get(c, &c.host.class_of(obj)?, "__name__")? }
                else { Value::str(&c.host.type_name(obj)) };
            let h0 = c.host.hash_value(&name)?;
            Value::int(tuple_hash(std::iter::once(h0).chain(a.iter().map(|x| int_hash(*x as i64))).collect::<Vec<_>>().into_iter()))
        }
        "str" | "repr" => {
            let cyclic = if t::is_none(c, arg) { true } else { c.truthy(arg)? };
            Value::str(&bela_combinatorics::slim_cb1_perm::print(&a, cyclic, name == "repr"))
        }
        _ => return Err(Error::NotImplemented(format!("Permutation.{name}")).into()),
    })
}
fn binary(c: &Ctx<'_>, obj: &Value, name: &str, other: &Value) -> Result<Value> {
    if !classes::is_perm(c, obj)? { return Err(s::type_error(format!("expected a Permutation, not {}", c.host.type_name(obj)))); }
    if !classes::is_perm(c, other)? { return Err(s::type_error(format!("expected a Permutation, not {}", c.host.type_name(other)))); }
    let a = ps::state(c, obj)?.lock().map_err(poisoned)?.af.clone();
    let b = ps::state(c, other)?.lock().map_err(poisoned)?.af.clone();
    Ok(match name {
        "mul" => like(c, obj, perm::mul(&a, &b))?, "mul_inv" => {
            let (a, b) = perm::same_degree(&a, &b);
            like(c, obj, perm::mul_inv(&a, &b))?
        },
        "xor" | "commutator" => {
            if a.len() != b.len() { return Err(s::value_error("The permutations must be of equal size.")); }
            like(c, obj, if name == "xor" { perm::conjugate(&a, &b) } else { perm::commutator(&a, &b) })?
        }
        "commutes_with" => {
            let (a, b) = perm::same_degree(&a, &b);
            Value::Bool(perm::commutes_with(&a, &b))
        }
        "precedence_distance" => Value::int(stats::precedence_distance(&a, &b).map_err(s::cerr)?),
        "adjacency_distance" => Value::int(stats::adjacency_distance(&a, &b).map_err(s::cerr)?),
        "positional_distance" => s::int(stats::positional_distance(&a, &b).map_err(s::cerr)?),
        _ => return Err(Error::NotImplemented(format!("Permutation.{name}")).into()),
    })
}
pub static NEW: Op = Op::function("comb_perm_new", "sympy_bela.ext._slim_cb1.comb_perm_new", &[pos("cls", Ty::Any), pos("args", Ty::Any), opt("size", Ty::Any, Lit::None)], Ty::Any, |c, a| new(c, &a.value(0), &a.value(1), &a.value(2))).borrow_objects();
pub static AF_NEW: Op = Op::function("comb_perm_af_new", "sympy_bela.ext._slim_cb1.comb_perm_af_new", &[pos("cls", Ty::Any), pos("af", Ty::Any)], Ty::Any, |c, a| of_class(c, &a.value(0), array(c, &a.value(1))?)).borrow_objects();
pub static PERM: Op = Op::function("comb_perm", "sympy_bela.ext._slim_cb1.comb_perm", &[pos("obj", Ty::Any), pos("op", Ty::Str), opt("arg", Ty::Any, Lit::None)], Ty::Any, |c, a| run(c, &a.value(0), &c.string(&a.value(1), "op")?, &a.value(2))).borrow_objects();
pub static BINARY: Op = Op::function("comb_perm2", "sympy_bela.ext._slim_cb1.comb_perm2", &[pos("obj", Ty::Any), pos("op", Ty::Str), pos("other", Ty::Any)], Ty::Any, |c, a| binary(c, &a.value(0), &c.string(&a.value(1), "op")?, &a.value(2))).borrow_objects();
pub static AF: Op = Op::function("comb_af", "sympy_bela.ext._slim_cb1.comb_af", &[pos("op", Ty::Str), varargs("args", Ty::Any)], Ty::Any, |c, a| {
    let arrays = a.varargs.iter().map(|v| array(c, v)).collect::<Result<Vec<_>>>()?;
    let name = c.string(&a.value(0), "op")?;
    let points = arrays.iter().map(Vec::len).min().unwrap_or(0);
    if matches!(name.as_str(), "invert" | "parity" | "commutes_with") && arrays.iter().flatten().any(|&i| i >= points) {
        return Err(s::index_error());
    }
    Ok(match name.as_str() {
        "rmul" => s::ints(&perm::try_rmuln(&[&arrays[0], &arrays[1]]).ok_or_else(s::index_error)?),
        "rmuln" => { if arrays.is_empty() { return Err(s::value_error("String must not be empty")); } s::ints(&perm::try_rmuln(&arrays.iter().map(|a| a.as_slice()).collect::<Vec<_>>()).ok_or_else(s::index_error)?) }
        "invert" => s::ints(&perm::invert(&arrays[0])), "parity" => s::int(perm::parity(&arrays[0])),
        "commutes_with" => Value::Bool(perm::commutes_with(&arrays[0], &arrays[1])),
        _ => return Err(Error::NotImplemented(format!("_af_{name}")).into()),
    })
});
pub static AF_POW: Op = Op::function("comb_af_pow", "sympy_bela.ext._slim_cb1.comb_af_pow", &[pos("a", Ty::Any), pos("n", Ty::Any)], Ty::Any, |c, a| {
    let array = array(c, &a.value(0))?; let n = t::i64_(c, &a.value(1))?;
    if array.iter().any(|&i| i >= array.len()) { return Err(s::index_error()); }
    Ok(s::ints(&perm::pow(&array, n)))
});
crate::register_ops! { NEW, AF_NEW, PERM, BINARY, AF, AF_POW, }
