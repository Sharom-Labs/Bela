//! Mechanical Source helper used by minimal_polynomial: turn algebraic
//! number instances into the values returned by their live as_expr method.
//! This is the existing sympy_bela.polys helper, not a minimal-polynomial algorithm.
use crate::object::{attr, class};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static ALGEBRAIC_NUMBERS_AS_VALUES: Op = Op::function(
    "_algebraic_numbers_as_values",
    "sympy_bela.polys._algebraic_numbers_as_values",
    &[pos("ex", Ty::Any)],
    Ty::Any,
    |c: &Ctx<'_>, a: &crate::bind::Args| -> Result<Value> {
        let original = a.value(0);
        let root = c.basic(&original)?;
        let mut stack = vec![root.clone()];
        let mut replacements = bela_core::hash::ExprMap::default();
        while let Some(node) = stack.pop() {
            let value = Value::Expr(node.clone());
            let object = if c.host.exports_containers() {
                value
            } else {
                class::legacy_instance(c, &value)?.unwrap_or(value)
            };
            if c.host
                .truthy(&attr::get(c, &object, "is_AlgebraicNumber")?)?
            {
                let replacement = attr::call(c, &object, "as_expr", vec![])?;
                replacements.insert(node.clone(), c.basic(&replacement)?);
            }
            stack.extend(node.args().iter().rev().cloned());
        }
        if replacements.is_empty() {
            return Ok(original);
        }
        let roots = bela_core::subs::xreplace_user(&[root], &replacements)?;
        Ok(Value::Expr(roots.into_iter().next().expect("one root")))
    },
)
.borrow_objects();
crate::register_ops! { ALGEBRAIC_NUMBERS_AS_VALUES, }
