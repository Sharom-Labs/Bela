//! Special polynomial fixtures and Fateman GCD benchmarks, shared by C and Python.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::{Arc, OnceLock};

use bela_core::Error;
use bela_polys::{
    domain::Dom,
    rings::{PolyRing, SPoly, TermMap},
    specialpolys as sp,
};
use bela_polytools::bridge::expr_gen;
use bela_polytools::poly::Poly;

use super::dense::IntoVal;
use crate::{
    bind::Args,
    context::Ctx,
    error::{NativeError, Result},
    op::{Op, Ty, pos},
    value::Value,
};

type Generator = fn(&Arc<PolyRing>) -> (SPoly, SPoly, SPoly);

// Fixed fixture literals, not mathematical parents or source instances. Keep
// only their integer term maps: each invocation still creates fresh rings and
// elements, including fresh expression generators in the current context.
static F_TERMS: [OnceLock<TermMap>; 7] = [const { OnceLock::new() }; 7];
static W_TERMS: [OnceLock<TermMap>; 2] = [const { OnceLock::new() }; 2];

// A private literal-selection packet, not a new public operation or a cache
// of elements/parents. The host only copies the selected immutable integer
// entries into the already chosen source parent's fresh dictionary record.
pub static INTEGER_LITERAL: crate::payload::CapabilitySpec = crate::payload::CapabilitySpec {
    key: "polys.special.integer_literal",
    native: |_, _, _| Ok(crate::payload::Attempt::Declined),
};
pub fn integer_literal(token: &Value) -> Option<&'static TermMap> {
    use num_traits::ToPrimitive;
    let Value::Int(index) = token else {
        return None;
    };
    let index = index.to_big().to_usize()?;
    if index < F_TERMS.len() {
        F_TERMS[index].get()
    } else {
        W_TERMS.get(index - F_TERMS.len())?.get()
    }
}

fn fixtures<const N: usize>(
    ctx: &Ctx<'_>,
    data: &[(&str, &str); N],
    templates: &[OnceLock<TermMap>; N],
) -> Result<Value> {
    Ok(Value::Tuple(
        data.iter()
            .zip(templates)
            .enumerate()
            .map(|(index, ((letters, source), template))| {
                let gens = letters
                    .chars()
                    .map(|c| expr_gen(&ctx.core.symbol(&c.to_string())))
                    .collect();
                let ring = PolyRing::new(gens, Dom::ZZ);
                let terms = template.get_or_init(|| sp::parse(&ring, letters, source).terms);
                if ctx.host.exports_containers() {
                    // Publication already requires a fresh logical parent per
                    // fixture. Do it here so a handled literal needs no owned
                    // transient SPoly/Element or cloned integer term tree.
                    let parent =
                        crate::ops::slim_po3_publish::definition_parent(ctx, &ring, false)?;
                    let token = Value::int(
                        (index + if N == F_TERMS.len() { 0 } else { F_TERMS.len() }) as i64,
                    );
                    if let Some(result) = ctx
                        .host
                        .owner_service(&INTEGER_LITERAL, &[parent.clone(), token])
                    {
                        let result = result?;
                        if !matches!(result, Value::None) {
                            return Ok(result);
                        }
                    }
                    // A replaced dtype, initializer, descriptor or class keeps
                    // the ordinary source builder on this same actual parent.
                    let coefficient = bela_polys::domain::Coef::Poly(Arc::new(SPoly {
                        ring,
                        terms: terms.clone(),
                    }));
                    return crate::object::attr::call(
                        ctx,
                        &parent,
                        "dtype",
                        vec![crate::elements::publication::polynomial_entries(
                            &coefficient,
                        )?],
                    );
                }
                Ok(Value::element(
                    &Dom::Poly(ring.clone()),
                    bela_polys::domain::Coef::Poly(Arc::new(SPoly {
                        ring,
                        terms: terms.clone(),
                    })),
                ))
            })
            .collect::<Result<Vec<_>>>()?,
    ))
}

