//! Source remainder wrappers over ordinary sparse polynomial state.
//! Scaffolded with `just new-op --class sympy.polys.rings.PolyElement`.
pub use super::sparse_element_general14::POLYELEMENT_STRIP_ZERO;
use crate::object::{attr, iter, list};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static POLYELEMENT_TRUNC_GROUND: Op = Op::method(
    "PolyElement.trunc_ground",
    "sympy.polys.rings.PolyElement.trunc_ground",
    "PolyElement",
    &[pos("f", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    trunc_ground,
)
.borrow_objects();
pub static POLYELEMENT_REM_GROUND: Op = Op::method(
    "PolyElement.rem_ground",
    "sympy.polys.rings.PolyElement.rem_ground",
    "PolyElement",
    &[pos("f", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    trunc_ground,
)
.borrow_objects();
pub fn trunc_ground(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let p = a.value(1);
    let zz = c.truthy(&attr::get(
        c,
        &attr::get(c, &attr::get(c, &f, "ring")?, "domain")?,
        "is_ZZ",
    )?)?;
    let mut terms = vec![];
    // The explicit ZZ for-loop keeps its last monom/coeff locals alive; the
    // non-ZZ list comprehension releases its locals before f.new is read.
    let mut bindings = [Value::None, Value::None];
    {
        let iterator = iter::of(c, &attr::call(c, &f, "iterterms", vec![])?)?;
        while let Some(pair) = c.host.next_object(&iterator)? {
            bindings = super::ddm_object10::unpack_shape(c, &pair)?;
            drop(pair);
            let remainder = crate::raw_ops::remainder(c, &bindings[1], &p)?;
            if zz {
                bindings[1] = remainder;
                let half = crate::raw_ops::floor_divide(c, &p, &Value::int(2))?;
                if c.truthy(&c.host.rich_compare(">", &bindings[1], &half)?)? {
                    bindings[1] = crate::raw_ops::binary(c, crate::Arith::Sub, &bindings[1], &p)?;
                }
                terms.push(Value::Tuple(vec![bindings[0].clone(), bindings[1].clone()]));
            } else {
                terms.push(Value::Tuple(vec![bindings[0].clone(), remainder]));
            }
        }
    }
    if !zz {
        bindings = [Value::None, Value::None];
    }
    let poly = attr::call(c, &f, "new", vec![Value::Shared(list::new(terms).object())])?;
    attr::call(c, &poly, "strip_zero", vec![])?;
    drop(bindings);
    Ok(poly)
}
crate::register_ops! { POLYELEMENT_TRUNC_GROUND, POLYELEMENT_REM_GROUND, POLYELEMENT_STRIP_ZERO, }
