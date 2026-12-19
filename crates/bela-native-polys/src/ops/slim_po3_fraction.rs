//! Fraction slot policy over engine-owned numerator/denominator records.
use crate::op::{Lit, Ty, opt, pos};
use crate::ops::polys::dense::{coef_in, perr};
use crate::{Ctx, Op, Result, Value};
use std::sync::Arc;
use bela_core::Error;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    domain::{Coef, Dom},
    fields::SFrac,
    rings::SPoly,
};

pub static SUBS: Op = Op::method(
    "FracElement.subs",
    "sympy.polys.fields.FracElement.subs",
    "FracElement",
    &[
        pos("self", Ty::Any),
        pos("x", Ty::Any),
        opt("a", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        use crate::object::attr;
        let this = a.value(0);
        let (numerator, denominator) = substitute(
            c,
            &attr::get(c, &this, "numer")?,
            &attr::get(c, &this, "denom")?,
            &a.value(1),
            Some(&a.value(2)),
            "subs",
        )?;
        attr::call(
            c,
            &attr::get(c, &this, "field")?,
            "new",
            vec![numerator, denominator],
        )
    },
)
.borrow_objects();

pub static EVALUATE: Op = Op::method(
    "FracElement.evaluate",
    "sympy.polys.fields.FracElement.evaluate",
    "FracElement",
    &[
        pos("self", Ty::Any),
        pos("x", Ty::Any),
        opt("a", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        use crate::object::attr;
        let this = a.value(0);
        let (numerator, denominator) = substitute(
            c,
            &attr::get(c, &this, "numer")?,
            &attr::get(c, &this, "denom")?,
            &a.value(1),
            Some(&a.value(2)),
            "evaluate",
        )?;
        let field = attr::call(c, &attr::get(c, &numerator, "ring")?, "to_field", vec![])?;
        attr::call(c, &field, "new", vec![numerator, denominator])
    },
)
.borrow_objects();

pub static COMPOSE: Op = Op::method(
    "FracElement.compose",
    "sympy.polys.fields.FracElement.compose",
    "FracElement",
    &[
        pos("self", Ty::Any),
        pos("x", Ty::Any),
        opt("a", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |_, _| Err(Error::Unsupported("compose".into()).into()),
)
.borrow_objects();
/// Fraction substitution's generator conversion and dispatch order. Keep the
/// numerator call before the denominator call, and convert each replacement
/// generator while consuming the outer iterator (not in a second pass).
pub fn substitute(
    c: &Ctx<'_>,
    numerator: &Value,
    denominator: &Value,
    generators: &Value,
    replacement: Option<&Value>,
    method: &str,
) -> Result<(Value, Value)> {
    use crate::object::{attr, iter};
    let args = match replacement.filter(|value| !c.host.same_object(value, &Value::None)) {
        Some(value) => vec![attr::call(c, generators, "to_poly", vec![])?, value.clone()],
        None => {
            let iterator = iter::of(c, generators)?;
            let mut pairs = Vec::new();
            while let Some(item) = crate::ops::polys::sparse_element_general14::next(c, &iterator)?
            {
                // The old binding decoded a Python tuple here, not a general
                // iterable. Retain its type/length errors and effect order.
                if !c.host.is_tuple(&item)? {
                    return Err(Error::Type(format!(
                        "'{}' object is not an instance of 'tuple'",
                        c.host.type_name(&item)
                    ))
                    .into());
                }
                let values = c.host.tuple_items(&item)?;
                if values.len() != 2 {
                    return Err(Error::InvalidArgument(format!(
                        "expected tuple of length 2, but got tuple of length {}",
                        values.len()
                    ))
                    .into());
                }
                pairs.push(Value::Tuple(vec![
                    attr::call(c, &values[0], "to_poly", vec![])?,
                    values[1].clone(),
                ]));
            }
            // Both sparse calls receive the same live list, including any
            // mutation made by a user override during the numerator call.
            vec![Value::Shared(crate::object::list::new(pairs).object())]
        }
    };
    let numerator = attr::call(c, numerator, method, args.clone())?;
    let denominator = attr::call(c, denominator, method, args)?;
    Ok((numerator, denominator))
}

#[derive(Clone, Copy)]
pub enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
}
impl Binary {
    pub const fn from_char(op: char) -> Self {
        match op {
            '+' => Self::Add,
            '-' => Self::Subtract,
            '*' => Self::Multiply,
            _ => Self::Divide,
        }
    }
}
fn element(c: &Ctx<'_>, value: &Value) -> Result<Option<(Dom, Coef)>> {
    super::slim_po3_sparse::carrier(c, value)
}
fn fraction(c: &Ctx<'_>, value: &Value) -> Result<(Arc<bela_polys::rings::PolyRing>, Coef)> {
    match element(c, value)? {
        Some((Dom::Frac(r), f @ (Coef::Frac(_) | Coef::BigFrac(_)))) => Ok((r, f)),
        _ => Err(Error::Type("expected a FracElement".into()).into()),
    }
}
fn machine() -> crate::NativeError {
    Error::NotImplemented("this polynomial operation requires machine-word exponents".into()).into()
}
/// The binding's optional coercion intentionally catches failed conversions,
/// but not the machine-exponent check of existing polynomial carriers.
pub fn optional(c: &Ctx<'_>, value: &Value, target: &Dom) -> Result<Option<Coef>> {
    if c.host.builtin_type_is(value, "bool", false)? {
        return Ok(None);
    }
    match element(c, value)? {
        Some((source @ Dom::Poly(_), coefficient)) => {
            let Coef::Poly(p) = &coefficient else {
                return Err(machine());
            };
            if &source == target {
                return Ok(Some(coefficient));
            }
            if p.is_ground()
                && let Ok(a) = target.convert_from(&p.constant(), &p.ring.dom)
            {
                return Ok(Some(a));
            }
            Ok(target.convert_from(&coefficient, &source).ok())
        }
        Some((source @ Dom::Frac(_), coefficient)) => {
            if !matches!(coefficient, Coef::Frac(_)) {
                return Err(machine());
            }
            if &source == target {
                return Ok(Some(coefficient));
            }
            Ok(target.convert_from(&coefficient, &source).ok())
        }
        _ => Ok(coef_in(c, value, target).ok()),
    }
}
enum Other {
    Fraction(SFrac),
    Polynomial(SPoly),
    Ground(Coef),
    Ratio(Coef, Coef),
    Unsupported,
}
fn ground(c: &Ctx<'_>, value: &Value, k: &Dom) -> Result<Other> {
    if let Some(a) = optional(c, value, k)? {
        return Ok(Other::Ground(a));
    }
    if !k.is_field() && k.has_assoc_field() {
        let field = k.get_field();
        if let Some(a) = optional(c, value, &field)? {
            let n = k.convert_from(&field.numer(&a), &field).map_err(perr)?;
            let d = k.convert_from(&field.denom(&a), &field).map_err(perr)?;
            return Ok(Other::Ratio(n, d));
        }
    }
    Ok(Other::Unsupported)
}
fn other(c: &Ctx<'_>, f: &SFrac, value: &Value) -> Result<Other> {
    let k = &f.ring.dom;
    match element(c, value)? {
        Some((Dom::Frac(_), Coef::Frac(g))) => {
            if g.ring == f.ring {
                return Ok(Other::Fraction((*g).clone()));
            }
            if *k == Dom::Frac(g.ring.clone()) {
                return ground(c, value, k);
            }
            Ok(Other::Unsupported)
        }
        Some((Dom::Poly(_), Coef::Poly(p))) => {
            if p.ring == f.ring {
                return Ok(Other::Polynomial((*p).clone()));
            }
            if *k == Dom::Poly(p.ring.clone()) {
                return Ok(Other::Ground(Coef::Poly(p)));
            }
            Ok(Other::Unsupported)
        }
        _ => ground(c, value, k),
    }
}
fn output(c: &Ctx<'_>, receiver: &Value, f: SFrac) -> Result<Value> {
    if super::slim_po3_publish::source_instance(c, receiver)? {
        super::slim_po3_publish::fraction_like(c, receiver, &f)
    } else {
        Ok(Value::element(
            &Dom::Frac(f.ring.clone()),
            Coef::Frac(Arc::new(f)),
        ))
    }
}
fn normalized(c: &Ctx<'_>, receiver: &Value, n: SPoly, d: SPoly) -> Result<Value> {
    output(c, receiver, SFrac::new(n, d).map_err(perr)?)
}
fn wide(
    c: &Ctx<'_>,
    receiver: &Value,
    ring: Arc<bela_polys::rings::PolyRing>,
    f: Coef,
    g: &Value,
    op: Binary,
    reverse: bool,
) -> Result<Value> {
    let domain = Dom::Frac(ring.clone());
    let g = match element(c, g)? {
        Some((Dom::Frac(r), g)) => {
            if r != ring {
                return Ok(Value::NotImplemented);
            }
            g
        }
        Some((Dom::Poly(r), g)) => {
            if r != ring {
                return Ok(Value::NotImplemented);
            }
            domain.convert_from(&g, &Dom::Poly(r)).map_err(perr)?
        }
        _ => match optional(c, g, &domain)? {
            Some(g) => g,
            None => return Ok(Value::NotImplemented),
        },
    };
    let (a, b) = if reverse { (&g, &f) } else { (&f, &g) };
    let result = match op {
        Binary::Add => domain.try_add(a, b).map_err(perr)?,
        Binary::Subtract => domain.try_sub(a, b).map_err(perr)?,
        Binary::Multiply => domain.try_mul(a, b).map_err(perr)?,
        Binary::Divide => domain.exquo(a, b).map_err(perr)?,
    };
    if super::slim_po3_publish::source_instance(c, receiver)? {
        super::slim_po3_publish::fraction_coefficient_like(c, receiver, &result)
    } else {
        Ok(Value::element(&domain, result))
    }
}
pub fn binary(c: &Ctx<'_>, this: &Value, g: &Value, op: Binary, reverse: bool) -> Result<Value> {
    let (ring, coefficient) = fraction(c, this)?;
    if matches!(coefficient, Coef::BigFrac(_))
        || matches!(
            element(c, g)?,
            Some((_, Coef::BigPoly(_) | Coef::BigFrac(_)))
        )
    {
        return wide(c, this, ring, coefficient, g, op, reverse);
    }
    let Coef::Frac(f) = coefficient else {
        unreachable!()
    };
    let zero = f.numer.is_zero();
    if !reverse {
        match op {
            Binary::Add | Binary::Subtract if !c.host.truthy(g)? => return Ok(this.clone()),
            Binary::Add if zero => return Ok(g.clone()),
            Binary::Subtract if zero => return crate::raw_ops::negate(c, g),
            Binary::Multiply if zero || !c.host.truthy(g)? => {
                return output(c, this, SFrac::zero(&ring));
            }
            Binary::Divide if !c.host.truthy(g)? => {
                return Err(Error::ZeroDivision(String::new()).into());
            }
            _ => (),
        }
    } else if matches!(op, Binary::Divide) && zero {
        return Err(Error::ZeroDivision(String::new()).into());
    }
    let (gn, gd) = match other(c, &f, g)? {
        Other::Fraction(g) => (g.numer, g.denom),
        Other::Polynomial(p) => (p, SPoly::one(&ring)),
        Other::Ground(a) => (SPoly::ground(&ring, a), SPoly::one(&ring)),
        Other::Ratio(n, d) => (SPoly::ground(&ring, n), SPoly::ground(&ring, d)),
        Other::Unsupported => {
            // Python does not try a reflected slot for equal runtime types.
            // A fraction in the ground field must therefore explicitly let
            // the enclosing field handle it, as the source slots do.
            if !reverse {
                let reflected = match op {
                    Binary::Add => "__radd__",
                    Binary::Subtract => "__rsub__",
                    Binary::Multiply => "__rmul__",
                    Binary::Divide => "__rtruediv__",
                };
                let delegate = match element(c, g)? {
                    Some((Dom::Frac(outer), _)) => outer.dom == Dom::Frac(ring.clone()),
                    Some((Dom::Poly(_), _)) => true,
                    _ => false,
                };
                if delegate {
                    return crate::object::attr::call(c, g, reflected, vec![this.clone()]);
                }
            }
            return Ok(Value::NotImplemented);
        }
    };
    let (an, ad, bn, bd) = if reverse {
        (&gn, &gd, &f.numer, &f.denom)
    } else {
        (&f.numer, &f.denom, &gn, &gd)
    };
    match op {
        Binary::Add | Binary::Subtract => {
            let add = matches!(op, Binary::Add);
            let (n, d) = if ad == bd {
                (if add { an.add(bn) } else { an.sub(bn) }, ad.clone())
            } else {
                let (x, y) = (an.mul(bd), ad.mul(bn));
                (if add { x.add(&y) } else { x.sub(&y) }, ad.mul(bd))
            };
            normalized(c, this, n, d)
        }
        Binary::Multiply => normalized(c, this, an.mul(bn), ad.mul(bd)),
        Binary::Divide => normalized(c, this, an.mul(bd), ad.mul(bn)),
    }
}
pub fn child(c: &Ctx<'_>, this: &Value, name: &'static str) -> Result<Value> {
    if let Some(owner) = c.host.shared_object(this)?
        && owner
            .typed::<crate::ops::polys::element_state::Owner>()
            .is_some()
    {
        let op = &crate::ops::polys::element_state::FRAC_GET;
        return op.run(
            c,
            &crate::bind(
                op,
                vec![Value::Shared(owner), Value::str(name)],
                Vec::<(String, Value)>::new(),
            )?,
        );
    }
    let (_, coefficient) = fraction(c, this)?;
    let coefficient = match coefficient {
        Coef::Frac(f) => Coef::Poly(Arc::new(if name == "numer" {
            f.numer.clone()
        } else {
            f.denom.clone()
        })),
        Coef::BigFrac(f) => bela_polys::domain::wide::pack_polynomial(if name == "numer" {
            f.numer.clone()
        } else {
            f.denom.clone()
        }),
        _ => unreachable!(),
    };
    let ring = match &coefficient {
        Coef::Poly(p) => p.ring.clone(),
        Coef::BigPoly(p) => p.ring.clone(),
        _ => unreachable!(),
    };
    Ok(Value::element(&Dom::Poly(ring), coefficient))
}
pub fn equal(c: &Ctx<'_>, this: &Value, g: &Value) -> Result<bool> {
    let (ring, f) = fraction(c, this)?;
    let other = element(c, g)?;
    let numer = child(c, this, "numer")?;
    if matches!(f, Coef::BigFrac(_)) || matches!(other, Some((_, Coef::BigFrac(_)))) {
        if let Some((Dom::Frac(ring2), g)) = other {
            return Ok(ring == ring2 && f == g);
        }
        let denominator = child(c, this, "denom")?;
        let (domain, d) = element(c, &denominator)?
            .ok_or_else(|| Error::Type("expected a PolyElement".into()))?;
        return Ok(domain.is_one(&d) && super::slim_po3_sparse::equal_protocol(c, &numer, g)?);
    }
    let Coef::Frac(f) = f else { unreachable!() };
    if let Some((_, Coef::Frac(g))) = other
        && f.ring == g.ring
    {
        return Ok(f.numer == g.numer && f.denom == g.denom);
    }
    Ok(super::slim_po3_sparse::equal_protocol(c, &numer, g)? && f.denom.is_one())
}
pub fn format(c: &Ctx<'_>, this: &Value) -> Result<String> {
    use super::slim_po3_printing::{precedence, str_protocol};
    use bela_core::display::precedence as prec;
    let n = child(c, this, "numer")?;
    let d = child(c, this, "denom")?;
    let (domain, coefficient) =
        element(c, &d)?.ok_or_else(|| Error::Type("expected a PolyElement".into()))?;
    if domain.is_one(&coefficient) {
        return str_protocol(c, &n);
    }
    let paren = |value: &Value, level: f64| -> Result<String> {
        let text = str_protocol(c, value)?;
        if precedence(c, value)? < level {
            Ok(format!("({text})"))
        } else {
            Ok(text)
        }
    };
    Ok(format!(
        "{}/{}",
        paren(&n, f64::from(prec::MUL))?,
        paren(&d, f64::from(prec::ATOM))?
    ))
}
macro_rules! binary_op {
    ($id:ident,$name:literal,$source:literal,$op:ident,$reverse:expr) => {
        pub static $id: Op = Op::method(
            concat!("FracElement.", $source),
            concat!("sympy.polys.fields.FracElement.", $source),
            "FracElement",
            &[pos("self", Ty::Any), pos("g", Ty::Any)],
            Ty::Any,
            |c, a| binary(c, &a.value(0), &a.value(1), Binary::$op, $reverse),
        )
        .borrow_objects();
    };
}
binary_op!(ADD, "_slim_po3_frac_add", "__add__", Add, false);
binary_op!(RADD, "_slim_po3_frac_radd", "__radd__", Add, true);
binary_op!(SUB, "_slim_po3_frac_sub", "__sub__", Subtract, false);
binary_op!(RSUB, "_slim_po3_frac_rsub", "__rsub__", Subtract, true);
binary_op!(MUL, "_slim_po3_frac_mul", "__mul__", Multiply, false);
binary_op!(RMUL, "_slim_po3_frac_rmul", "__rmul__", Multiply, true);
binary_op!(DIV, "_slim_po3_frac_div", "__truediv__", Divide, false);
binary_op!(RDIV, "_slim_po3_frac_rdiv", "__rtruediv__", Divide, true);
pub static EQ: Op = Op::function(
    "_slim_po3_frac_eq",
    "sympy_bela._runtime.po3.slim_po3_frac_eq",
    &[pos("self", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::Bool(equal(c, &a.value(0), &a.value(1))?)),
)
.borrow_objects();
pub static STRING: Op = Op::method(
    "FracElement.__str__",
    "sympy.polys.fields.FracElement.__str__",
    "FracElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::str(&format(c, &a.value(0))?)),
)
.borrow_objects();
pub static REPR: Op = Op::method(
    "FracElement.__repr__",
    "sympy.polys.fields.FracElement.__repr__",
    "FracElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::str(&format(c, &a.value(0))?)),
)
.borrow_objects();
crate::register_ops! { ADD,RADD,SUB,RSUB,MUL,RMUL,DIV,RDIV,EQ,STRING,REPR,SUBS,EVALUATE,COMPOSE }
