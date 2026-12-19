//! CB1 polyhedron calculations; callbacks use the shared object protocol.
use crate::{Ctx, Result, Value};
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos};
use crate::ops::combinatorics::support as s;
use super::slim_cb1_support as t;
use bela_combinatorics::polyhedron as ph;
use bela_core::order::sort_key;

macro_rules! helper {
    ($id:ident, $name:literal, [$($p:expr),*], $body:expr) => {
        pub static $id: Op = Op::function($name, concat!("sympy_bela.ext._slim_cb1.", $name), &[$($p),*], Ty::Any, $body).borrow_objects();
    };
}
helper!(MINLEX, "comb_poly_minlex", [pos("face", Ty::Any)], |c, a| {
    let values = s::items(c, &a.value(0))?;
    let keys = values.iter().map(|v| c.host.convert(c.core, v).map(|e| sort_key(&e))).collect::<Result<Vec<_>>>()?;
    let order = ph::minlex_undirected(&keys);
    Ok(Value::Tuple(order.into_iter().map(|i| values[i].clone()).collect()))
});
fn corner(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    t::i64_(c, v).or_else(|_| {
        let method = attr::get(c, v, "__index__")?;
        let value = base::construct(c, &method, vec![], vec![])?;
        t::i64_(c, &value)
    }).map_err(|_| s::type_error("cannot determine truth value of Relational"))
}
helper!(EDGES, "comb_poly_edges", [pos("faces", Ty::Any)], |c, a| {
    let faces = s::items(c, &a.value(0))?.iter().map(|f| {
        s::items(c, f)?.iter().map(|v| corner(c, v)).collect::<Result<Vec<_>>>()
    }).collect::<Result<Vec<_>>>()?;
    Ok(Value::List(ph::edges(&faces).into_iter().map(|(x, y)| Value::Tuple(vec![Value::int(x), Value::int(y)])).collect()))
});
helper!(ROTATE, "comb_poly_rotate", [pos("corners", Ty::Any), pos("af", Ty::Any)], |c, a| {
    let corners = a.value(0);
    let af = s::items(c, &a.value(1))?.iter().map(|v| t::usize_(c, v)).collect::<Result<Vec<_>>>()?;
    if af.len() != slot::len(c, &corners)? { return Err(s::value_error("Polyhedron and Permutation sizes differ.")); }
    Ok(Value::Tuple(af.into_iter().map(|i| c.host.sequence_item(&corners, i)).collect::<Result<_>>()?))
});
helper!(ARRAY_FORM, "comb_poly_array_form", [pos("original", Ty::Any), pos("corners", Ty::Any)], |c, a| {
    let original = s::items(c, &a.value(0))?.iter().map(|v| c.host.convert(c.core, v)).collect::<Result<Vec<_>>>()?;
    let mut indices = vec![];
    for corner in s::items(c, &a.value(1))? {
        let e = c.host.convert(c.core, &corner)?;
        indices.push(original.iter().position(|v| *v == e).ok_or_else(|| s::value_error("corner not in list"))?);
    }
    Ok(s::ints(&indices))
});
helper!(SOLID, "comb_poly_solid", [pos("name", Ty::Str)], |c, a| {
    let name = c.string(&a.value(0), "name")?;
    let solid = ph::solid(&name).ok_or_else(|| s::value_error(name))?;
    Ok(Value::Tuple(vec![s::int(solid.corners), s::int_lists(&solid.faces), s::perms(c, &solid.pgroup)?]))
});
crate::register_ops! { MINLEX, EDGES, ROTATE, ARRAY_FORM, SOLID, }
