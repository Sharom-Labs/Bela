//! Sparse distributed modules: shared value conversion around the engine kernels.
use super::dense::{coef_in, perr};
use super::domains::{dom, order_of};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Lit, Ty, opt, pos, varkw};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::{distributedmodules as dm, domain::Dom};

pub fn seq(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        _ => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            ))
            .into()
        }),
    }
}
pub fn item(ctx: &Ctx<'_>, v: &Value, i: usize) -> Result<Value> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => xs.get(i).cloned().ok_or_else(|| {
            Error::Index(
                if matches!(v, Value::Tuple(_)) {
                    "tuple index out of range"
                } else {
                    "list index out of range"
                }
                .into(),
            )
            .into()
        }),
        _ => ctx
            .host
            .call_method(v, "__getitem__", vec![Value::int_u64(i as u64)], vec![]),
    }
}
pub fn monom(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<usize>> {
    seq(ctx, v)?
        .iter()
        .map(|x| super::dense::usize_arg(ctx, x, "exponent"))
        .collect()
}
pub fn ints(xs: &[usize]) -> Value {
    Value::Tuple(xs.iter().map(|x| Value::int_u64(*x as u64)).collect())
}
fn sdm(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<dm::Sdm> {
    seq(ctx, v)?
        .iter()
        .map(|t| {
            Ok((
                monom(ctx, &item(ctx, t, 0)?)?,
                coef_in(ctx, &item(ctx, t, 1)?, k)?,
            ))
        })
        .collect()
}
fn sdms(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<Vec<dm::Sdm>> {
    seq(ctx, v)?.iter().map(|x| sdm(ctx, x, k)).collect()
}
fn out(f: dm::Sdm, k: &Dom) -> Value {
    Value::List(
        f.into_iter()
            .map(|(m, c)| Value::Tuple(vec![ints(&m), Value::element(k, c)]))
            .collect(),
    )
}
macro_rules! op {
    ($id:ident, $name:literal, [$($p:literal),*], $body:expr) => {
        pub static $id: Op = Op::function($name, concat!("sympy.polys.distributedmodules.",$name), &[$(pos($p,Ty::Any)),*], Ty::Any, $body);
    };
}
op!(ZERO, "sdm_zero", [], |_, _| Ok(Value::List(vec![])));
op!(LM, "sdm_LM", ["f"], |ctx, a| item(
    ctx,
    &item(ctx, &a.value(0), 0)?,
    0
));
op!(LT, "sdm_LT", ["f"], |ctx, a| item(ctx, &a.value(0), 0));
pub static LC: Op = Op::function(
    "sdm_LC",
    "sympy.polys.distributedmodules.sdm_LC",
    &[pos("f", Ty::Any), pos("K", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = a.value(0);
        if !ctx.truthy(&f)? {
            match ctx.domain(&a.value(1))? {
                Some(k) => Ok(Value::element(&k, k.zero())),
                None => ctx.host.get_attr(&a.value(1), "zero"),
            }
        } else {
            item(ctx, &item(ctx, &f, 0)?, 1)
        }
    },
)
.borrow_objects()
.fast(crate::Fast::Dense(crate::DenseFast::SdmLC));
op!(TO_DICT, "sdm_to_dict", ["f"], |ctx, a| {
    let mut d = Vec::new();
    for t in seq(ctx, &a.value(0))? {
        let m = item(ctx, &t, 0)?;
        let c = item(ctx, &t, 1)?;
        let mut found = None;
        for (i, (key, _)) in d.iter().enumerate() {
            if ctx.host.eq(key, &m)? {
                found = Some(i);
                break;
            }
        }
        if let Some(i) = found {
            d[i].1 = c;
        } else {
            d.push((m, c));
        }
    }
    Ok(Value::Dict(d))
});
op!(STRIP, "sdm_strip", ["f"], |ctx, a| {
    let mut xs = vec![];
    for t in seq(ctx, &a.value(0))? {
        if ctx.truthy(&item(ctx, &t, 1)?)? {
            xs.push(t);
        }
    }
    Ok(Value::List(xs))
});
fn sort(ctx: &Ctx<'_>, terms: Vec<Value>, order: &Value, strip: bool) -> Result<Value> {
    let o = order_of(ctx, order)?;
    let mut xs = vec![];
    for t in terms {
        if !strip || ctx.truthy(&item(ctx, &t, 1)?)? {
            xs.push((o.key(&monom(ctx, &item(ctx, &t, 0)?)?), t));
        }
    }
    xs.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(Value::List(xs.into_iter().map(|(_, t)| t).collect()))
}
op!(SORT, "sdm_sort", ["f", "O"], |ctx, a| sort(
    ctx,
    seq(ctx, &a.value(0))?,
    &a.value(1),
    false
));
op!(FROM_DICT, "sdm_from_dict", ["d", "O"], |ctx, a| {
    let xs = match &a.value(0) {
        Value::Dict(xs) => xs.clone(),
        v => match ctx.host.items(v)? {
            Some(crate::Items::Mapping(xs)) => xs,
            _ => return Err(Error::Type("expected dict".into()).into()),
        },
    };
    sort(
        ctx,
        xs.into_iter()
            .map(|(m, c)| Value::Tuple(vec![m, c]))
            .collect(),
        &a.value(1),
        true,
    )
});
op!(
    MONOM_DIVIDES,
    "sdm_monomial_divides",
    ["A", "B"],
    |ctx, a| Ok(Value::Bool(dm::sdm_monomial_divides(
        &monom(ctx, &a.value(0))?,
        &monom(ctx, &a.value(1))?
    )))
);
fn degree(ctx: &Ctx<'_>, f: &Value, ecart: bool) -> Result<Value> {
    let terms = seq(ctx, f)?;
    let mut degrees = terms.iter().map(|term| -> Result<num_bigint::BigInt> {
        // Slot zero is the module component, not a polynomial exponent.
        // The remaining exponents are summed as exact integers.
        let mut degree = num_bigint::BigInt::default();
        for exponent in seq(ctx, &item(ctx, term, 0)?)?.iter().skip(1) {
            degree += ctx.host.index_integer(exponent)?.to_big();
        }
        Ok(degree)
    });
    let leading = degrees.next()
        .ok_or_else(|| Error::InvalidArgument("max() iterable argument is empty".into()))??;
    let mut largest = leading.clone();
    for degree in degrees {
        largest = largest.max(degree?);
    }
    Ok(crate::context::readers::int_val(if ecart { largest - leading } else { largest }))
}
op!(DEG, "sdm_deg", ["f"], |ctx, a| degree(
    ctx,
    &a.value(0),
    false
));
op!(ECART, "sdm_ecart", ["f"], |ctx, a| degree(
    ctx,
    &a.value(0),
    true
));
op!(ADD, "sdm_add", ["f", "g", "O", "K"], |ctx, a| {
    let o = order_of(ctx, &a.value(2))?;
    let k = dom(ctx, &a.value(3))?;
    Ok(out(
        dm::sdm_add(
            &sdm(ctx, &a.value(0), &k)?,
            &sdm(ctx, &a.value(1), &k)?,
            &o,
            &k,
        ),
        &k,
    ))
});
op!(
    MUL_TERM,
    "sdm_mul_term",
    ["f", "term", "O", "K"],
    |ctx, a| {
        let _ = order_of(ctx, &a.value(2))?;
        let k = dom(ctx, &a.value(3))?;
        let t = a.value(1);
        Ok(out(
            dm::sdm_mul_term(
                &sdm(ctx, &a.value(0), &k)?,
                &monom(ctx, &item(ctx, &t, 0)?)?,
                &coef_in(ctx, &item(ctx, &t, 1)?, &k)?,
                &k,
            ),
            &k,
        ))
    }
);
macro_rules! nf {
    ($id:ident,$name:literal,$which:expr) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.polys.distributedmodules.", $name),
            &[
                pos("f", Ty::Any),
                pos("G", Ty::Any),
                pos("O", Ty::Any),
                pos("K", Ty::Any),
                opt("phantom", Ty::Any, Lit::None),
            ],
            Ty::Any,
            |ctx, a| {
                let o = order_of(ctx, &a.value(2))?;
                let k = dom(ctx, &a.value(3))?;
                let ph = a.value(4);
                let ph = if ph.is_none() {
                    None
                } else {
                    Some((
                        sdm(ctx, &item(ctx, &ph, 0)?, &k)?,
                        sdms(ctx, &item(ctx, &ph, 1)?, &k)?,
                    ))
                };
                let (h, hp) = $which(
                    &sdm(ctx, &a.value(0), &k)?,
                    &sdms(ctx, &a.value(1), &k)?,
                    &o,
                    &k,
                    ph,
                )
                .map_err(perr)?;
                Ok(match hp {
                    Some(p) => Value::Tuple(vec![out(h, &k), out(p, &k)]),
                    None => out(h, &k),
                })
            },
        );
    };
}
nf!(NF_MORA, "sdm_nf_mora", dm::sdm_nf_mora);
nf!(NF_BUCHBERGER, "sdm_nf_buchberger", dm::sdm_nf_buchberger);
op!(
    NF_REDUCED,
    "sdm_nf_buchberger_reduced",
    ["f", "G", "O", "K"],
    |ctx, a| {
        let o = order_of(ctx, &a.value(2))?;
        let k = dom(ctx, &a.value(3))?;
        Ok(out(
            dm::sdm_nf_buchberger_reduced(
                &sdm(ctx, &a.value(0), &k)?,
                &sdms(ctx, &a.value(1), &k)?,
                &o,
                &k,
            )
            .map_err(perr)?,
            &k,
        ))
    }
);
/// Convert expression vectors using the same shared polynomial-options kernel.
pub static FROM_VECTOR: Op = Op::function(
    "sdm_from_vector",
    "sympy.polys.distributedmodules.sdm_from_vector",
    &[
        pos("vec", Ty::Any),
        pos("O", Ty::Any),
        pos("K", Ty::Any),
        varkw("opts"),
    ],
    Ty::Any,
    |ctx, a| {
        let k = dom(ctx, &a.value(2))?;
        let op = &super::polyutils::PARALLEL_DICT_FROM_EXPR;
        let args = crate::bind::bind(op, vec![a.value(0)], a.varkw.clone())?;
        let result = (op.kernel)(ctx, &args)?;
        let reps = seq(ctx, &item(ctx, &result, 0)?)?;
        let mut terms = vec![];
        for (i, rep) in reps.into_iter().enumerate() {
            let Value::Dict(entries) = rep else {
                unreachable!()
            };
            for (m, c) in entries {
                let mut mm = vec![i];
                mm.extend(monom(ctx, &m)?);
                terms.push((mm, coef_in(ctx, &c, &k)?));
            }
        }
        Ok(out(
            dm::sdm_from_dict(terms, &order_of(ctx, &a.value(1))?),
            &k,
        ))
    },
);

/// Group by component, with duplicate terms and domain validation handled by Poly.
pub static TO_VECTOR: Op = Op::function(
    "sdm_to_vector",
    "sympy.polys.distributedmodules.sdm_to_vector",
    &[
        pos("f", Ty::Any),
        pos("gens", Ty::Any),
        pos("K", Ty::Any),
        opt("n", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |ctx, a| {
        let mut parts: Vec<(Value, Vec<(Value, Value)>)> = vec![];
        for term in seq(ctx, &a.value(0))? {
            let m = seq(ctx, &item(ctx, &term, 0)?)?;
            let Some((component, powers)) = m.split_first() else {
                return Err(Error::Index("tuple index out of range".into()).into());
            };
            let mut group = None;
            for (i, (key, _)) in parts.iter().enumerate() {
                if ctx.host.eq(key, component)? {
                    group = Some(i);
                    break;
                }
            }
            let i = group.unwrap_or_else(|| {
                parts.push((component.clone(), vec![]));
                parts.len() - 1
            });
            let key = Value::Tuple(powers.to_vec());
            let c = item(ctx, &term, 1)?;
            let terms = &mut parts[i].1;
            let mut existing = None;
            for (j, (m, _)) in terms.iter().enumerate() {
                if ctx.host.eq(m, &key)? {
                    existing = Some(j);
                    break;
                }
            }
            if let Some(j) = existing {
                terms[j].1 = c;
            } else {
                terms.push((key, c));
            }
        }
        let n = a.value(3);
        let n = if ctx.truthy(&n)? {
            ctx.host.index_integer(&n)?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C long".into())
            })?
        } else {
            parts.len() as i64
        };
        let mut result = vec![];
        for i in 0..n {
            let mut terms = None;
            for (component, values) in &parts {
                if ctx.host.eq(component, &Value::int(i))? {
                    terms = Some(values);
                    break;
                }
            }
            let Some(terms) = terms else {
                result.push(Value::Expr(ctx.core.zero()));
                continue;
            };
            let op = &super::poly_new::POLY_NEW;
            let args = crate::bind::bind(
                op,
                vec![Value::Str("Poly".into()), Value::Dict(terms.clone())],
                vec![("gens", a.value(1)), ("domain", a.value(2))],
            )?;
            let p = (op.kernel)(ctx, &args)?;
            let op = &super::methods_extra::AS_EXPR;
            let args = crate::bind::bind(op, vec![p], Vec::<(String, Value)>::new())?;
            result.push((op.kernel)(ctx, &args)?);
        }
        Ok(Value::List(result))
    },
);

pub static SPOLY: Op = Op::function(
    "sdm_spoly",
    "sympy.polys.distributedmodules.sdm_spoly",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        pos("O", Ty::Any),
        pos("K", Ty::Any),
        opt("phantom", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |ctx, a| {
        let o = order_of(ctx, &a.value(2))?;
        let k = dom(ctx, &a.value(3))?;
        let f = sdm(ctx, &a.value(0), &k)?;
        let g = sdm(ctx, &a.value(1), &k)?;
        if f.is_empty() || g.is_empty() || f[0].0[0] != g[0].0[0] {
            return Ok(Value::List(vec![]));
        }
        let ph = a.value(4);
        let ph = if ph.is_none() {
            None
        } else {
            Some((
                sdm(ctx, &item(ctx, &ph, 0)?, &k)?,
                sdm(ctx, &item(ctx, &ph, 1)?, &k)?,
            ))
        };
        let (h, hp) = dm::sdm_spoly(&f, &g, &o, &k, ph.as_ref().map(|(f, g)| (&f[..], &g[..])))
            .map_err(perr)?;
        Ok(match hp {
            Some(p) => Value::Tuple(vec![out(h, &k), out(p, &k)]),
            None => out(h, &k),
        })
    },
);

fn monomial_powers(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    c.host.item_object(
        c,
        v,
        &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::int(1),
            stop: Value::None,
            step: Value::None,
            original: None,
        })),
    )
}
fn raw_power_pair(c: &Ctx<'_>, x: Value, y: Value, lcm: bool) -> Result<Value> {
    if lcm {
        Ok(if c.host.compare(">", &y, &x)? { y } else { x })
    } else {
        crate::raw_ops::binary(c, crate::Arith::Add, &x, &y)
    }
}
fn raw_monomial_pair(c: &Ctx<'_>, a: &crate::Args, lcm: bool) -> Result<Value> {
    let first = a.value(0);
    let second = a.value(1);
    // Slicing an exact builtin snapshots its fields. A multiplication's X
    // stays lazy unless it is an exact tuple: a list iterator may observe
    // mutation by a coefficient's arithmetic callback.
    if let Some(first_items) = c.host.exact_unpack_items(&first)? {
        let component = first_items.first().cloned().ok_or_else(|| {
            Error::Index(format!("{} index out of range", c.host.type_name(&first)))
        })?;
        let second_items = if lcm {
            c.host.exact_unpack_items(&second)?
        } else {
            c.host.exact_tuple_items(&second)?
        };
        if let Some(second_items) = second_items {
            let mut out = vec![component];
            let (left, right) = if lcm {
                (
                    &first_items[1..],
                    &second_items[second_items.len().min(1)..],
                )
            } else {
                (&second_items[..], &first_items[1..])
            };
            for (x, y) in left.iter().zip(right) {
                out.push(raw_power_pair(c, x.clone(), y.clone(), lcm)?);
            }
            return Ok(Value::Tuple(out));
        }
    }
    let component = c.host.item_object(c, &first, &Value::int(0))?;
    let powers = monomial_powers(c, &first)?;
    let (left, right) = if lcm {
        (powers, monomial_powers(c, &second)?)
    } else {
        (second, powers)
    };
    let left = c.host.iterator(&left)?;
    let right = c.host.iterator(&right)?;
    let mut out = vec![component];
    while let Some(x) = c.host.next_item(&left)? {
        let Some(y) = c.host.next_item(&right)? else {
            break;
        };
        out.push(raw_power_pair(c, x, y, lcm)?);
    }
    Ok(Value::Tuple(out))
}
pub static SDM_MONOMIAL_MUL: Op = Op::function(
    "sdm_monomial_mul",
    "sympy.polys.distributedmodules.sdm_monomial_mul",
    &[pos("M", Ty::Any), pos("X", Ty::Any)],
    Ty::Any,
    |c, a| raw_monomial_pair(c, a, false),
)
.borrow_objects();
pub static SDM_MONOMIAL_LCM: Op = Op::function(
    "sdm_monomial_lcm",
    "sympy.polys.distributedmodules.sdm_monomial_lcm",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    |c, a| raw_monomial_pair(c, a, true),
)
.borrow_objects();
crate::register_ops! {SDM_MONOMIAL_MUL,SDM_MONOMIAL_LCM,}
