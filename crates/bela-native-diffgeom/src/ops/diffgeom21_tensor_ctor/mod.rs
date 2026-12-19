//! Source tensor construction: two live order passes and retained factors.
use super::{diffgeom21_model as model, diffgeom21_orders as orders};
use crate::bind::Args;
use crate::op::{Op, Ty, pos, varargs};
use crate::{Arith, Ctx, Result, Value};
use bela_diffgeom::Role;

pub static TENSORPRODUCT_DUNDER_NEW: Op = Op::method(
    "DiffgeomTensorProduct.__new__",
    "sympy.diffgeom.diffgeom.TensorProduct.__new__",
    "DiffgeomTensorProduct",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    tensorproduct_dunder_new,
)
.staticmethod()
.borrow_objects();

fn total(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let co = orders::call(c, false, vec![value.clone()])?;
    let contra = orders::call(c, true, vec![value.clone()])?;
    crate::raw_ops::binary(c, Arith::Add, &co, &contra)
}
fn tensorproduct_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut scalars = Vec::new();
    for value in &a.varargs {
        if c.truthy(
            &c.host
                .rich_compare("==", &total(c, value)?, &Value::int(0))?,
        )? {
            scalars.push(value.clone());
        }
    }
    let scalar =
        crate::object::base::call_global(c, model::MODULE, "Mul", scalars, vec![], |c, args| {
            let args = args
                .iter()
                .map(|v| Ok(c.core.import(&c.strict_sympify(v)?)?))
                .collect::<Result<Vec<_>>>()?;
            Ok(Value::Expr(c.core.mul(args)?))
        })?;
    let mut fields = Vec::new();
    for value in &a.varargs {
        if c.truthy(&total(c, value)?)? {
            fields.push(value.clone());
        }
    }
    let field = match fields.len() {
        0 => return Ok(scalar),
        1 => fields.remove(0),
        _ => {
            let wedge = model::resolve(c, "WedgeProduct")?;
            let is_wedge = if c.host.exports_containers() {
                c.host.subclass_of(&a.value(0), &wedge)?
            } else {
                let class = c.host.class_identity(&a.value(0))?;
                crate::class_identity::Identity::is_subclass(
                    &class,
                    &model::WEDGEPRODUCT.identity(),
                )?
            };
            let role = if is_wedge {
                Role::WedgeProduct
            } else {
                Role::TensorProduct
            };
            model::make(c, role, a.value(0), fields)?
        }
    };
    // A Basic-backed owner is not a primitive arithmetic operand. Project
    // only after proving the source numeric slots still are Expr's defaults.
    let default = if c.host.exports_containers() {
        let expr = c
            .host
            .module_value("sympy.core.expr", "Expr", Value::Class("Expr".into()))?;
        c.host.scalar_slot_is_default(&scalar, &expr, "__mul__")?
            && c.host.scalar_slot_is_default(&field, &expr, "__rmul__")?
    } else if let Some(state) = crate::object::instance::of(&field) {
        let spec = crate::object::instance::spec(&state)?;
        crate::class_identity::Identity::same(
            &crate::object::instance::class(&state)?,
            &spec.identity(),
        )
    } else {
        matches!(&field, Value::Expr(_))
    };
    if default {
        let left = model::node(c, &scalar)?;
        let right = model::node(c, &field)?;
        if left.is_one() {
            return Ok(field);
        }
        return Ok(Value::Expr(c.core.mul([left, right])?));
    }
    if c.host.exports_containers() {
        return c.host.binary_object("*", &scalar, &field)?.ok_or_else(|| {
            bela_core::Error::Unsupported("tensor scalar multiplication".into()).into()
        });
    }
    crate::raw_ops::binary(c, Arith::Mul, &scalar, &field)
}
crate::register_ops! { TENSORPRODUCT_DUNDER_NEW }
