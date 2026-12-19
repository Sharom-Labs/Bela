//! CB1 permutation-group construction and live cache attributes.
use crate::{Ctx, Result, Value};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::combinatorics::{group, group_state as gs, support as s};
use super::{slim_cb1_classes as classes, slim_cb1_support as t};
use bela_core::Error;

fn state(c: &Ctx<'_>, value: &Value) -> Result<gs::GroupRef> {
    group::group_ref(c, &classes::expression(c, value)?)
}
fn usizes(c: &Ctx<'_>, value: &Value) -> Result<Vec<usize>> {
    s::items(c, value)?.iter().map(|v| t::usize_(c, v)).collect()
}
fn arrays(c: &Ctx<'_>, value: &Value) -> Result<Vec<Vec<usize>>> {
    s::items(c, value)?.iter().map(|v| usizes(c, v)).collect()
}
fn boolean(v: Option<bool>) -> Value { v.map_or(Value::None, Value::Bool) }
fn optional(v: Option<usize>) -> Value { v.map_or(Value::None, s::int) }

pub fn get(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    let st = state(c, value)?;
    let g = &st.borrow().g;
    Ok(match name {
        "_order" => g.order.clone().map_or(Value::None, |n| if g.order_is_integer { s::integer(c, n) } else { s::big(n) }),
        "_degree" => s::int(g.degree),
        "_is_abelian" => boolean(g.is_abelian), "_is_transitive" => boolean(g.is_transitive),
        "_is_sym" => boolean(g.is_sym), "_is_alt" => boolean(g.is_alt),
        "_is_primitive" => boolean(g.is_primitive), "_is_nilpotent" => boolean(g.is_nilpotent),
        "_is_solvable" => boolean(g.is_solvable), "_is_trivial" => boolean(g.is_trivial),
        "_is_perfect" => boolean(g.is_perfect), "_is_cyclic" => boolean(g.is_cyclic),
        "_is_dihedral" => boolean(g.is_dihedral),
        "_transitivity_degree" => optional(g.transitivity_degree), "_max_div" => optional(g.max_div),
        "_r" => s::int(g.gens.len()), "_base" => s::ints(&g.base),
        "_strong_gens" => s::perms(c, &g.strong_gens)?, "_basic_orbits" => s::int_lists(&g.basic_orbits),
        "_random_gens" => s::int_lists(&g.random_gens), "_elements" => s::perms(c, &g.elements)?,
        "_generators" => s::perms(c, &g.gens)?,
        _ => return Err(Error::Attribute(name.into()).into()),
    })
}
pub fn set(c: &Ctx<'_>, value: &Value, name: &str, input: &Value) -> Result<()> {
    let st = state(c, value)?;
    // Decode/callback without a state guard. In particular __bool__/__int__
    // may reenter this very group, and must never run under its RwLock.
    match name {
        "_order" => {
            let symbolic = !c.host.instance_of(input, &classes::builtin(c, "int"))?;
            st.borrow_mut().g.order_is_integer = symbolic;
            let order = if t::is_none(c, input) { None } else {
                Some(t::bigint(c, input).or_else(|_| s::py_int(c, input))?)
            };
            st.borrow_mut().g.order = order;
        }
        "_degree" => { let n = t::usize_(c, input)?; st.borrow_mut().g.degree = n; }
        "_base" => { let v = usizes(c, input)?; st.borrow_mut().g.base = v; }
        "_random_gens" => { let v = arrays(c, input)?; st.borrow_mut().g.random_gens = v; }
        "_transitivity_degree" | "_max_div" => {
            let n = if t::is_none(c, input) { None } else { Some(t::usize_(c, input)?) };
            if name == "_max_div" { st.borrow_mut().g.max_div = n; } else { st.borrow_mut().g.transitivity_degree = n; }
        }
        "_is_abelian" | "_is_transitive" | "_is_sym" | "_is_alt" | "_is_primitive" |
        "_is_nilpotent" | "_is_solvable" | "_is_trivial" | "_is_perfect" | "_is_cyclic" | "_is_dihedral" => {
            let b = if t::is_none(c, input) { None } else { Some(c.truthy(input)?) };
            let g = &mut st.borrow_mut().g;
            match name {
                "_is_abelian" => g.is_abelian = b, "_is_transitive" => g.is_transitive = b,
                "_is_sym" => g.is_sym = b, "_is_alt" => g.is_alt = b,
                "_is_primitive" => g.is_primitive = b, "_is_nilpotent" => g.is_nilpotent = b,
                "_is_solvable" => g.is_solvable = b, "_is_trivial" => g.is_trivial = b,
                "_is_perfect" => g.is_perfect = b, "_is_cyclic" => g.is_cyclic = b,
                "_is_dihedral" => g.is_dihedral = b, _ => unreachable!(),
            }
        }
        _ => return Err(Error::Attribute(name.into()).into()),
    }
    Ok(())
}

