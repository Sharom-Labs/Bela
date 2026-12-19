//! Polynomial composition over the live source ring and term dictionary.
use crate::object::{
    attr, base,
    callable::{self, Function},
    iter, slot,
};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Arith, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
const MODULE: &str = "sympy.polys.rings";
fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
fn construct(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    match function {
        Value::Builtin("dict") => {
            let output =
                Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
            crate::object::init::builtin_init(c, &output, &args, &[])?;
            Ok(output)
        }
        Value::Builtin("list") => {
            crate::ops::polys::sparse_add22::source_list(c, function.clone(), args[0].clone())
        }
        Value::Builtin("tuple") => Ok(Value::Tuple(iter::items(c, &args[0])?)),
        Value::Builtin("range") => {
            crate::ops::polys::sparse_square22::source_range(c, function.clone(), args[0].clone())
        }
        Value::Builtin("zip") => {
            crate::ops::polys::sparse_degrees44::zip_call(c, function, &Value::Tuple(args))
        }
        _ => base::construct(c, function, args, vec![]),
    }
}
fn is_kind(c: &Ctx<'_>, value: &Value, name: &'static str) -> Result<bool> {
    let function = global(c, "isinstance")?;
    let mut class = global(c, name)?;
    if matches!(class, Value::Builtin(_)) {
        class = Value::Class(name.into());
    }
    if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(value, &class)
    } else {
        c.truthy(&construct(c, &function, vec![value.clone(), class])?)
    }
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
        crate::raw_ops::binary(c, operation, left, right)
    }
}
pub static SORT_KEY: Op = Op::function(
    "_slim_po3_compose_sort_key",
    "sympy_bela._runtime.po3.compose_sort_key",
    &[pos("env", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = c.host.tuple_items(&a.value(0))?;
        let generator = slot::get_item(c, &a.value(1), &Value::int(0))?;
        slot::get_item(c, &captures[0], &generator)
    },
)
.borrow_objects();
pub static COMPOSE: Op = Op::method(
    "PolyElement.compose",
    "sympy.polys.rings.PolyElement.compose",
    "PolyElement",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        opt("a", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        if !super::slim_po3_publish::source_instance(c, &this)? {
            return detached(c, &this, &a.value(1), &a.value(2));
        }
        source(c, &this, &a.value(1), &a.value(2))
    },
)
.borrow_objects();
fn source(c: &Ctx<'_>, this: &Value, x: &Value, a: &Value) -> Result<Value> {
    let ring = attr::get(c, this, "ring")?;
    let mut output = attr::get(c, &ring, "zero")?;
    // Evaluate dict(zip(ring.gens, range(ring.ngens))) in source order.
    let dict = global(c, "dict")?;
    let zip = global(c, "zip")?;
    let gens = attr::get(c, &ring, "gens")?;
    let range = global(c, "range")?;
    let indices = construct(c, &range, vec![attr::get(c, &ring, "ngens")?])?;
    let pairs = construct(c, &zip, vec![gens, indices])?;
    let gens_map = construct(c, &dict, vec![pairs])?;
    let replacements = if !c.host.same_object(a, &Value::None) {
        Value::List(vec![Value::Tuple(vec![x.clone(), a.clone()])])
    } else if is_kind(c, x, "list")? {
        construct(c, &global(c, "list")?, vec![x.clone()])?
    } else if is_kind(c, x, "dict")? {
        let sorted = global(c, "sorted")?;
        let items = attr::call(c, x, "items", vec![])?;
        let key = callable::function(Function {
            op: &SORT_KEY,
            captures: Value::Tuple(vec![gens_map.clone()]),
            capture_names: &["gens_map"],
            defaults: vec![],
            name: "<lambda>",
            qualname: "PolyElement.compose.<locals>.<lambda>",
            module: MODULE,
        });
        if matches!(sorted, Value::Builtin("sorted")) {
            crate::object::sort::sorted(c, &items, Some(key), None)?
        } else {
            base::construct(c, &sorted, vec![items], vec![("key".into(), key)])?
        }
    } else {
        return Err(bela_core::Error::InvalidArgument(
            "expected a generator, value pair a sequence of such pairs".into(),
        )
        .into());
    };
    let values = mutable_list(replacements);
    let iterator = iter::of(c, &values)?;
    let mut k = 0;
    while let Some(row) = c.host.next_object(&iterator)? {
        let [generator, replacement] = crate::ops::polys::ddm_object10::unpack_shape(c, &row)?;
        let index = slot::get_item(c, &gens_map, &generator)?;
        let replacement = attr::call(c, &ring, "ring_new", vec![replacement])?;
        slot::set_item(
            c,
            &values,
            Value::int(k),
            Value::Tuple(vec![index, replacement]),
        )?;
        k += 1;
    }
    let terms = iter::of(c, &attr::call(c, this, "iterterms", vec![])?)?;
    while let Some(row) = c.host.next_object(&terms)? {
        let [monomial, coefficient] = crate::ops::polys::ddm_object10::unpack_shape(c, &row)?;
        let monomial = mutable_list(construct(c, &global(c, "list")?, vec![monomial])?);
        let mut subpoly = attr::get(c, &ring, "one")?;
        let replacements = iter::of(c, &values)?;
        while let Some(row) = c.host.next_object(&replacements)? {
            let [index, replacement] = crate::ops::polys::ddm_object10::unpack_shape(c, &row)?;
            let exponent = slot::get_item(c, &monomial, &index)?;
            slot::set_item(c, &monomial, index, Value::int(0))?;
            if c.truthy(&exponent)? {
                let power = super::slim_po3_evaluate::power(c, &replacement, &exponent)?;
                subpoly = inplace(c, "*", Arith::Mul, &subpoly, &power)?;
            }
        }
        let monomial = construct(c, &global(c, "tuple")?, vec![monomial])?;
        subpoly = attr::call(
            c,
            &subpoly,
            "mul_term",
            vec![Value::Tuple(vec![monomial, coefficient])],
        )?;
        output = inplace(c, "+", Arith::Add, &output, &subpoly)?;
    }
    Ok(output)
}
fn mutable_list(value: Value) -> Value {
    match value {
        Value::List(items) => Value::Shared(crate::object::list::new(items).object()),
        other => other,
    }
}
fn detached(c: &Ctx<'_>, this: &Value, x: &Value, a: &Value) -> Result<Value> {
    let (ring, poly) = super::slim_po3_evaluate::small_snapshot(c, this)?;
    let pairs = if !c.host.same_object(a, &Value::None) {
        vec![Value::Tuple(vec![x.clone(), a.clone()])]
    } else if c.host.builtin_type_is(x, "dict", false)? {
        let iterator = iter::of(c, &attr::call(c, x, "items", vec![])?)?;
        let mut indexed = vec![];
        while let Some(pair) = c.host.next_object(&iterator)? {
            let row = super::slim_po3_monomials::unpack(c, &pair, 2)?;
            indexed.push((
                super::slim_po3_parents::index(c, &ring, Some(&row[0]))?,
                pair,
            ));
        }
        indexed.sort_by_key(|row| row.0);
        indexed.into_iter().map(|row| row.1).collect()
    } else if c.host.builtin_type_is(x, "list", false)?
        || c.host.builtin_type_is(x, "tuple", false)?
    {
        iter::items(c, x)?
    } else if let Some((bela_polys::domain::Dom::Poly(_), coefficient)) =
        super::slim_po3_sparse::carrier(c, x)?
    {
        // A PolyElement is a dictionary in the source model. Its monomial
        // keys are never ring generators, even in a one-variable ring.
        let Value::Dict(entries) = super::slim_po3_publish::coefficient_entries(&coefficient)?
        else {
            unreachable!("polynomial entries are a dictionary");
        };
        if let Some((key, _)) = entries.first() {
            return Err(crate::NativeError::Key {
                key: key.clone(),
                message: crate::object::repr::of(c, key)?,
            });
        }
        vec![]
    } else {
        return Err(bela_core::Error::InvalidArgument(
            "expected a generator, value pair a sequence of such pairs".into(),
        )
        .into());
    };
    let parent = crate::ops::polys::parents::value(ring.clone(), false);
    let mut replacements = vec![];
    for pair in pairs {
        let row = super::slim_po3_monomials::unpack(c, &pair, 2)?;
        let index = super::slim_po3_parents::index(c, &ring, Some(&row[0]))? as usize;
        // Already-coerced intrinsic polynomials use the same mathematical
        // carrier as the former adapter's new_elem path. Do not project their
        // parent through source equality: Named generators are not Exprs.
        if let Some((bela_polys::domain::Dom::Poly(other), bela_polys::domain::Coef::Poly(poly))) =
            super::slim_po3_sparse::carrier(c, &row[1])?
            && other == ring
        {
            replacements.push((index, (*poly).clone()));
            continue;
        }
        let operation = &super::slim_po3_parent_coercion::RING_NEW;
        let value = operation.run(
            c,
            &crate::bind(
                operation,
                vec![parent.clone(), row[1].clone()],
                Vec::<(String, Value)>::new(),
            )?,
        )?;
        replacements.push((index, (*super::slim_po3_sparse::small(c, &value)?).clone()));
    }
    crate::elements::publication::result(
        c,
        super::slim_po3_sparse::output(poly.compose_many(&replacements)),
    )
}
crate::register_ops! { COMPOSE, SORT_KEY }
