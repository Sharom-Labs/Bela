//! Source-ordered normalization of the mutable Puiseux record fields.
use crate::object::{attr, base, dict, iter, slot};
use crate::op::{Ty, pos, varargs};
use crate::{Args, Arith, Ctx, Op, Result, Value};
use num_integer::Integer;
const MODULE: &str = "sympy.polys.puiseux";
fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
    crate::ops::polys::sparse_element_general14::next(c, iterator)
}
fn zip(c: &Ctx<'_>, values: &[Value]) -> Result<Vec<Value>> {
    values.iter().map(|v| iter::of(c, v)).collect()
}
fn row(c: &Ctx<'_>, iterators: &[Value]) -> Result<Option<Vec<Value>>> {
    let mut values = Vec::new();
    for iterator in iterators {
        let Some(value) = next(c, iterator)? else {
            return Ok(None);
        };
        values.push(value);
    }
    Ok(Some(values))
}
fn global(
    c: &Ctx<'_>,
    name: &'static str,
    fallback: &'static str,
    args: Vec<Value>,
) -> Result<Value> {
    let function = base::global_value(c, MODULE, name, Value::Builtin(fallback))?;
    base::construct(c, &function, args, vec![])
}
fn any(c: &Ctx<'_>, values: &[Value]) -> Result<bool> {
    for value in values {
        if c.host.truthy(value)? {
            return Ok(true);
        }
    }
    Ok(false)
}
pub static NORMALIZE: Op = Op::method(
    "PuiseuxPoly._normalize",
    "sympy.polys.puiseux.PuiseuxPoly._normalize",
    "PuiseuxPoly",
    &[
        pos("cls", Ty::Any),
        pos("poly", Ty::Any),
        pos("monom", Ty::Any),
        pos("ns", Ty::Any),
    ],
    Ty::Any,
    normalize,
)
.classmethod()
.borrow_objects();

