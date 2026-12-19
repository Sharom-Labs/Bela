//! Wedge application: real permutations, tensor calls and Rust signatures.
use super::{diffgeom21_model as model, diffgeom21_tensor_call as tensor};
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Arith, Ctx, Result, Value};
use std::sync::{Arc, Mutex};

pub static WEDGEPRODUCT_DUNDER_CALL: Op = Op::method(
    "WedgeProduct.__call__",
    "sympy.diffgeom.diffgeom.WedgeProduct.__call__",
    "WedgeProduct",
    &[pos("self", Ty::Any), varargs("fields", Ty::Any)],
    Ty::Any,
    wedgeproduct_dunder_call,
)
.borrow_objects();
/// PRIVATE_FUNCTIONS: primitive lexicographic iterator retaining actual values.
fn permutations(c: &Ctx<'_>, values: Value) -> Result<Value> {
    base::call_global(
        c,
        model::MODULE,
        "permutations",
        vec![values],
        vec![],
        |c, args| {
            let values = iter::items(c, &args[0])?;
            let mut indices = Some((0..values.len()).collect::<Vec<_>>());
            Ok(Value::Iter(Arc::new(Mutex::new(Box::new(move || {
                let Some(current) = indices.take() else {
                    return Ok(None);
                };
                let value = Value::Tuple(current.iter().map(|&i| values[i].clone()).collect());
                indices = bela_combinatorics::perm::rank::next_lex(&current);
                Ok(Some(value))
            })))))
        },
    )
}
/// PRIVATE_FUNCTIONS: zip draws its first iterator before its second.
fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
    if let Value::Iter(f) = iterator {
        return (f
            .lock()
            .map_err(|_| bela_core::Error::Runtime("poisoned iterator".into()))?)(
        );
    }
    c.host.next_object(iterator)
}
fn wedgeproduct_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let arguments = attr::get(c, &a.value(0), "args")?;
    // Source captures Mul before consuming the deferred order/factorial loop.
    let mul = if c.host.exports_containers() {
        Some(c.host.module_value(model::MODULE, "Mul", Value::None)?)
    } else {
        None
    };
    let mut factorials = Vec::new();
    for factor in iter::items(c, &arguments)? {
        let degree = tensor::total(c, &factor)?;
        factorials.push(base::call_global(
            c,
            model::MODULE,
            "factorial",
            vec![degree],
            vec![],
            |c, args| {
                Ok(Value::Expr(c.core.func(
                    bela_core::Func::Factorial,
                    &[model::node(c, &args[0])?],
                )?))
            },
        )?);
    }
    let denominator = if let Some(mul) = mul {
        c.host.call_object(&mul, factorials)?
    } else {
        Value::Expr(
            c.core.mul(
                factorials
                    .iter()
                    .map(|v| model::node(c, v))
                    .collect::<Result<Vec<_>>>()?,
            )?,
        )
    };
    let multiplier = c.host.div(c.core, &Value::int(1), &denominator)?;
    let perms = permutations(c, Value::Tuple(a.varargs.clone()))?;
    let indices = Value::List(
        (0..a.varargs.len())
            .map(|i| Value::int_u64(i as u64))
            .collect(),
    );
    let signatures = permutations(c, indices)?;
    let arguments = iter::items(c, &attr::get(c, &a.value(0), "args")?)?;
    let product = model::construct(c, "TensorProduct", arguments)?;
    // Add is captured before the list comprehension; Permutation stays lazy.
    let add = if c.host.exports_containers() {
        Some(c.host.module_value(model::MODULE, "Add", Value::None)?)
    } else {
        None
    };
    let perms = iter::of(c, &perms)?;
    let signatures = iter::of(c, &signatures)?;
    let mut terms = Vec::new();
    while let Some(permutation) = next(c, &perms)? {
        c.host.check_runtime_signals()?;
        let Some(signature_args) = next(c, &signatures)? else {
            break;
        };
        let signature = if c.host.exports_containers() {
            let constructor = c
                .host
                .module_value(model::MODULE, "Permutation", Value::None)?;
            let permutation = c.host.call_object(&constructor, vec![signature_args])?;
            attr::call(c, &permutation, "signature", vec![])?
        } else {
            let mut indices = Vec::new();
            for value in iter::items(c, &signature_args)? {
                indices.push(
                    c.host
                        .index_integer(&value)?
                        .to_i64()
                        .expect("generated permutation index") as usize,
                );
            }
            Value::int(if bela_combinatorics::perm::parity(&indices) == 0 {
                1
            } else {
                -1
            })
        };
        let arguments = iter::items(c, &permutation)?;
        let result = if c.host.exports_containers() {
            c.host.call_object(&product, arguments)?
        } else {
            tensor::rcall(c, product.clone(), arguments)?
        };
        terms.push(model::binary(c, Arith::Mul, &result, &signature)?);
    }
    let sum = if let Some(add) = add {
        c.host.call_object(&add, terms)?
    } else {
        Value::Expr(
            c.core.add(
                terms
                    .iter()
                    .map(|v| model::node(c, v))
                    .collect::<Result<Vec<_>>>()?,
            )?,
        )
    };
    model::binary(c, Arith::Mul, &multiplier, &sum)
}
crate::register_ops! { WEDGEPRODUCT_DUNDER_CALL }
