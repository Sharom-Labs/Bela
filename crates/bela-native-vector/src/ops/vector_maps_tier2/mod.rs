//! Component maps delegate scalar mathematics to shared scalar operations.
use bela_vector::prelude::BasisAddContext as _;
#[allow(unused_imports)]
use bela_vector::prelude::*;
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Args, Ctx, Result, Value};

pub static BASISDEPENDENT_FACTOR: Op = Op::method(
    "BasisDependent.factor",
    "sympy.vector.basisdependent.BasisDependent.factor",
    "BasisDependent",
    &[
        pos("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| map(c, a, "fctr", "factor", a.varargs.clone()),
)
.borrow_objects();

pub static BASISDEPENDENT_SIMPLIFY: Op = Op::method(
    "BasisDependent.simplify",
    "sympy.vector.basisdependent.BasisDependent.simplify",
    "BasisDependent",
    &[pos("self", Ty::Any), varkw("kwargs")],
    Ty::Any,
    |c, a| map(c, a, "simp", "simplify", vec![]),
)
.borrow_objects();

pub static BASISDEPENDENT_TRIGSIMP: Op = Op::method(
    "BasisDependent.trigsimp",
    "sympy.vector.basisdependent.BasisDependent.trigsimp",
    "BasisDependent",
    &[pos("self", Ty::Any), varkw("opts")],
    Ty::Any,
    |c, a| map(c, a, "tsimp", "trigsimp", vec![]),
)
.borrow_objects();

pub fn map(
    c: &Ctx<'_>,
    a: &Args,
    global: &str,
    operation: &'static str,
    extra: Vec<Value>,
) -> Result<Value> {
    let this = a.value(0);
    let native = if let Value::Expr(e) = &this {
        bela_vector::family(e)
    } else {
        None
    };
    let mut terms = Vec::new();
    let mut push = |basis: Value, coefficient: Value| -> Result<()> {
        let f = base::global_value(
            c,
            "sympy.vector.basisdependent",
            global,
            Value::Builtin(operation),
        )?;
        let mut args = vec![coefficient];
        args.extend(extra.iter().cloned());
        let scalar = c.host.call_kw_preserving(&f, args, a.varkw.clone())?;
        terms.push(c.host.mul(c.core, &scalar, &basis)?);
        Ok(())
    };
    if native.is_some() {
        let Value::Expr(e) = &this else {
            unreachable!()
        };
        for (basis, coefficient) in c.core.components(e)? {
            push(Value::Expr(basis), Value::Expr(coefficient))?;
        }
    } else {
        let components = attr::get(c, &this, "components")?;
        let items = attr::call(c, &components, "items", vec![])?;
        let items = iter::of(c, &items)?;
        while let Some(pair) = c.host.next_item(&items)? {
            let mut pair = crate::iter_support::unpack(c, &pair, 2)?.into_iter();
            push(pair.next().unwrap(), pair.next().unwrap())?;
        }
    }
    if let Some(family) = native {
        let terms = terms
            .iter()
            .map(|v| c.convert(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(c.core.basis_add(family, &terms)?))
    } else {
        attr::call(c, &this, "_add_func", terms)
    }
}

crate::register_ops! { BASISDEPENDENT_FACTOR, BASISDEPENDENT_SIMPLIFY, BASISDEPENDENT_TRIGSIMP, }