pub fn normalize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut poly = a.value(1);
    let mut monom = a.value(2);
    let mut ns = a.value(3);
    if c.host.same_object(&monom, &Value::None) && c.host.same_object(&ns, &Value::None) {
        return Ok(Value::Tuple(vec![poly, monom, ns]));
    }
    if !c.host.same_object(&monom, &Value::None) {
        let mut degrees = Vec::new();
        let iterator = iter::of(c, &attr::call(c, &poly, "tail_degrees", vec![])?)?;
        while let Some(d) = next(c, &iterator)? {
            let maximum =
                base::global_value(c, "sympy.polys.puiseux", "max", Value::Builtin("max"))?;
            degrees.push(base::construct(
                c,
                &maximum,
                vec![d, Value::int(0)],
                vec![],
            )?);
        }
        let zipped = zip(c, &[Value::List(degrees.clone()), monom.clone()])?;
        let mut divisible = true;
        while let Some(pair) = row(c, &zipped)? {
            if !c.host.compare(">=", &pair[0], &pair[1])? {
                divisible = false;
                break;
            }
        }
        if divisible {
            poly = global(
                c,
                "_div_poly_monom",
                "_slim_po3_div_poly_monom",
                vec![poly, monom],
            )?;
            monom = Value::None;
        } else if any(c, &degrees)? {
            let degrees = Value::List(degrees);
            poly = global(
                c,
                "_div_poly_monom",
                "_slim_po3_div_poly_monom",
                vec![poly, degrees.clone()],
            )?;
            monom = global(c, "_div_monom", "_slim_po3_div_monom", vec![monom, degrees])?;
        }
    }
    if !c.host.same_object(&ns, &Value::None) {
        let pair =
            super::slim_po3_monomials::unpack(c, &attr::call(c, &poly, "deflate", vec![])?, 2)?;
        let factors = pair[0].clone();
        let mut poly_d = super::slim_po3_monomials::unpack(c, &pair[1], 1)?[0].clone();
        let degrees = attr::call(c, &poly, "degrees", vec![])?;
        let monom_d = if c.host.same_object(&monom, &Value::None) {
            Value::List(vec![Value::int(0); slot::len(c, &degrees)?])
        } else {
            monom.clone()
        };
        let zipped = zip(c, &[factors, ns.clone(), degrees, monom_d])?;
        let (mut ns_new, mut monom_new, mut inflations) = (Vec::new(), Vec::new(), Vec::new());
        while let Some(values) = row(c, &zipped)? {
            let (fi, ni, di, mi) = (&values[0], &values[1], &values[2], &values[3]);
            let args = if c.host.eq(di, &Value::int(0))? {
                vec![ni.clone(), mi.clone()]
            } else {
                vec![fi.clone(), ni.clone(), mi.clone()]
            };
            let g = global(c, "gcd", "_slim_po3_puiseux_gcd", args)?;
            ns_new.push(crate::raw_ops::floor_divide(c, ni, &g)?);
            monom_new.push(crate::raw_ops::floor_divide(c, mi, &g)?);
            inflations.push(crate::raw_ops::floor_divide(c, fi, &g)?);
        }
        let mut inflate = false;
        for value in &inflations {
            if c.host.compare(">", value, &Value::int(1))? {
                inflate = true;
                break;
            }
        }
        if inflate {
            poly_d = attr::call(c, &poly_d, "inflate", vec![Value::List(inflations)])?;
        }
        poly = poly_d;
        if !c.host.same_object(&monom, &Value::None) {
            monom = Value::Tuple(monom_new);
        }
        let mut unit = true;
        for value in &ns_new {
            if !c.host.eq(value, &Value::int(1))? {
                unit = false;
                break;
            }
        }
        ns = if unit {
            Value::None
        } else {
            Value::Tuple(ns_new)
        };
    }
    Ok(Value::Tuple(vec![poly, monom, ns]))
}
pub static DIV_POLY: Op = Op::function(
    "_slim_po3_div_poly_monom",
    "sympy_bela._runtime.po3.div_poly_monom",
    &[pos("poly", Ty::Any), pos("monom", Ty::Any)],
    Ty::Any,
    |c, a| {
        let poly = a.value(0);
        let monom = a.value(1);
        let ring = attr::get(c, &poly, "ring")?;
        let div = attr::get(c, &ring, "monomial_div")?;
        let result = Value::Shared(dict::new(dict::Flavor::Dict).object());
        let iterator = iter::of(c, &attr::call(c, &poly, "terms", vec![])?)?;
        while let Some(item) = next(c, &iterator)? {
            let pair = super::slim_po3_monomials::unpack(c, &item, 2)?;
            let key = base::construct(c, &div, vec![pair[0].clone(), monom.clone()], vec![])?;
            slot::set_item(c, &result, key, pair[1].clone())?;
        }
        attr::call(c, &ring, "from_dict", vec![result])
    },
)
.borrow_objects();
pub static DIV_MONOM: Op = Op::function(
    "_slim_po3_div_monom",
    "sympy_bela._runtime.po3.div_monom",
    &[pos("monom", Ty::Any), pos("div", Ty::Any)],
    Ty::Any,
    |c, a| {
        let zipped = zip(c, &[a.value(0), a.value(1)])?;
        let mut values = Vec::new();
        while let Some(pair) = row(c, &zipped)? {
            values.push(crate::raw_ops::binary(c, Arith::Sub, &pair[0], &pair[1])?);
        }
        Ok(Value::Tuple(values))
    },
)
.borrow_objects();
pub static GCD: Op = Op::function(
    "_slim_po3_puiseux_gcd",
    "sympy_bela._runtime.po3.puiseux_gcd",
    &[varargs("values", Ty::Any)],
    Ty::Any,
    |c, a| {
        let mut g = num_bigint::BigInt::from(0);
        for value in &a.varargs {
            g = g.gcd(&c.host.index_integer(value)?.to_big());
        }
        Ok(Value::Int(bela_core::Integer::from_big(g)))
    },
)
.borrow_objects();
crate::register_ops! { NORMALIZE,DIV_POLY,DIV_MONOM,GCD}
