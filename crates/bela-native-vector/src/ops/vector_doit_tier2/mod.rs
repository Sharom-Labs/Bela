//! Component evaluation forwards hints to existing scalar doit operations.
use bela_vector::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_vector::prelude::*;
use crate::object::{attr, iter};
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};

pub static BASISDEPENDENT_DOIT: Op = Op::method(
    "BasisDependent.doit",
    "sympy.vector.basisdependent.BasisDependent.doit",
    "BasisDependent",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    basisdependent_doit,
)
.borrow_objects();

fn basisdependent_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if let Value::Expr(e) = &this
        && let Some(family) = bela_vector::family(e)
    {
        let mut terms = Vec::new();
        for (basis, coefficient) in c.core.components(e)? {
            let scalar = attr::call_kw(
                c,
                &Value::Expr(coefficient),
                "doit",
                vec![],
                a.varkw.clone(),
            )?;
            let term = c.host.mul(c.core, &scalar, &Value::Expr(basis))?;
            terms.push(c.convert(&term)?);
        }
        return Ok(Value::Expr(c.core.basis_add(family, &terms)?));
    }
    let components = attr::get(c, &this, "components")?;
    let keys = iter::of(c, &components)?;
    let mut terms = Vec::new();
    while let Some(basis) = c.host.next_item(&keys)? {
        // The source reads self.components again for each indexed component.
        let components = attr::get(c, &this, "components")?;
        let coefficient = c.host.item_object(c, &components, &basis)?;
        let scalar = attr::call_kw(c, &coefficient, "doit", vec![], a.varkw.clone())?;
        terms.push(c.host.mul(c.core, &scalar, &basis)?);
    }
    let add = attr::get(c, &this, "_add_func")?;
    c.host.call_kw_preserving(&add, terms, vec![])
}

crate::register_ops! { BASISDEPENDENT_DOIT, }
