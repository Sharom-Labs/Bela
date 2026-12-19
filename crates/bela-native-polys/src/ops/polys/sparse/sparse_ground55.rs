//! Source scalar wrappers for ordinary sparse polynomial owners.
//! Scaffolded with `just new-op --class sympy.polys.rings.PolyElement`.
use crate::object::{attr, base, compare, iter, list};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static POLYELEMENT_DUNDER_NEG: Op = Op::method(
    "PolyElement.__neg__",
    "sympy.polys.rings.PolyElement.__neg__",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    negate,
)
.borrow_objects();
pub static POLYELEMENT_MUL_GROUND: Op = Op::method(
    "PolyElement.mul_ground",
    "sympy.polys.rings.PolyElement.mul_ground",
    "PolyElement",
    &[pos("f", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    mul_ground,
)
.borrow_objects();
pub static POLYELEMENT_QUO_GROUND: Op = Op::method(
    "PolyElement.quo_ground",
    "sympy.polys.rings.PolyElement.quo_ground",
    "PolyElement",
    &[pos("f", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    quo_ground,
)
.borrow_objects();
pub static POLYELEMENT_MONIC: Op = Op::method(
    "PolyElement.monic",
    "sympy.polys.rings.PolyElement.monic",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    monic,
)
.borrow_objects();
pub static POLYELEMENT_PRIMITIVE: Op = Op::method(
    "PolyElement.primitive",
    "sympy.polys.rings.PolyElement.primitive",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    primitive,
)
.borrow_objects();
pub static POLYELEMENT_EXTRACT_GROUND: Op = Op::method(
    "PolyElement.extract_ground",
    "sympy.polys.rings.PolyElement.extract_ground",
    "PolyElement",
    &[pos("self", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    extract_ground,
)
.borrow_objects();

pub fn owner(c: &Ctx<'_>, value: Value) -> Result<Value> {
    super::sparse_element_general14::source_owner(c, value)
}

// A source list comprehension: no global `list` lookup and no coefficient
// coercion. Its iterator and loop variables die before the caller's next line.
pub fn terms(
    c: &Ctx<'_>,
    f: &Value,
    mut coefficient: impl FnMut(Value) -> Result<Option<Value>>,
) -> Result<Value> {
    let iterator = iter::of(c, &attr::call(c, f, "iterterms", vec![])?)?;
    let mut output = vec![];
    let mut bindings = [Value::None, Value::None];
    while let Some(pair) = c.host.next_object(&iterator)? {
        bindings = super::ddm_object10::unpack_shape(c, &pair)?;
        drop(pair);
        if let Some(value) = coefficient(bindings[1].clone())? {
            output.push(Value::Tuple(vec![bindings[0].clone(), value]));
        }
    }
    drop(bindings);
    Ok(Value::Shared(list::new(output).object()))
}

pub fn negate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = owner(c, a.value(0))?;
    // The bound new method is evaluated before the comprehension in this call.
    let new = attr::get(c, &f, "new")?;
    let terms = terms(c, &f, |value| Ok(Some(crate::raw_ops::negate(c, &value)?)))?;
    base::construct(c, &new, vec![terms], vec![])
}

pub fn mul_ground(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = owner(c, a.value(0))?;
    let x = a.value(1);
    if !c.truthy(&x)? {
        return attr::get(c, &attr::get(c, &f, "ring")?, "zero");
    }
    let terms = terms(c, &f, |value| {
        Ok(Some(crate::raw_ops::binary(
            c,
            crate::Arith::Mul,
            &value,
            &x,
        )?))
    })?;
    attr::call(c, &f, "new", vec![terms])
}

pub fn quo_ground(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = owner(c, a.value(0))?;
    let x = a.value(1);
    let domain = attr::get(c, &attr::get(c, &f, "ring")?, "domain")?;
    if !c.truthy(&x)? {
        return Err(bela_core::Error::ZeroDivision("polynomial division".into()).into());
    }
    if !c.truthy(&f)? || c.truthy(&compare::rich_equal(c, &x, &attr::get(c, &domain, "one")?)?)? {
        return Ok(f);
    }
    let terms = if c.truthy(&attr::get(c, &domain, "is_Field")?)? {
        let quo = attr::get(c, &domain, "quo")?;
        terms(c, &f, |value| {
            Ok(Some(base::construct(
                c,
                &quo,
                vec![value, x.clone()],
                vec![],
            )?))
        })?
    } else {
        terms(c, &f, |value| {
            if c.truthy(&crate::raw_ops::remainder(c, &value, &x)?)? {
                Ok(None)
            } else {
                Ok(Some(crate::raw_ops::floor_divide(c, &value, &x)?))
            }
        })?
    };
    attr::call(c, &f, "new", vec![terms])
}

pub fn monic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = owner(c, a.value(0))?;
    if !c.truthy(&f)? {
        return Ok(f);
    }
    let quo = attr::get(c, &f, "quo_ground")?;
    let leading = attr::get(c, &f, "LC")?;
    base::construct(c, &quo, vec![leading], vec![])
}

pub fn primitive(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = owner(c, a.value(0))?;
    let content = attr::call(c, &f, "content", vec![])?;
    let zero = attr::get(
        c,
        &attr::get(c, &attr::get(c, &f, "ring")?, "domain")?,
        "zero",
    )?;
    let result = if c.truthy(&compare::rich_equal(c, &content, &zero)?)? {
        f
    } else {
        attr::call(c, &f, "quo_ground", vec![content.clone()])?
    };
    Ok(Value::Tuple(vec![content, result]))
}

pub fn extract_ground(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = owner(c, a.value(0))?;
    let g = owner(c, a.value(1))?;
    let fc = attr::call(c, &f, "content", vec![])?;
    let gc = attr::call(c, &g, "content", vec![])?;
    let gcd = attr::call(
        c,
        &attr::get(c, &attr::get(c, &f, "ring")?, "domain")?,
        "gcd",
        vec![fc, gc],
    )?;
    let f = attr::call(c, &f, "quo_ground", vec![gcd.clone()])?;
    let g = attr::call(c, &g, "quo_ground", vec![gcd.clone()])?;
    Ok(Value::Tuple(vec![gcd, f, g]))
}

crate::register_ops! {
    POLYELEMENT_DUNDER_NEG, POLYELEMENT_MUL_GROUND, POLYELEMENT_QUO_GROUND,
    POLYELEMENT_MONIC, POLYELEMENT_PRIMITIVE, POLYELEMENT_EXTRACT_GROUND,
}
