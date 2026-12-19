//! Sparse coefficient selection, retaining live term and constructor protocols.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, compare, construct, generator, iter, slot};
use crate::op::{Ty, pos};
use crate::{Args, Arith, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_traits::{Signed, ToPrimitive};
use std::sync::Arc;
use bela_polys::domain::{Coef, Dom};

pub static COEFF_WRT: Op = Op::method(
    "PolyElement.coeff_wrt",
    "sympy.polys.rings.PolyElement.coeff_wrt",
    "PolyElement",
    &[pos("self", Ty::Any), pos("x", Ty::Any), pos("deg", Ty::Any)],
    Ty::Any,
    |c, a| crate::with_iter_host(c.host, || coefficient(c, a)),
)
.borrow_objects();

const MODULE: &str = "sympy.polys.rings";
fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
fn zip(c: &Ctx<'_>, function: &Value, parts: Vec<Value>) -> Result<Value> {
    if !matches!(function, Value::Builtin("zip")) {
        return base::construct(c, function, parts, vec![]);
    }
    let cursors = parts
        .iter()
        .map(|part| iter::of(c, part))
        .collect::<Result<Vec<_>>>()?;
    Ok(generator::generator(cursors, |c, cursors| {
        if cursors.is_empty() {
            return Ok(None);
        }
        let mut row = Vec::new();
        for cursor in cursors {
            let Some(value) = c.host.next_object(cursor)? else {
                return Ok(None);
            };
            row.push(value);
        }
        Ok(Some(Value::Tuple(row)))
    }))
}
fn slice(start: Value, stop: Value) -> Value {
    Value::Slice(Arc::new(crate::slice::Slice {
        start,
        stop,
        step: Value::None,
        original: None,
    }))
}
fn coefficient(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if !super::slim_po3_publish::source_instance(c, &this)? {
        // PyO3 extracted this unsigned argument before entering the old body.
        let degree = c.host.index_integer(&a.value(2))?.to_big();
        let degree = degree.to_usize().ok_or_else(|| {
            bela_core::Error::Overflow(
                if degree.is_negative() {
                    "can't convert negative int to unsigned"
                } else {
                    "Python int too large to convert to C unsigned long"
                }
                .into(),
            )
        })?;
        let (ring, _) = super::slim_po3_evaluate::small_snapshot(c, &this)?;
        let index = super::slim_po3_parents::index(c, &ring, Some(&a.value(1)))? as usize;
        let (_, poly) = super::slim_po3_evaluate::small_snapshot(c, &this)?;
        let result = poly.coeff_wrt(index, degree);
        return Ok(Value::element(
            &Dom::Poly(result.ring.clone()),
            Coef::Poly(Arc::new(result)),
        ));
    }
    let index = attr::call(c, &attr::get(c, &this, "ring")?, "index", vec![a.value(1)])?;
    let cursor = iter::of(c, &attr::call(c, &this, "iterterms", vec![])?)?;
    let mut terms = Vec::new();
    while let Some(term) = c.host.next_object(&cursor)? {
        let term = super::slim_po3_monomials::unpack(c, &term, 2)?;
        if c.host.truthy(&compare::rich_equal(
            c,
            &slot::get_item(c, &term[0], &index)?,
            &a.value(2),
        )?)? {
            terms.push(Value::Tuple(term));
        }
    }
    if terms.is_empty() {
        return attr::get(c, &attr::get(c, &this, "ring")?, "zero");
    }
    let zipper = global(c, "zip")?;
    let parts = if c.host.language_builtin(&zipper, "zip")? {
        // All rows have already been unpacked with the live protocol and
        // repacked into exact two-item tuples. Transpose those private rows
        // directly rather than allocating a cursor per row and a zip frame.
        let mut monomials = Vec::with_capacity(terms.len());
        let mut coefficients = Vec::with_capacity(terms.len());
        for term in terms {
            let Value::Tuple(row) = term else {
                unreachable!("internal coefficient row")
            };
            let mut row = row.into_iter();
            monomials.push(row.next().expect("monomial"));
            coefficients.push(row.next().expect("coefficient"));
        }
        vec![Value::Tuple(monomials), Value::Tuple(coefficients)]
    } else {
        let parts = zip(c, &zipper, terms)?;
        super::slim_po3_monomials::unpack(c, &parts, 2)?
    };
    let monoms = iter::of(c, &parts[0])?;
    let mut selected = Vec::new();
    let position = if c.host.builtin_type_is(&index, "int", true)? {
        c.host.index_integer(&index)?.to_big().to_usize()
    } else {
        None
    };
    while let Some(monom) = c.host.next_object(&monoms)? {
        // For a nonnegative builtin index and an exact tuple, both slices
        // and both concatenations are ordinary tuple storage operations.
        // In particular, tuple subclasses still run their slicing hooks.
        if let Some(position) = position
            && let Some(mut powers) = c.host.exact_tuple_items(&monom)?
            && let Some(power) = powers.get_mut(position)
        {
            *power = Value::int(0);
            selected.push(Value::Tuple(powers));
            continue;
        }
        let prefix = slot::get_item(c, &monom, &slice(Value::None, index.clone()))?;
        let prefix =
            crate::raw_ops::binary(c, Arith::Add, &prefix, &Value::Tuple(vec![Value::int(0)]))?;
        let after = crate::raw_ops::binary(c, Arith::Add, &index, &Value::int(1))?;
        let suffix = slot::get_item(c, &monom, &slice(after, Value::None))?;
        selected.push(crate::raw_ops::binary(c, Arith::Add, &prefix, &suffix)?);
    }
    attr::call_lazy(c, &attr::get(c, &this, "ring")?, "from_dict", || {
        let dictionary = global(c, "dict")?;
        let zipper = global(c, "zip")?;
        let entries = zip(c, &zipper, vec![Value::List(selected), parts[1].clone()])?;
        let value = if matches!(dictionary, Value::Builtin("dict")) {
            construct::construct_like(c, &Value::Dict(vec![]), vec![entries], vec![])?
        } else {
            base::construct(c, &dictionary, vec![entries], vec![])?
        };
        Ok(vec![value])
    })
}
crate::register_ops! { COEFF_WRT }