pub static NEW: Op = Op::function(
    "comb_group_new", "sympy_bela.ext._slim_cb1.comb_group_new",
    &[pos("cls", Ty::Any), pos("args", Ty::Any), opt("dups", Ty::Any, Lit::Bool(true)), opt("degree", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let dups = t::bool_(c, &a.value(2))?;
        let degree = a.value(3);
        let degree = if t::is_none(c, &degree) { None } else { Some(t::usize_(c, &degree)?) };
        let arguments = c.host.tuple_items(&a.value(1))?;
        let decode = |v: &Value| {
            if classes::is_cycle(c, v)? { classes::cycle(c, v)?.list(None).map_err(s::cerr) }
            else { classes::af(c, v) }
        };
        let gens = if arguments.is_empty() { Vec::new() }
            else if c.host.is_sequence(&arguments[0])? { t::map_iter(c, &arguments[0], |v| decode(&v))? }
            else { arguments.iter().map(decode).collect::<Result<Vec<_>>>()? };
        let g = bela_combinatorics::slim_cb1_group::construct(gens, dups, degree).map_err(s::cerr)?;
        let class = c.host.expression_node_class(&a.value(0))?;
        let node = gs::group_node(c.core, class.as_ref(), &g.gens)?;
        gs::attach_new(&node, g);
        Ok(Value::Expr(node))
    },
).borrow_objects();
pub static GET: Op = Op::function(
    "comb_group_get", "sympy_bela.ext._slim_cb1.comb_group_get", &[pos("obj", Ty::Any), pos("name", Ty::Str)], Ty::Any,
    |c, a| get(c, &a.value(0), &c.string(&a.value(1), "name")?),
).borrow_objects();
pub static SET: Op = Op::function(
    "comb_group_set", "sympy_bela.ext._slim_cb1.comb_group_set", &[pos("obj", Ty::Any), pos("name", Ty::Str), pos("value", Ty::Any)], Ty::Any,
    |c, a| { set(c, &a.value(0), &c.string(&a.value(1), "name")?, &a.value(2))?; Ok(Value::None) },
).borrow_objects();
pub static GALOIS_SEARCH: Op = Op::function(
    "_slim_cb1_galois_search", "sympy_bela.ext._slim_cb1._slim_cb1_galois_search", &[pos("targets", Ty::Any)], Ty::Any,
    |c, a| {
        let targets = s::items(c, &a.value(0))?.iter().map(|v| c.string(v, "target")).collect::<Result<Vec<_>>>()?;
        let groups = bela_combinatorics::galois::find_transitive_subgroups_of_s6(&targets);
        Ok(Value::List(groups.into_iter().map(|(name, g)| Ok(Value::Tuple(vec![Value::str(&name), group::group_value(c, g)?]))).collect::<Result<_>>()?))
    },
);
crate::register_ops! { NEW, GET, SET, GALOIS_SEARCH, }
