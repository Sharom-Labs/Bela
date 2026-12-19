//! Source-field language protocols for the coupled Puiseux family.
use super::slim_po3_puiseux_state::RING_CLASS;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, compare, iter, slot};
use crate::op::{Ty, pos};
use crate::{Arith, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
const MODULE: &str = "sympy.polys.puiseux";

macro_rules! unary {
    ($id:ident, $class:literal, $name:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.polys.puiseux.", $class, ".", $name),
            $class,
            &[pos("self", Ty::Any)],
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
unary!(RING_REPR, "PuiseuxRing", "__repr__", |c, a| {
    let this = a.value(0);
    let symbols = attr::get(c, &this, "symbols")?;
    let domain = attr::get(c, &this, "domain")?;
    Ok(Value::str(&format!(
        "PuiseuxRing({}, {})",
        c.host.to_str(&symbols)?,
        c.host.to_str(&domain)?
    )))
});
pub static RING_STR: Op = Op::method(
    "PuiseuxRing.__str__",
    "sympy.polys.puiseux.PuiseuxRing.__str__",
    "PuiseuxRing",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| RING_REPR.run(c, a),
)
.borrow_objects()
.source_documentation(Some("Return str(self)."));
unary!(POLY_REPR, "PuiseuxPoly", "__repr__", |c, a| {
    super::slim_po3_puiseux::FORMAT.run(c, a)
});
unary!(POLY_ITER, "PuiseuxPoly", "__iter__", |c, a| attr::call(
    c,
    &a.value(0),
    "itermonoms",
    vec![]
));
unary!(POLY_LEN, "PuiseuxPoly", "__len__", |c, a| {
    Ok(Value::int_u64(
        slot::len(c, &attr::get(c, &a.value(0), "poly")?)? as u64,
    ))
});
unary!(POLY_POS, "PuiseuxPoly", "__pos__", |_c, a| Ok(a.value(0)));
unary!(POLY_NEG, "PuiseuxPoly", "__neg__", |c, a| {
    let this = a.value(0);
    // Resolve the bound builder before evaluating its source arguments.
    let builder = attr::get(c, &this, "_new_raw")?;
    let ring = attr::get(c, &this, "ring")?;
    let poly = crate::raw_ops::negate(c, &attr::get(c, &this, "poly")?)?;
    let monom = attr::get(c, &this, "monom")?;
    let ns = attr::get(c, &this, "ns")?;
    base::construct(c, &builder, vec![ring, poly, monom, ns], vec![])
});
pub fn is_term(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    attr::get(c, &attr::get(c, this, "poly")?, "is_term")
}
pub static RING_CALL: Op = Op::method(
    "PuiseuxRing.__call__",
    "sympy.polys.puiseux.PuiseuxRing.__call__",
    "PuiseuxRing",
    &[pos("self", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let arg = a.value(1);
        let test = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
        let class = base::global_value(c, MODULE, "dict", Value::Builtin("dict"))?;
        let dictionary = if matches!(test, Value::Builtin("isinstance")) {
            let class = if matches!(class, Value::Builtin("dict")) {
                Value::Class("dict".into())
            } else {
                class.clone()
            };
            c.host.instance_of(&arg, &class)?
        } else {
            c.host.truthy(&base::construct(
                c,
                &test,
                vec![arg.clone(), class],
                vec![],
            )?)?
        };
        if dictionary {
            return attr::call(c, &this, "from_dict", vec![arg]);
        }
        let from_poly = attr::get(c, &this, "from_poly")?;
        let parent = attr::get(c, &this, "poly_ring")?;
        let poly = base::construct(c, &parent, vec![arg], vec![])?;
        base::construct(c, &from_poly, vec![poly], vec![])
    },
)
.borrow_objects();
pub static RING_EQ: Op = Op::method(
    "PuiseuxRing.__eq__",
    "sympy.polys.puiseux.PuiseuxRing.__eq__",
    "PuiseuxRing",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let other = a.value(1);
        let test = crate::ops::polys::ring_general14::source_instance_of(
            c,
            &other,
            MODULE,
            "PuiseuxRing",
            &RING_CLASS,
        )?;
        if !c.host.truthy(&test)? {
            return Ok(Value::NotImplemented);
        }
        let symbols = compare::rich_equal(
            c,
            &attr::get(c, &this, "symbols")?,
            &attr::get(c, &other, "symbols")?,
        )?;
        if !c.host.truthy(&symbols)? {
            return Ok(symbols);
        }
        compare::rich_equal(
            c,
            &attr::get(c, &this, "domain")?,
            &attr::get(c, &other, "domain")?,
        )
    },
)
.borrow_objects();
pub static POLY_GETITEM: Op = Op::method(
    "PuiseuxPoly.__getitem__",
    "sympy.polys.puiseux.PuiseuxPoly.__getitem__",
    "PuiseuxPoly",
    &[pos("self", Ty::Any), pos("monom", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let convert = attr::get(c, &this, "_monom_toint")?;
        let monom = base::construct(
            c,
            &convert,
            vec![
                a.value(1),
                attr::get(c, &this, "monom")?,
                attr::get(c, &this, "ns")?,
            ],
            vec![],
        )?;
        slot::get_item(c, &attr::get(c, &this, "poly")?, &monom)
    },
)
.borrow_objects();

// zip's left-to-right consumption, including the final partial row, is part
// of the helper's program. Never eagerly snapshot its iterable arguments.
fn row(c: &Ctx<'_>, iterators: &[Value]) -> Result<Option<Vec<Value>>> {
    let mut values = Vec::new();
    for iterator in iterators {
        match c.host.next_object(iterator)? {
            Some(value) => values.push(value),
            None => return Ok(None),
        }
    }
    Ok(Some(values))
}
fn numerator(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    match value {
        Value::Int(_) => Ok(value.clone()),
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let element = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            match &element.coef {
                bela_polys::domain::Coef::Rat(q) => Ok(Value::Int(q.numer().clone().into())),
                _ => attr::get(c, value, "numerator"),
            }
        }
        _ => attr::get(c, value, "numerator"),
    }
}
fn monomial(c: &Ctx<'_>, a: &crate::Args, from_int: bool) -> Result<Value> {
    let tuple = base::global_value(c, MODULE, "tuple", Value::Builtin("tuple"))?;
    let monom = a.value(1);
    let shift = a.value(2);
    let ns = a.value(3);
    let has_shift = !c.host.same_object(&shift, &Value::None);
    let has_ns = !c.host.same_object(&ns, &Value::None);
    let mut inputs = vec![monom];
    if has_shift {
        inputs.push(shift);
    }
    if has_ns {
        inputs.push(ns);
    }
    let arity = inputs.len();
    let zip = if arity > 1 {
        base::global_value(c, MODULE, "zip", Value::Builtin("zip"))?
    } else {
        Value::Builtin("zip")
    };
    let custom_zip = !matches!(zip, Value::Builtin("zip"));
    let iterators = if custom_zip {
        let zipped = base::construct(c, &zip, inputs, vec![])?;
        vec![iter::of(c, &zipped)?]
    } else {
        inputs
            .iter()
            .map(|input| iter::of(c, input))
            .collect::<Result<Vec<_>>>()?
    };
    let mut locals = vec![a.value(0)];
    locals.extend(iterators);
    let generator = crate::object::generator::generator(locals, move |c, locals| {
        let values = if custom_zip {
            let Some(value) = c.host.next_object(&locals[1])? else {
                return Ok(None);
            };
            super::slim_po3_monomials::unpack(c, &value, arity)?
        } else {
            let Some(values) = row(c, &locals[1..])? else {
                return Ok(None);
            };
            values
        };
        let mut value = values[0].clone();
        let shift = has_shift.then(|| values[1].clone());
        let ns = has_ns.then(|| values[if has_shift { 2 } else { 1 }].clone());
        if from_int {
            let qq =
                base::global_value(c, MODULE, "QQ", Value::Domain(bela_polys::domain::Dom::QQ))?;
            if let Some(shift) = shift {
                value = crate::raw_ops::binary(c, Arith::Sub, &value, &shift)?;
            }
            let mut args = vec![value];
            if let Some(ns) = ns {
                args.push(ns);
            }
            if match &(qq) {
                Value::Payload(__n16_payload_0)
                    if crate::models::transport::DOMAIN
                        .borrow(&__n16_payload_0)
                        .is_some_and(|__n16_data| {
                            matches!(__n16_data, bela_polys::domain::Dom::QQ)
                        }) =>
                {
                    let bela_polys::domain::Dom::QQ = crate::models::transport::DOMAIN
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor")
                    else {
                        unreachable!("checked owner pattern")
                    };
                    true
                }
                _ => false,
            } {
                if args.len() == 1 {
                    return Ok(Some(Value::element(
                        &bela_polys::domain::Dom::QQ,
                        crate::elements::convert(c, &args[0], &bela_polys::domain::Dom::QQ)?,
                    )));
                }
                let numerator = c.host.index_integer(&args[0])?.to_big();
                let denominator = c.host.index_integer(&args[1])?.to_big();
                if denominator == num_bigint::BigInt::from(0) {
                    return Err(bela_core::Error::ZeroDivision(
                        "rational with zero denominator".into(),
                    )
                    .into());
                }
                Ok(Some(Value::element(
                    &bela_polys::domain::Dom::QQ,
                    bela_polys::domain::Coef::Rat(num_rational::BigRational::new(
                        numerator,
                        denominator,
                    )),
                )))
            } else {
                Ok(Some(base::construct(c, &qq, args, vec![])?))
            }
        } else {
            // int is loaded before the arithmetic in each generator body.
            let int = base::global_value(c, MODULE, "int", Value::Builtin("int"))?;
            if let Some(ns) = ns {
                value = crate::raw_ops::binary(c, Arith::Mul, &value, &ns)?;
            }
            value = numerator(c, &value)?;
            if let Some(shift) = shift {
                value = crate::raw_ops::binary(c, Arith::Add, &value, &shift)?;
            }
            Ok(Some(if matches!(int, Value::Builtin("int")) {
                Value::Int(c.host.int(&value)?)
            } else {
                base::construct(c, &int, vec![value], vec![])?
            }))
        }
    });
    if matches!(tuple, Value::Builtin("tuple")) {
        Ok(Value::Tuple(crate::with_iter_host(c.host, || {
            iter::items(c, &generator)
        })?))
    } else {
        base::construct(c, &tuple, vec![generator], vec![])
    }
}
macro_rules! monomial_helper {
    ($id:ident, $name:literal, $from_int:expr) => {
        pub static $id: Op = Op::method(
            concat!("PuiseuxPoly.", $name),
            concat!("sympy.polys.puiseux.PuiseuxPoly.", $name),
            "PuiseuxPoly",
            &[
                pos("cls", Ty::Any),
                pos("monom", Ty::Any),
                pos("dmonom", Ty::Any),
                pos("ns", Ty::Any),
            ],
            Ty::Any,
            |c, a| monomial(c, a, $from_int),
        )
        .classmethod()
        .borrow_objects();
    };
}
monomial_helper!(MONOM_FROMINT, "_monom_fromint", true);
monomial_helper!(MONOM_TOINT, "_monom_toint", false);

crate::register_ops! { RING_REPR, RING_STR, POLY_REPR, RING_CALL, RING_EQ, POLY_ITER, POLY_LEN, POLY_POS, POLY_NEG, POLY_GETITEM, MONOM_FROMINT, MONOM_TOINT, }
