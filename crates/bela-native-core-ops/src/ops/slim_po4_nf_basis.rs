//! Integral-basis validation, numerical work, and ordinary-object publication.
use super::{slim_po4_nf_modules as modules, slim_po4_source_types as source};
use crate::object::attr;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::polys::nf_algint_support9::none;
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    domain::Dom,
    numberfields::{basis, modules::Module},
};
use bela_polytools::prelude::PolyApiFactorizationContext as _;
fn round_two(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = a.value(0);
    let field = (match &(&input) {
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_polys::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    }) || c.host.domain_object(&input)?.is_some();
    let polynomial = if field {
        attr::call(
            c,
            &attr::get(c, &input, "ext")?,
            "minpoly_of_element",
            vec![],
        )?
    } else {
        input.clone()
    };
    let polynomial = super::slim_po4_poly_input::public_value(c, polynomial)?;
    let domain = super::slim_po4_matrix_input::domain(c, &attr::get(c, &polynomial, "domain")?)?;
    let invalid = if !c.host.exports_containers() {
        let (poly, _) = c
            .poly_of(&polynomial)?
            .ok_or_else(|| Error::Type("expected polynomial".into()))?;
        poly.gens.len() != 1
            || !c.core.poly_is_irreducible(&poly)?
            || !matches!(domain, Dom::ZZ | Dom::QQ)
    } else {
        !c.host
            .truthy(&attr::get(c, &polynomial, "is_univariate")?)?
            || !c
                .host
                .truthy(&attr::get(c, &polynomial, "is_irreducible")?)?
            || !matches!(domain, Dom::ZZ | Dom::QQ)
    };
    if invalid {
        return Err(Error::InvalidArgument(
            "Round 2 requires an irreducible univariate polynomial over ZZ or QQ.".into(),
        )
        .into());
    }
    let (coefficients, _) = basis::monic_over_integers(&modules::rationals(c, &polynomial)?)
        .map_err(|e| modules::error(c, e))?;
    let poly_object = if field {
        attr::call(c, &polynomial, "set_domain", vec![Value::Domain(Dom::ZZ)])?
    } else {
        let generator = attr::get(c, &polynomial, "gen")?;
        let domain = c.host.own_domain(Dom::ZZ)?;
        let class = if c.host.exports_containers() {
            Some(super::slim_po4_source_types::global_value(
                c,
                "sympy",
                "Poly",
                Value::Class("Poly".into()),
            )?)
        } else {
            None
        };
        let coefficients = Value::List(
            coefficients
                .iter()
                .cloned()
                .map(|n| Value::Int(n.into()))
                .collect(),
        );
        let list = source::view_class(c, "list")?;
        let coefficients =
            super::slim_po4_source_types::construct(c, &list, vec![coefficients], vec![])?;
        let args = vec![coefficients, generator];
        let keywords = vec![("domain".into(), domain)];
        if let Some(class) = class {
            super::slim_po4_source_types::construct(c, &class, args, keywords)?
        } else {
            crate::ops::polys::nf_module9::polynomial(c, args, keywords)?
        }
    };
    let theta = Module::power_basis(coefficients.clone());
    let theta_object = modules::wrap_power(c, &poly_object, field.then_some(&input))?;
    let result = basis::round_two(&theta, &coefficients).map_err(|e| modules::error(c, e))?;
    let zk = modules::wrap_sub(c, result.zk.clone(), &theta_object)?;
    let radicals = a.value(1);
    if let Some((prime, radical)) = result.radical
        && !none(c, &radicals)
        && source::builtin(c, &radicals, "dict")?
    {
        let value = modules::wrap_module(c, radical, &[zk.clone(), theta_object])?;
        if c.host.exports_containers() {
            let dict = source::view_class(c, "dict")?;
            attr::call(
                c,
                &dict,
                "__setitem__",
                vec![radicals, Value::Int(prime.into()), value],
            )?;
        } else {
            crate::object::slot::set_item(c, &radicals, Value::Int(prime.into()), value)?;
        }
    }
    let discriminant = Value::Expr(c.core.integer(result.dk));
    Ok(Value::Tuple(vec![zk, discriminant]))
}
fn nilradical(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Typed source arguments are projected before any public field is read.
    let p = source::integer(c, &a.value(1), "p")?;
    let q = a.value(2);
    let q = if none(c, &q) {
        None
    } else {
        Some(source::integer(c, &q, "q")?)
    };
    let object = a.value(0);
    let module = modules::read(c, &object)?;
    let result =
        basis::nilradical_mod_p(&module, &p, q.as_ref()).map_err(|e| modules::error(c, e))?;
    modules::wrap_sub(c, result, &object)
}
pub static ROUND_TWO: Op = Op::function(
    "round_two",
    "sympy.polys.numberfields.basis.round_two",
    &[pos("T", Ty::Any), opt("radicals", Ty::Any, Lit::None)],
    Ty::Any,
    round_two,
)
.borrow_objects();
pub static NILRADICAL: Op = Op::function(
    "nilradical_mod_p",
    "sympy.polys.numberfields.basis.nilradical_mod_p",
    &[
        pos("H", Ty::Any),
        pos("p", Ty::Any),
        opt("q", Ty::Any, Lit::None),
    ],
    Ty::Any,
    nilradical,
)
.borrow_objects()
.source_documentation(super::slim_po4_docs::NILRADICAL);
crate::register_ops!(ROUND_TWO, NILRADICAL);
