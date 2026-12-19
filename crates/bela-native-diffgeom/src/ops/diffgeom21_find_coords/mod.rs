//! Native coordinate discovery with actual field-owner metadata.
use super::diffgeom21_model as model;
use crate::object::{attr, iter, set};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_diffgeom::Role;

pub static FIND_COORDS: Op = Op::function(
    "_find_coords",
    "sympy.diffgeom.diffgeom._find_coords",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    find_coords,
)
.borrow_objects();
fn find_coords(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let fields = if c.host.exports_containers() {
        let scalar = model::resolve(c, "BaseScalarField")?;
        let vector = model::resolve(c, "BaseVectorField")?;
        iter::items(c, &attr::call(c, &value, "atoms", vec![scalar, vector])?)?
    } else if crate::object::instance::basic(&value).is_some()
        || c.host.basic_expr(&value)?.is_some()
    {
        let node = model::node(c, &value)?;
        bela_core::traverse::post_order(std::slice::from_ref(&node))
            .into_iter()
            .filter(|node| {
                matches!(
                    model::role(node),
                    Some(Role::BaseScalarField | Role::BaseVectorField)
                )
            })
            .map(Value::Expr)
            .collect()
    } else {
        let scalar = model::resolve(c, "BaseScalarField")?;
        let vector = model::resolve(c, "BaseVectorField")?;
        iter::items(c, &attr::call(c, &value, "atoms", vec![scalar, vector])?)?
    };
    let coordinates = set::new(c, set::Flavor::Set)?;
    for field in fields {
        set::add(c, &coordinates, attr::get(c, &field, "_coord_sys")?)?;
    }
    let coordinates = Value::Shared(coordinates.object());
    if c.host.exports_containers() {
        Ok(coordinates)
    } else {
        // This freshly returned set has no retained container identity. Publish
        // each genuine owner before constructing the runtime set; a native
        // mutable set candidate cannot hash provisional owner candidates (G12).
        Ok(Value::Set(iter::items(c, &coordinates)?))
    }
}
crate::register_ops! { FIND_COORDS }
