//! CB1 group properties/private hooks. Public algorithms share their existing
//! table kernels rather than retaining a second implementation in PyO3.
use crate::{Ctx, Result, Value};
use crate::object::slot;
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::ops::combinatorics::{group, support as s};
use super::slim_cb1_support as t;
use bela_combinatorics::{group::{named, orbits, props}, perm::Af};
use bela_core::Error;

fn usizes(c: &Ctx<'_>, v: &Value) -> Result<Vec<usize>> {
    s::items(c, v)?.iter().map(|v| t::usize_(c, v)).collect()
}
fn afs(c: &Ctx<'_>, v: &Value) -> Result<Vec<Af>> {
    s::items(c, v)?.iter().map(|v| s::af(c, v)).collect()
}
fn pr_step(c: &Ctx<'_>, v: &Value) -> Result<(usize, usize, i64, i64)> {
    let get = |k| slot::get_item(c, v, &Value::str(k));
    Ok((t::usize_(c, &get("s")?)?, t::usize_(c, &get("t")?)?, t::i64_(c, &get("x")?)?, t::i64_(c, &get("e")?)?))
}
fn invoke(c: &Ctx<'_>, name: &str, mut values: Vec<Value>) -> Result<Value> {
    let op = crate::find(name).ok_or_else(|| Error::NotImplemented(name.into()))?;
    // The legacy optional arguments treated explicit None as omitted.
    for (value, param) in values.iter_mut().zip(op.params) {
        if matches!(value, Value::None) && let Some(default) = param.default {
            *value = default.value();
        }
    }
    op.run(c, &crate::bind::bind(op, values, Vec::<(&str, Value)>::new())?)
}
fn run(c: &Ctx<'_>, obj: &Value, name: &str, args: &[Value]) -> Result<Value> {
    let st = group::group_ref(c, obj)?;
    let mut rng = t::Random::global(c)?;
    let a = |i| t::arg(args, i);
    let opt = |i| args.get(i).filter(|v| !matches!(v, Value::None));
    let flag = |i, default| opt(i).map(|v| c.truthy(v)).transpose().map(|v| v.unwrap_or(default));
    macro_rules! g { () => { st.borrow_mut().g }; }
    Ok(match name {
        "degree" => s::int(g!().degree),
        "generators" => s::perms(c, &g!().gens)?,
        "identity" => s::perm(c, &g!().identity())?,
        "is_abelian" => Value::Bool(g!().is_abelian()),
        "is_trivial" => Value::Bool(g!().is_trivial()),
        "is_cyclic" => Value::Bool(g!().is_cyclic()),
        "is_dihedral" => Value::Bool(g!().is_dihedral()),
        "transitivity_degree" => s::int(g!().transitivity_degree()),
        "max_div" => s::int(g!().max_div()),
        "base" => s::ints(&g!().base()),
        "strong_gens" => s::perms(c, &g!().strong_gens())?,
        "basic_orbits" => s::int_lists(&g!().basic_orbits()),
        "basic_transversals" => {
            let trs = g!().basic_transversals();
            Value::List(trs.iter().map(|tr| Ok(Value::Dict(tr.items().iter().map(|(k, p)| Ok((s::int(*k), s::perm(c, p)?))).collect::<Result<_>>()?))).collect::<Result<_>>()?)
        }
        "basic_stabilizers" => {
            let groups = g!().basic_stabilizers();
            Value::List(groups.into_iter().map(|gens| group::group_value(c, bela_combinatorics::group::series::group(gens))).collect::<Result<_>>()?)
        }
        "elements" => s::perms(c, &g!().elements())?,
        "_schreier_sims" => {
            let degree = g!().degree;
            let base = opt(0).map(|v| s::points_below(c, v, degree)).transpose()?;
            g!().schreier_sims_with_base(base.as_deref());
            Value::None
        }
        "is_solvable" | "is_nilpotent" | "is_perfect" | "is_symmetric" | "is_alternating" => {
            let result = st.with_callbacks(|g| {
                let result = match name {
                    "is_solvable" => g.is_solvable(&mut rng),
                    "is_nilpotent" => g.is_nilpotent(&mut rng),
                    "is_perfect" => g.is_perfect(&mut rng),
                    "is_symmetric" => g.is_sym_or_alt(true, &mut rng),
                    _ => g.is_sym_or_alt(false, &mut rng),
                };
                result.map_err(|e| rng.fail(e))
            })?;
            Value::Bool(result)
        }
        "_eval_is_alt_sym_naive" => {
            let (sym, alt) = (flag(0, false)?, flag(1, false)?);
            Value::Bool(g!().is_alt_sym_naive(sym, alt).map_err(s::cerr)?)
        }
        "_eval_is_alt_sym_monte_carlo" => {
            let eps = opt(0).map(|v| c.host.float(v)).transpose()?.unwrap_or(0.05);
            let perms = opt(1).map(|v| afs(c, v)).transpose()?;
            Value::Bool(st.with_callbacks(|g| g.is_alt_sym_monte_carlo(eps, perms.as_deref(), &mut rng).map_err(|e| rng.fail(e)))?)
        }
        "_random_pr_init" => {
            let r = t::usize_(c, a(0)?)?;
            let n = t::usize_(c, a(1)?)?;
            let prec = opt(2).map(|v| (0..n).map(|i| pr_step(c, &slot::get_item(c, v, &s::int(i))?)).collect::<Result<Vec<_>>>()).transpose()?;
            st.with_callbacks(|g| g.random_pr_init(r, n, prec.as_deref(), &mut rng).map_err(|e| rng.fail(e)))?;
            Value::None
        }
        "schreier_sims_random" => {
            let degree = g!().degree;
            let base = opt(0).map(|v| s::points_below(c, v, degree)).transpose()?.unwrap_or_default();
            let gens = opt(1).map(|v| s::afs_of_degree(c, v, degree)).transpose()?;
            let consec = opt(2).map(|v| t::usize_(c, v)).transpose()?.unwrap_or(10);
            let prec = opt(3).map(|v| afs(c, &slot::get_item(c, v, &Value::str("g"))?)).transpose()?;
            let (base, gens) = st.with_callbacks(|g| g.schreier_sims_random(&base, gens.as_deref(), consec, prec, &mut rng).map_err(|e| rng.fail(e)))?;
            Value::Tuple(vec![s::ints(&base), s::perms(c, &gens)?])
        }
        "_p_elements_group" => {
            let p = t::bigint(c, a(0)?)?;
            let group = g!().p_elements_group(&p).map_err(s::cerr)?;
            group::group_value(c, group)?
        }
        "_sylow_alt_sym" => {
            let p = t::usize_(c, a(0)?)?;
            s::perms(c, &g!().sylow_alt_sym(p).map_err(s::cerr)?)?
        }
        "_coset_representative" => {
            let p = s::af(c, a(0)?)?;
            let other = group::group_ref(c, a(1)?)?;
            let p = st.with_two(&other, |g, h| g.coset_representative(&p, h)).map_err(s::cerr)?;
            s::perm(c, &p)?
        }
        "mul" => {
            let other = group::group_ref(c, a(0)?)?;
            group::group_value(c, named::group_product(&st.snapshot(), &other.snapshot()))?
        }
        _ => {
            let mut values = vec![obj.clone()];
            values.extend_from_slice(args);
            return invoke(c, &format!("PermutationGroup.{name}"), values);
        }
    })
}
fn orbit(c: &Ctx<'_>, degree: usize, gens: &[Af], alpha: &Value, action: Option<&str>) -> Result<Value> {
    if let Ok(a) = t::usize_(c, alpha) { return Ok(Value::Set(orbits::orbit(degree, gens, a).into_iter().map(s::int).collect())); }
    let pts = usizes(c, alpha)?;
    let action = action.unwrap_or("tuples");
    if pts.len() == 1 || action == "union" { return Ok(Value::Set(orbits::orbit_union(degree, gens, &pts).into_iter().map(s::int).collect())); }
    let orb = match action { "tuples" => orbits::orbit_tuples(gens, &pts), "sets" => orbits::orbit_sets(gens, &pts), _ => return Ok(Value::None) };
    Ok(Value::Set(orb.iter().map(|v| Value::Tuple(v.iter().map(|i| s::int(*i)).collect())).collect()))
}
pub static GROUP: Op = Op::function(
    "comb_group", "sympy_bela.ext._slim_cb1.comb_group", &[pos("obj", Ty::Any), pos("op", Ty::Str), varargs("args", Ty::Any)], Ty::Any,
    |c, a| run(c, &a.value(0), &c.string(&a.value(1), "op")?, &a.varargs),
);
pub static ORBIT: Op = Op::function(
    "comb_orbit", "sympy_bela.ext._slim_cb1.comb_orbit", &[pos("degree", Ty::Any), pos("gens", Ty::Any), pos("alpha", Ty::Any), opt("action", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let action = a.value(3);
        let action = if matches!(action, Value::None) { None } else { Some(c.string(&action, "action")?) };
        orbit(c, t::usize_(c, &a.value(0))?, &afs(c, &a.value(1))?, &a.value(2), action.as_deref())
    },
);
pub static DISTINCT: Op = Op::function(
    "comb_distinct_primes_lemma", "sympy_bela.ext._slim_cb1.comb_distinct_primes_lemma", &[pos("primes", Ty::Any)], Ty::Any,
    |c, a| {
        let primes = s::items(c, &a.value(0))?.iter().map(|v| t::bigint(c, v)).collect::<Result<Vec<_>>>()?;
        Ok(if props::distinct_primes_lemma(&primes) { Value::Bool(true) } else { Value::None })
    },
);
pub static ORBIT_FN: Op = Op::function(
    "comb_orbit_fn", "sympy_bela.ext._slim_cb1.comb_orbit_fn",
    &[pos("op", Ty::Str), pos("degree", Ty::Any), pos("gens", Ty::Any), opt("alpha", Ty::Any, Lit::None), opt("flag", Ty::Truthy, Lit::Bool(false)), opt("slp", Ty::Truthy, Lit::Bool(false))], Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "op")?;
        let d = t::usize_(c, &a.value(1))?;
        let alpha = a.value(3);
        let alpha = if matches!(alpha, Value::None) { 0 } else { t::usize_(c, &alpha)? };
        let flag = t::bool_(c, &a.value(4))?;
        let slp = t::bool_(c, &a.value(5))?;
        let gens = afs(c, &a.value(2))?;
        Ok(match name.as_str() {
            "orbits" => Value::List(orbits::orbits(d, &gens).into_iter().map(|v| Value::Set(v.into_iter().map(s::int).collect())).collect()),
            "stabilizer" => s::perms(c, &orbits::stabilizer_checked(d, &gens, alpha).map_err(s::cerr)?)?,
            "orbit_transversal" => {
                let mut slps = Vec::new();
                let mut values = Vec::new();
                for (p, u, w) in orbits::orbit_transversal(d, &gens, alpha) {
                    slps.push((s::int(p), s::ints(&w)));
                    let u = s::perm(c, &u)?;
                    values.push(if flag { Value::Tuple(vec![s::int(p), u]) } else { u });
                }
                let values = Value::List(values);
                if slp { Value::Tuple(vec![values, Value::Dict(slps)]) } else { values }
            }
            _ => return Err(Error::InvalidArgument(name).into()),
        })
    },
);
crate::register_ops! { GROUP, ORBIT, DISTINCT, ORBIT_FN, }
