//! Sparse division slots: live source dispatch and intrinsic mathematical leaves.
use crate::object::{attr, base};
use crate::op::{Ty, pos};
use crate::ops::polys::{
    dense::perr,
    sparse_add22::{domain_new, nested},
};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    domain::{Coef, Dom, PolyError},
    rings::SPoly,
};

#[derive(Clone, Copy)]
enum Kind {
    Exact,
    Quotient,
    Remainder,
    Pair,
}
impl Kind {
    fn method(self) -> &'static str {
        match self {
            Self::Exact => "exquo",
            Self::Quotient => "quo",
            Self::Remainder => "rem",
            Self::Pair => "div",
        }
    }
    fn reflected(self) -> &'static str {
        match self {
            Self::Exact | Self::Quotient => "__rtruediv__",
            Self::Remainder => "__rmod__",
            Self::Pair => "__rdivmod__",
        }
    }
}
fn divide(c: &Ctx<'_>, left: Value, right: Value, kind: Kind, reflected: bool) -> Result<Value> {
    if !super::slim_po3_publish::source_instance(c, &left)? {
        return detached(c, &left, &right, kind, reflected);
    }
    let ring = attr::get(c, &left, "ring")?;
    if reflected {
        let ground = match attr::call(c, &ring, "ground_new", vec![right]) {
            Ok(value) => value,
            Err(error) => {
                let class = base::global_value(
                    c,
                    "sympy.polys.rings",
                    "CoercionFailed",
                    Value::Class("CoercionFailed".into()),
                )?;
                if c.host.exception_matches(&error, &class)? {
                    return Ok(Value::NotImplemented);
                }
                return Err(error);
            }
        };
        return attr::call(c, &ground, kind.method(), vec![left]);
    }
    if !c.truthy(&right)? {
        return Err(bela_core::Error::ZeroDivision("polynomial division".into()).into());
    }
    if c.truthy(&attr::call(c, &ring, "is_element", vec![right.clone()])?)? {
        return attr::call(c, &left, kind.method(), vec![right]);
    }
    if let Some(result) = nested(c, &ring, &right, &left, kind.reflected())? {
        return Ok(result);
    }
    let Some(ground) = domain_new(c, &ring, right)? else {
        return Ok(Value::NotImplemented);
    };
    match kind {
        Kind::Exact | Kind::Quotient => attr::call(c, &left, "quo_ground", vec![ground]),
        Kind::Remainder => attr::call(c, &left, "rem_ground", vec![ground]),
        Kind::Pair => {
            let quotient = attr::call(c, &left, "quo_ground", vec![ground.clone()])?;
            let remainder = attr::call(c, &left, "rem_ground", vec![ground])?;
            Ok(Value::Tuple(vec![quotient, remainder]))
        }
    }
}
macro_rules! operation {
    ($id:ident, $name:literal, $kind:ident, $reflected:literal) => {
        pub static $id: Op = Op::method(
            concat!("PolyElement.", $name),
            concat!("sympy.polys.rings.PolyElement.", $name),
            "PolyElement",
            &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
            Ty::Any,
            |c, a| divide(c, a.value(0), a.value(1), Kind::$kind, $reflected),
        )
        .borrow_objects();
    };
}
operation!(EXACT, "__truediv__", Exact, false);
operation!(QUOTIENT, "__floordiv__", Quotient, false);
operation!(REMAINDER, "__mod__", Remainder, false);
operation!(PAIR, "__divmod__", Pair, false);
operation!(REFLECTED_EXACT, "__rtruediv__", Exact, true);
operation!(REFLECTED_QUOTIENT, "__rfloordiv__", Quotient, true);
operation!(REFLECTED_REMAINDER, "__rmod__", Remainder, true);
operation!(REFLECTED_PAIR, "__rdivmod__", Pair, true);

