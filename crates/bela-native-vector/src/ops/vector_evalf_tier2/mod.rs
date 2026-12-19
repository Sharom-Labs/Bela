//! Numerical evaluation delegates to each scalar component's evalf method.
use crate::object::{attr, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_vector::prelude::BasisAddContext as _;
use bela_vector::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_vector::prelude::*;

pub static BASISDEPENDENT_EVALF: Op = Op::method(
    "BasisDependent.evalf",
    "sympy.vector.basisdependent.BasisDependent.evalf",
    "BasisDependent",
    &[
        pos("self", Ty::Any),
        opt("n", Ty::Any, Lit::Int(15)),
        opt("subs", Ty::Any, Lit::None),
        opt("maxn", Ty::Any, Lit::Int(100)),
        opt("chop", Ty::Any, Lit::Bool(false)),
        opt("strict", Ty::Any, Lit::Bool(false)),
        opt("quad", Ty::Any, Lit::None),
        opt("verbose", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    basisdependent_evalf,
)
.borrow_objects();

fn basisdependent_evalf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let native = if let Value::Expr(e) = &this {
        bela_vector::family(e)
    } else {
        None
    };
    let mut sum = if let Some(family) = native {
        Value::Expr(c.core.basis_add(family, &[])?)
    } else {
        attr::get(c, &this, "zero")?
    };
    let options = ["subs", "maxn", "chop", "strict", "quad", "verbose"]
        .into_iter()
        .enumerate()
        .map(|(i, key)| (key.to_owned(), a.value(i + 2)))
        .collect::<Vec<_>>();
    let mut accumulate = |basis: Value, coefficient: Value| -> Result<()> {
        let scalar = attr::call_kw(c, &coefficient, "evalf", vec![a.value(1)], options.clone())?;
        let term = c.host.mul(c.core, &scalar, &basis)?;
        sum = if let Some(family) = native {
            // The basis sum owns its typed zero (not generic scalar Add's 0).
            Value::Expr(
                c.core
                    .basis_add(family, &[c.convert(&sum)?, c.convert(&term)?])?,
            )
        } else if let Some(value) = c.host.inplace_operator("+", &sum, &term)? {
            value
        } else {
            bela_native_base::raw_ops::scalar_binary(c, crate::Arith::Add, &sum, &term)?
        };
        Ok(())
    };
    if native.is_some() {
        let Value::Expr(e) = &this else {
            unreachable!()
        };
        for (basis, coefficient) in c.core.components(e)? {
            accumulate(Value::Expr(basis), Value::Expr(coefficient))?;
        }
    } else {
        let components = attr::get(c, &this, "components")?;
        let items = attr::call(c, &components, "items", vec![])?;
        let items = iter::of(c, &items)?;
        while let Some(pair) = c.host.next_item(&items)? {
            let mut pair = crate::iter_support::unpack(c, &pair, 2)?.into_iter();
            accumulate(pair.next().unwrap(), pair.next().unwrap())?;
        }
    }
    Ok(sum)
}

crate::register_ops! { BASISDEPENDENT_EVALF, }
