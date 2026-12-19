//! Source covariant derivative construction and base-operator substitution.
use super::{
    diffgeom21_base_covar as base_covar, diffgeom21_commutator as commutator,
    diffgeom21_model as model, diffgeom21_tensor_call as tensor,
};
use crate::object::{attr, set};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_diffgeom::Role;

pub static COVARDERIVATIVEOP_DUNDER_NEW: Op = Op::method(
    "CovarDerivativeOp.__new__",
    "sympy.diffgeom.diffgeom.CovarDerivativeOp.__new__",
    "CovarDerivativeOp",
    &[
        pos("cls", Ty::Any),
        pos("wrt", Ty::Any),
        pos("christoffel", Ty::Any),
    ],
    Ty::Any,
    covarderivativeop_dunder_new,
)
.staticmethod()
.borrow_objects();
pub static COVARDERIVATIVEOP_DUNDER_CALL: Op = Op::method(
    "CovarDerivativeOp.__call__",
    "sympy.diffgeom.diffgeom.CovarDerivativeOp.__call__",
    "CovarDerivativeOp",
    &[pos("self", Ty::Any), pos("field", Ty::Any)],
    Ty::Any,
    covarderivativeop_dunder_call,
)
.borrow_objects();
fn covarderivativeop_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let wrt = a.value(1);
    let systems = set::new(c, set::Flavor::Set)?;
    for vector in commutator::atoms(c, &wrt, Role::BaseVectorField, "BaseVectorField")? {
        set::add(c, &systems, attr::get(c, &vector, "_coord_sys")?)?;
    }
    if set::len(c, &systems)? > 1 {
        return Err(Error::NotImplemented(String::new()).into());
    }
    if !commutator::vector(c, &wrt)? {
        return Err(Error::InvalidArgument("Covariant derivatives are defined only with respect to vector fields. The supplied argument was not a vector field.".into()).into());
    }
    let christoffel = base_covar::immutable_array(c, a.value(2))?;
    let owner = model::make(
        c,
        Role::CovarDerivativeOp,
        a.value(0),
        vec![wrt.clone(), christoffel.clone()],
    )?;
    attr::set(c, &owner, "_wrt", wrt)?;
    attr::set(c, &owner, "_christoffel", christoffel)?;
    Ok(owner)
}
fn covarderivativeop_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let wrt = attr::get(c, &owner, "_wrt")?;
    let vectors = commutator::atoms(c, &wrt, Role::BaseVectorField, "BaseVectorField")?;
    let mut operators = Vec::new();
    for vector in &vectors {
        let system = attr::get(c, vector, "_coord_sys")?;
        let index = attr::get(c, vector, "_index")?;
        let christoffel = attr::get(c, &owner, "_christoffel")?;
        operators.push(model::construct(
            c,
            "BaseCovarDerivativeOp",
            vec![system, index, christoffel],
        )?);
    }
    let wrt = attr::get(c, &owner, "_wrt")?;
    let substituted = base_covar::subs(c, wrt, &vectors, &operators)?;
    tensor::rcall(c, substituted, vec![a.value(1)])
}
crate::register_ops! { COVARDERIVATIVEOP_DUNDER_NEW, COVARDERIVATIVEOP_DUNDER_CALL }