fn detached(
    c: &Ctx<'_>,
    left: &Value,
    right: &Value,
    kind: Kind,
    reflected: bool,
) -> Result<Value> {
    if !reflected && !c.truthy(right)? {
        return Err(bela_core::Error::ZeroDivision("polynomial division".into()).into());
    }
    let Some((Dom::Poly(ring), coefficient)) = crate::elements::element_of(c, left)? else {
        return Err(bela_core::Error::Type("expected a PolyElement".into()).into());
    };
    if reflected {
        let Coef::Poly(f) = coefficient else {
            return Err(bela_core::Error::NotImplemented(
                "this polynomial operation requires machine-word exponents".into(),
            )
            .into());
        };
        let Some(ground) = super::slim_po3_fraction::optional(c, right, &ring.dom)? else {
            return Ok(Value::NotImplemented);
        };
        return small(&SPoly::ground(&ring, ground), &f, kind);
    }
    let other = crate::elements::element_of(c, right)?;
    if let Some((Dom::Poly(other_ring), other_coefficient)) = &other {
        if other_ring == &ring {
            if let (Coef::Poly(f), Coef::Poly(g)) = (&coefficient, other_coefficient) {
                return small(f, g, kind);
            }
            let f = bela_polys::domain::wide::polynomial(&coefficient);
            let g = bela_polys::domain::wide::polynomial(other_coefficient);
            let (q, r) = f.div(&g).map_err(perr)?;
            if matches!(kind, Kind::Exact) && !r.is_zero() {
                return Err(perr(PolyError::ExactQuotientFailed));
            }
            return packed(q, r, kind);
        }
        if !matches!(coefficient, Coef::Poly(_)) || matches!(other_coefficient, Coef::BigPoly(_)) {
            return Ok(Value::NotImplemented);
        }
        if other_ring.dom == Dom::Poly(ring.clone()) && matches!(kind, Kind::Exact | Kind::Quotient)
        {
            return detached(c, right, left, Kind::Exact, true);
        }
        if ring.dom != Dom::Poly(other_ring.clone()) {
            return Ok(Value::NotImplemented);
        }
    }
    let Some(ground) = super::slim_po3_fraction::optional(c, right, &ring.dom)? else {
        return Ok(Value::NotImplemented);
    };
    match coefficient {
        Coef::Poly(f) => {
            let q = if matches!(kind, Kind::Remainder) {
                SPoly::zero(&ring)
            } else {
                f.quo_ground(&ground).map_err(perr)?
            };
            let r = if matches!(kind, Kind::Remainder | Kind::Pair) {
                f.trunc_ground(&ground).map_err(perr)?
            } else {
                SPoly::zero(&ring)
            };
            Ok(select(
                super::slim_po3_sparse::output(q),
                super::slim_po3_sparse::output(r),
                kind,
            ))
        }
        Coef::BigPoly(f) => {
            let q = f.quo_ground(&ground).map_err(perr)?;
            let r = if matches!(kind, Kind::Remainder | Kind::Pair) {
                f.trunc_ground(&ground).map_err(perr)?
            } else {
                bela_polys::rings::big::BigPoly::zero(&ring)
            };
            packed(q, r, kind)
        }
        _ => unreachable!(),
    }
}
fn small(f: &SPoly, g: &SPoly, kind: Kind) -> Result<Value> {
    use super::slim_po3_sparse::output;
    Ok(match kind {
        Kind::Exact => output(f.exquo(g).map_err(perr)?),
        Kind::Quotient => output(f.quo(g).map_err(perr)?),
        Kind::Remainder => output(f.rem(g).map_err(perr)?),
        Kind::Pair => {
            let (q, r) = f.div(g).map_err(perr)?;
            Value::Tuple(vec![output(q), output(r)])
        }
    })
}
fn select(q: Value, r: Value, kind: Kind) -> Value {
    match kind {
        Kind::Remainder => r,
        Kind::Pair => Value::Tuple(vec![q, r]),
        _ => q,
    }
}
fn packed(
    q: bela_polys::rings::big::BigPoly,
    r: bela_polys::rings::big::BigPoly,
    kind: Kind,
) -> Result<Value> {
    let domain = Dom::Poly(q.ring.clone());
    let make = |poly| Value::element(&domain, bela_polys::domain::wide::pack_polynomial(poly));
    Ok(select(make(q), make(r), kind))
}
crate::register_ops! { EXACT, QUOTIENT, REMAINDER, PAIR, REFLECTED_EXACT, REFLECTED_QUOTIENT, REFLECTED_REMAINDER, REFLECTED_PAIR }