pub static F_POLYS: Op = Op::function(
    "f_polys",
    "sympy.polys.specialpolys.f_polys",
    &[],
    Ty::Any,
    |ctx, _| fixtures(ctx, &sp::F_POLYS, &F_TERMS),
);
pub static W_POLYS: Op = Op::function(
    "w_polys",
    "sympy.polys.specialpolys.w_polys",
    &[],
    Ty::Any,
    |ctx, _| fixtures(ctx, &sp::W_POLYS, &W_TERMS),
);

fn build(ctx: &Ctx<'_>, a: &Args, generator: Generator, first: bool, dense: bool) -> Result<Value> {
    let n = ctx.index(&a.value(0), "n").map_err(|err| match err {
        NativeError::Core(Error::Type(message)) => NativeError::Core(Error::Type(
            message
                .strip_prefix("argument 'n': ")
                .unwrap_or(&message)
                .to_owned(),
        )),
        err => err,
    })?;
    let dom = if dense {
        super::domains::dom(ctx, &a.value(1))?
    } else {
        Dom::ZZ
    };
    // SymPy's dense algorithms fail on a coefficient where they expect a
    // list at these levels. Its Poly constructors instead index Y[0]/Y[1].
    if n < 0 || (dense && n == 0) || (first && n == 0) {
        let zero = Value::element(&dom, dom.zero());
        let dtype = match &zero {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let e = crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                crate::elements::type_repr(&e)
            }
            _ => ctx.host.type_repr(&zero),
        };
        let dtype = dtype
            .trim_end_matches("'>")
            .rsplit('.')
            .next()
            .unwrap_or("object");
        let dtype = dtype.strip_prefix("<class '").unwrap_or(dtype);
        return Err(NativeError::Core(if !dense {
            Error::Index("list index out of range".into())
        } else if n < 0 {
            Error::Type(format!("object of type '{dtype}' has no len()"))
        } else if first && dom == Dom::ZZ {
            Error::Type("unsupported operand type(s) for +=: 'int' and 'list'".into())
        } else if first {
            Error::Type(format!(
                "can't multiply sequence by non-int of type '{dtype}'"
            ))
        } else {
            Error::Type(format!("'{dtype}' object is not iterable"))
        }));
    }
    let syms: Vec<_> = (0..=n)
        .map(|i| ctx.core.symbol(&format!("y_{i}")))
        .collect();
    let ring = PolyRing::new(syms.iter().map(expr_gen).collect(), dom.clone());
    let (f, g, h) = generator(&ring);
    Ok(Value::Tuple(
        [f, g, h]
            .into_iter()
            .map(|p| {
                let rep = p.to_dense();
                if dense {
                    rep.val(ctx, Some(&dom))
                } else {
                    Ok(Value::poly(
                        Poly {
                            rep,
                            gens: syms.clone(),
                            dom: dom.clone(),
                        },
                        false,
                    ))
                }
            })
            .collect::<Result<_>>()?,
    ))
}

macro_rules! benchmark {
    ($poly:ident, $dense:ident, $name:literal, $dname:literal, $generator:path, $first:literal) => {
        pub static $poly: Op = Op::function(
            $name,
            concat!("sympy.polys.specialpolys.", $name),
            &[pos("n", Ty::Any)],
            Ty::Any,
            |ctx, a| build(ctx, a, $generator, $first, false),
        );
        pub static $dense: Op = Op::function(
            $dname,
            concat!("sympy.polys.specialpolys.", $dname),
            &[pos("n", Ty::Any), pos("K", Ty::Any)],
            Ty::Any,
            |ctx, a| build(ctx, a, $generator, $first, true),
        );
    };
}
benchmark!(
    FATEMAN_POLY_F_1,
    DMP_FATEMAN_POLY_F_1,
    "fateman_poly_F_1",
    "dmp_fateman_poly_F_1",
    sp::fateman_f1,
    true
);
benchmark!(
    FATEMAN_POLY_F_2,
    DMP_FATEMAN_POLY_F_2,
    "fateman_poly_F_2",
    "dmp_fateman_poly_F_2",
    sp::fateman_f2,
    false
);
benchmark!(
    FATEMAN_POLY_F_3,
    DMP_FATEMAN_POLY_F_3,
    "fateman_poly_F_3",
    "dmp_fateman_poly_F_3",
    sp::fateman_f3,
    false
);
