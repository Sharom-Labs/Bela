//! Puiseux/series entry points and root approximations with owned numeric data.
use super::polys::ring_series::PuiseuxValue;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::runtime_object::RuntimeObject;
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::{Context, Error, Expr, Integer};
use bela_mp::mpf::{self, Mpf};
use bela_polytools::prelude::RootofApproxContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub static PUISEUX_RING: Op = Op::function(
    "puiseux_ring",
    "sympy.polys.puiseux.puiseux_ring",
    &[pos("symbols", Ty::Any), pos("domain", Ty::Any)],
    Ty::Any,
    |c, a| {
        let constructor = &super::polys::puiseux::RING;
        let args = crate::bind(
            constructor,
            vec![a.value(0), a.value(1)],
            Vec::<(&str, Value)>::new(),
        )?;
        let __n16_source_24 = constructor.run(c, &args)?;
        let Some(ring) = crate::models::transport::puiseux_ring(&__n16_source_24) else {
            unreachable!("ring constructor returns a PuiseuxRing")
        };
        let parent = Value::PuiseuxRing(ring.clone());
        let mut values = vec![parent.clone()];
        for i in 0..ring.ngens() {
            values.push(Value::Puiseux(Arc::new(PuiseuxValue {
                p: bela_polys::puiseux::PuiseuxPoly::generator(&ring, i),
                source: Some(parent.clone()),
            })));
        }
        Ok(Value::Tuple(values))
    },
);
pub static RS_SERIES: Op = Op::function(
    "rs_series",
    "sympy.polys.ring_series.rs_series",
    &[
        pos("expr", Ty::Any),
        pos("a", Ty::Any),
        pos("prec", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        use bela_polytools::ring_series::rs_series::{SeriesSource, prepare_series_source};
        fn source_shape(c: &Ctx<'_>, value: &Value) -> Result<SeriesSource<Value>> {
            if crate::object::dict::of(value).is_some()
                || (matches!(value, Value::Foreign(_))
                    && c.host.same_object(
                        &c.host.class_of(value)?,
                        &crate::object::base::global_value(
                            c,
                            "builtins",
                            "dict",
                            Value::Class("dict".into()),
                        )?,
                    ))
            {
                return Ok(SeriesSource::Mapping);
            }
            Ok(match value {
                Value::None => SeriesSource::Null,
                Value::Bool(value) => SeriesSource::Boolean(*value),
                Value::Dict(_) => SeriesSource::Mapping,
                Value::List(values) | Value::Tuple(values) => SeriesSource::Sequence(
                    values
                        .iter()
                        .map(|value| source_shape(c, value))
                        .collect::<Result<_>>()?,
                ),
                _ => SeriesSource::Scalar(value.clone()),
            })
        }
        let source = a.value(0);
        let input = prepare_series_source(
            &source_shape(c, &source)?,
            |value| c.sympify_expr(value),
            || c.sympify_expr(&a.value(1)),
            || crate::object::attr::get(c, &source, "args").map(drop),
            super::polys::dense::perr,
        )?;
        let precision =
            c.host.index_integer(&a.value(2))?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C long".into())
            })?;
        let prec = bela_polys::puiseux::Q::from_integer(precision);
        let result = c
            .detached_value(|| input.expand(prec))?
            .map_err(super::polys::dense::perr)?;
        let polynomial = result.into_polynomial();
        let entries = polynomial
            .terms
            .into_iter()
            .map(|(powers, coefficient)| {
                let monomial = powers
                    .into_iter()
                    .map(|power| match power {
                        bela_polytools::ring_series::rs_series::SeriesExponent::Zero => {
                            Value::int(0)
                        }
                        bela_polytools::ring_series::rs_series::SeriesExponent::Symbolic(
                            number,
                        ) => Value::Expr(c.core.number(number)),
                    })
                    .collect();
                (
                    Value::Tuple(monomial),
                    Value::element(&polynomial.ring.dom, coefficient),
                )
            })
            .collect();
        let class = crate::object::base::global_value(
            c,
            "sympy.polys.rings",
            "PolyElement",
            Value::ClassIdentity(super::polys::sparse_element_general14::CLASS.identity()),
        )?;
        crate::object::base::construct(
            c,
            &class,
            vec![
                super::polys::parents::value(polynomial.ring, false),
                Value::Dict(entries),
            ],
            vec![],
        )
    },
);
pub const MPF: &str = "mpmath.ctx_mp_python.mpf";
pub const MPC: &str = "mpmath.ctx_mp_python.mpc";
pub fn is_mp(class: &str) -> bool {
    matches!(class, MPF | MPC)
}
fn raw(m: &Mpf) -> Value {
    Value::Tuple(vec![
        Value::int(m.sign.into()),
        Value::Int(Integer::from_big(m.man.clone())),
        Value::Int(Integer::from_big(m.exp.to_big())),
        Value::int(m.bc),
    ])
}
fn integer(v: &Value) -> Result<Integer> {
    if let Value::Int(n) = v {
        Ok(n.clone())
    } else {
        Err(Error::Type("mpmath tuple field must be int".into()).into())
    }
}
fn decode(v: &Value) -> Result<Mpf> {
    let Value::Tuple(xs) = v else {
        return Err(Error::Type("mpmath payload must be tuple".into()).into());
    };
    if xs.len() != 4 {
        return Err(Error::Type("mpmath tuple must have four fields".into()).into());
    }
    let sign = integer(&xs[0])?
        .to_i64()
        .ok_or_else(|| Error::Overflow("mpmath sign overflow".into()))?;
    let bc = integer(&xs[3])?
        .to_i64()
        .ok_or_else(|| Error::Overflow("mpmath bitcount overflow".into()))?;
    Ok(Mpf::new(
        sign as u8,
        integer(&xs[1])?.to_big(),
        integer(&xs[2])?.to_big(),
        bc,
    ))
}
fn parts(o: &RuntimeObject) -> Result<(Mpf, Option<Mpf>)> {
    if o.class == MPF {
        return Ok((decode(&o.attribute("_mpf_")?)?, None));
    }
    let Value::Tuple(xs) = o.attribute("_mpc_")? else {
        return Err(Error::Type("mpc payload must be tuple".into()).into());
    };
    if xs.len() != 2 {
        return Err(Error::Type("mpc tuple must have two fields".into()).into());
    }
    Ok((decode(&xs[0])?, Some(decode(&xs[1])?)))
}
/// Render actual mpf/mpc data at its captured display context precision.
pub fn mp_repr(o: &RuntimeObject, repr: bool) -> Result<String> {
    let prec = integer(&o.attribute("_context_prec")?)?
        .to_i64()
        .unwrap_or(53);
    let dps = if repr {
        mpf::repr_dps(prec)
    } else {
        mpf::prec_to_dps(prec)
    };
    let (re, im) = parts(o)?;
    let part = |x: &Mpf| mpf::to_str(x, dps, true, None, None, false);
    Ok(match im {
        None => {
            if repr {
                format!("mpf('{}')", part(&re))
            } else {
                part(&re)
            }
        }
        Some(im) => {
            if repr {
                format!("mpc(real='{}', imag='{}')", part(&re), part(&im))
            } else {
                let i = part(&im);
                if let Some(i) = i.strip_prefix('-') {
                    format!("({} - {i}j)", part(&re))
                } else {
                    format!("({} + {i}j)", part(&re))
                }
            }
        }
    })
}
/// Numeric reconstruction lets subsequent C math calls consume the result.
pub fn mp_expr(c: &Context, o: &RuntimeObject) -> Result<Expr> {
    let (re, im) = parts(o)?;
    let p = integer(&o.attribute("_context_prec")?)?
        .to_i64()
        .unwrap_or(53);
    let real = c.float_mpf(re, p, true);
    Ok(if let Some(im) = im {
        c.add([
            real,
            c.mul([
                c.float_mpf(im, p, true),
                c.special(bela_core::Special::ImaginaryUnit),
            ])?,
        ])?
    } else {
        real
    })
}
pub fn mp_value(c: &Ctx<'_>, re: Mpf, im: Option<Mpf>) -> Result<Value> {
    let default = Value::RuntimeObject(Arc::new(RuntimeObject {
        class: "mpmath.ctx_mp.MPContext".into(),
        fields: vec![("prec".into(), Value::int(53))],
        text: None,
        original: None,
    }));
    let context = c.host.module_value("mpmath", "mp", default)?;
    let prec = c.index(&c.host.get_attr(&context, "prec")?, "prec")?;
    let (class, field, payload) = match im {
        None => (MPF, "_mpf_", raw(&re)),
        Some(im) => (MPC, "_mpc_", Value::Tuple(vec![raw(&re), raw(&im)])),
    };
    let mut o = RuntimeObject {
        class: class.into(),
        fields: vec![
            (field.into(), payload),
            ("_context_prec".into(), Value::int(prec)),
        ],
        text: None,
        original: None,
    };
    o.text = Some(mp_repr(&o, false)?);
    Ok(Value::RuntimeObject(Arc::new(o)))
}
pub static COMPLEXROOTOF_EVAL_APPROX: Op = Op::method(
    "ComplexRootOf.eval_approx",
    "sympy.polys.rootoftools.ComplexRootOf.eval_approx",
    "ComplexRootOf",
    &[
        pos("self", Ty::Any),
        pos("n", Ty::Any),
        opt("return_mpmath", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let root = c.sympify_expr(&a.value(0))?;
        let n = c.index(&Value::Int(c.host.int(&a.value(1))?), "n")?;
        if c.truthy(&a.value(2))? {
            let (re, im, _prec) = c.detached(|| c.core.crootof_eval_approx_mpf(&root, n))?;
            mp_value(
                c,
                re,
                if c.core.crootof_is_real(&root)? {
                    None
                } else {
                    Some(im)
                },
            )
        } else {
            Ok(Value::Expr(
                c.detached(|| c.core.crootof_eval_approx(&root, n))?,
            ))
        }
    },
);
crate::register_ops! { RS_SERIES,COMPLEXROOTOF_EVAL_APPROX, }
