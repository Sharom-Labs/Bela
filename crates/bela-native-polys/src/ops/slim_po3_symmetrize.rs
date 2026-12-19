//! Symmetrization over the live source parent, with an intrinsic carrier route.
use crate::object::{attr, base, compare, generator, iter, slot};
use crate::op::{Ty, pos};
use crate::{Arith, Ctx, Op, Result, Value};
use num_bigint::BigInt;
use num_traits::Zero;
use std::sync::Arc;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::rings::{SPoly, symmetric_poly};
const MODULE: &str = "sympy.polys.rings";
fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
fn binary(c: &Ctx<'_>, operation: Arith, left: &Value, right: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, operation, left, right)
}
fn inplace(
    c: &Ctx<'_>,
    symbol: &str,
    operation: Arith,
    left: &Value,
    right: &Value,
) -> Result<Value> {
    if let Some(result) = c.host.inplace_operator(symbol, left, right)? {
        Ok(result)
    } else {
        binary(c, operation, left, right)
    }
}
fn call(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    match function {
        Value::Builtin("list") => {
            crate::ops::polys::sparse_add22::source_list(c, function.clone(), args[0].clone())
        }
        Value::Builtin("tuple") => Ok(Value::Tuple(iter::items(c, &args[0])?)),
        Value::Builtin("zip") => {
            crate::ops::polys::sparse_degrees44::zip_call(c, function, &Value::Tuple(args))
        }
        Value::Builtin("range") => {
            // The source uses the one- and three-argument forms. Retain arbitrary
            // index-sized integers and invoke each __index__ exactly once.
            let (start, stop, step) = if args.len() == 1 {
                (
                    BigInt::zero(),
                    c.host.index_integer(&args[0])?.to_big(),
                    BigInt::from(1),
                )
            } else {
                (
                    c.host.index_integer(&args[0])?.to_big(),
                    c.host.index_integer(&args[1])?.to_big(),
                    c.host.index_integer(&args[2])?.to_big(),
                )
            };
            if step.is_zero() {
                return Err(bela_core::Error::InvalidArgument(
                    "range() arg 3 must not be zero".into(),
                )
                .into());
            }
            let mut next = start;
            Ok(Value::iter(move || {
                if (step > BigInt::zero() && next >= stop)
                    || (step < BigInt::zero() && next <= stop)
                {
                    return Ok(None);
                }
                let value = Value::Int(next.clone().into());
                next += &step;
                Ok(Some(value))
            }))
        }
        Value::Builtin("enumerate") => {
            let iterator = iter::of(c, &args[0])?;
            Ok(generator::generator(
                vec![iterator, Value::int(0)],
                |c, locals| {
                    let Some(item) = c.host.next_object(&locals[0])? else {
                        return Ok(None);
                    };
                    let index = locals[1].clone();
                    locals[1] = binary(c, Arith::Add, &index, &Value::int(1))?;
                    Ok(Some(Value::Tuple(vec![index, item])))
                },
            ))
        }
        Value::Builtin("all") => {
            let iterator = iter::of(c, &args[0])?;
            while let Some(item) = c.host.next_object(&iterator)? {
                if !c.truthy(&item)? {
                    return Ok(Value::Bool(false));
                }
            }
            Ok(Value::Bool(true))
        }
        Value::Builtin("max") => {
            crate::ops::polys::sparse_degree43::reduce(c, &iter::of(c, &args[0])?, "max", ">")
        }
        _ => base::construct(c, function, args, vec![]),
    }
}
fn unpack(c: &Ctx<'_>, value: &Value) -> Result<[Value; 2]> {
    crate::ops::polys::ddm_object10::unpack_shape(c, value)
}
fn source(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let mut f = attr::call(c, this, "copy", vec![])?;
    let ring = attr::get(c, &f, "ring")?;
    let n = attr::get(c, &ring, "ngens")?;
    if !c.truthy(&n)? {
        return Ok(Value::Tuple(vec![
            f,
            attr::get(c, &ring, "zero")?,
            Value::List(vec![]),
        ]));
    }
    // The comprehension obtains its outer iterator before its first body call.
    let range = global(c, "range")?;
    let indices = iter::of(c, &call(c, &range, vec![n.clone()])?)?;
    let polys_state = crate::object::list::new(vec![]);
    let polys = Value::Shared(polys_state.object());
    while let Some(i) = c.host.next_object(&indices)? {
        let method = attr::get(c, &ring, "symmetric_poly")?;
        let index = binary(c, Arith::Add, &i, &Value::int(1))?;
        let poly = call(c, &method, vec![index])?;
        crate::object::list::append(&polys_state, poly)?;
    }
    let powers =
        Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
    let list = global(c, "list")?;
    let range = global(c, "range")?;
    let stop = binary(c, Arith::Sub, &n, &Value::int(1))?;
    let indices = call(c, &list, vec![call(c, &range, vec![stop])?])?;
    let list = global(c, "list")?;
    let range = global(c, "range")?;
    let weights = call(
        c,
        &list,
        vec![call(c, &range, vec![n, Value::int(0), Value::int(-1)])?],
    )?;
    let mut symmetric = attr::get(c, &ring, "zero")?;
    while c.truthy(&f)? {
        let mut best_height = Value::int(-1);
        let mut best_monom = Value::None;
        let mut best_coeff = Value::None;
        let enumerate = global(c, "enumerate")?;
        let terms = attr::call(c, &f, "terms", vec![])?;
        let terms = iter::of(c, &call(c, &enumerate, vec![terms])?)?;
        while let Some(row) = c.host.next_object(&terms)? {
            let [_, term] = unpack(c, &row)?;
            let [monom, coeff] = unpack(c, &term)?;
            let all = global(c, "all")?;
            let checks =
                generator::generator(vec![iter::of(c, &indices)?, monom.clone()], |c, locals| {
                    let Some(index) = c.host.next_object(&locals[0])? else {
                        return Ok(None);
                    };
                    let left = slot::get_item(c, &locals[1], &index)?;
                    let next = binary(c, Arith::Add, &index, &Value::int(1))?;
                    let right = slot::get_item(c, &locals[1], &next)?;
                    c.host.rich_compare(">=", &left, &right).map(Some)
                });
            if c.truthy(&call(c, &all, vec![checks])?)? {
                let max = global(c, "max")?;
                let zip = global(c, "zip")?;
                let zipped = call(c, &zip, vec![weights.clone(), monom.clone()])?;
                let heights = generator::generator(vec![iter::of(c, &zipped)?], |c, locals| {
                    let Some(row) = c.host.next_object(&locals[0])? else {
                        return Ok(None);
                    };
                    let [weight, exponent] = unpack(c, &row)?;
                    binary(c, Arith::Mul, &weight, &exponent).map(Some)
                });
                let height = call(c, &max, vec![heights])?;
                if c.truthy(&c.host.rich_compare(">", &height, &best_height)?)? {
                    best_height = height;
                    best_monom = monom;
                    best_coeff = coeff;
                }
            }
        }
        if !c.truthy(&compare::rich_not_equal(c, &best_height, &Value::int(-1))?)? {
            break;
        }
        let exponents_state = crate::object::list::new(vec![]);
        let exponents = Value::Shared(exponents_state.object());
        let zip = global(c, "zip")?;
        let slice = Value::Slice(Arc::new(crate::slice::Slice {
            start: Value::int(1),
            stop: Value::None,
            step: Value::None,
            original: None,
        }));
        let tail = slot::get_item(c, &best_monom, &slice)?;
        let tail = binary(c, Arith::Add, &tail, &Value::Tuple(vec![Value::int(0)]))?;
        let pairs = iter::of(c, &call(c, &zip, vec![best_monom, tail])?)?;
        while let Some(row) = c.host.next_object(&pairs)? {
            let [left, right] = unpack(c, &row)?;
            let exponent = binary(c, Arith::Sub, &left, &right)?;
            crate::object::list::append(&exponents_state, exponent)?;
        }
        let term_new = attr::get(c, &ring, "term_new")?;
        let tuple = global(c, "tuple")?;
        let monom = call(c, &tuple, vec![exponents.clone()])?;
        let term = call(c, &term_new, vec![monom, best_coeff.clone()])?;
        symmetric = inplace(c, "+", Arith::Add, &symmetric, &term)?;
        let mut product = best_coeff;
        let enumerate = global(c, "enumerate")?;
        let powers_iter = iter::of(c, &call(c, &enumerate, vec![exponents])?)?;
        while let Some(row) = c.host.next_object(&powers_iter)? {
            let [i, n] = unpack(c, &row)?;
            let key = Value::Tuple(vec![i.clone(), n.clone()]);
            if !slot::contains(c, &powers, &key)? {
                let poly = slot::get_item(c, &polys, &i)?;
                let power = super::slim_po3_evaluate::power(c, &poly, &n)?;
                slot::set_item(c, &powers, key.clone(), power)?;
            }
            let power = slot::get_item(c, &powers, &key)?;
            product = inplace(c, "*", Arith::Mul, &product, &power)?;
        }
        f = inplace(c, "-", Arith::Sub, &f, &product)?;
    }
    let list = global(c, "list")?;
    let zip = global(c, "zip")?;
    let gens = attr::get(c, &ring, "gens")?;
    let mapping = call(c, &list, vec![call(c, &zip, vec![gens, polys])?])?;
    Ok(Value::Tuple(vec![symmetric, f, mapping]))
}
fn intrinsic(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let (ring, poly) = super::slim_po3_evaluate::small_snapshot(c, this)?;
    let (symmetric, remainder) = poly.symmetrize();
    let publish =
        |poly: SPoly| crate::elements::publication::result(c, super::slim_po3_sparse::output(poly));
    let mut mapping = vec![];
    for i in 0..ring.ngens() {
        mapping.push(Value::Tuple(vec![
            publish(SPoly::generator(&ring, i))?,
            publish(symmetric_poly(&ring, i + 1))?,
        ]));
    }
    Ok(Value::Tuple(vec![
        publish(symmetric)?,
        publish(remainder)?,
        Value::List(mapping),
    ]))
}
pub static SYMMETRIZE: Op = Op::method(
    "PolyElement.symmetrize",
    "sympy.polys.rings.PolyElement.symmetrize",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        if super::slim_po3_publish::source_instance(c, &this)? {
            source(c, &this)
        } else {
            intrinsic(c, &this)
        }
    },
)
.borrow_objects();
crate::register_ops! { SYMMETRIZE }
