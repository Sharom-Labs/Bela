//! Source algebraic/cyclotomic field convenience wrappers.
//! Scaffolded with `just new-op --class sympy.polys.domains.domain.Domain`.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::NumberfieldsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
const MODULE: &str = "sympy.polys.domains.domain";
pub static DOMAIN_ALG_FIELD_FROM_POLY: Op = Op::method(
    "Domain.alg_field_from_poly",
    "sympy.polys.domains.domain.Domain.alg_field_from_poly",
    "Domain",
    &[
        pos("self", Ty::Any),
        pos("poly", Ty::Any),
        opt("alias", Ty::Any, Lit::None),
        opt("root_index", Ty::Any, Lit::Int(-1)),
    ],
    Ty::Any,
    algebraic,
)
.borrow_objects();
pub static DOMAIN_CYCLOTOMIC_FIELD: Op = Op::method(
    "Domain.cyclotomic_field",
    "sympy.polys.domains.domain.Domain.cyclotomic_field",
    "Domain",
    &[
        pos("self", Ty::Any),
        pos("n", Ty::Any),
        opt("ss", Ty::Any, Lit::Bool(false)),
        opt("alias", Ty::Any, Lit::Str("zeta")),
        opt("gen", Ty::Any, Lit::None),
        opt("root_index", Ty::Any, Lit::Int(-1)),
    ],
    Ty::Any,
    cyclotomic,
)
.borrow_objects();
fn algebraic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = base::global_value(
        c,
        "sympy.polys.rootoftools",
        "CRootOf",
        Value::Builtin("CRootOf"),
    )?;
    let root = if matches!(constructor, Value::Builtin("CRootOf")) {
        let op = &super::rootof_class::CROOTOF_NEW;
        op.run(
            c,
            &crate::bind(
                op,
                vec![Value::Class("ComplexRootOf".into()), a.value(1), a.value(3)],
                Vec::<(String, Value)>::new(),
            )?,
        )?
    } else {
        base::construct(c, &constructor, vec![a.value(1), a.value(3)], vec![])?
    };
    let constructor = base::global_value(
        c,
        MODULE,
        "AlgebraicNumber",
        Value::ClassIdentity(super::nf_algebraic_number9::CLASS.identity()),
    )?;
    let alpha = base::construct(
        c,
        &constructor,
        vec![root],
        vec![("alias".into(), a.value(2))],
    )?;
    attr::call_kw(
        c,
        &a.value(0),
        "algebraic_field",
        vec![alpha],
        vec![("alias".into(), a.value(2))],
    )
}
fn cyclotomic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // The source imports cyclotomic_poly before truth-testing ss.
    let polynomial = base::global_value(
        c,
        "sympy.polys.specialpolys",
        "cyclotomic_poly",
        Value::Builtin("cyclotomic_poly"),
    )?;
    let mut alias = a.value(3);
    if c.truthy(&a.value(2))? {
        let string = base::global_value(c, MODULE, "str", Value::Builtin("str"))?;
        let suffix = if matches!(string, Value::Builtin("str")) {
            Value::str(&c.host.to_str(&a.value(1))?)
        } else {
            base::construct(c, &string, vec![a.value(1)], vec![])?
        };
        alias = if let Some(result) = slot::inplace(c, "+", &alias, &suffix)? {
            result
        } else if let Some(result) = c.host.inplace_operator("+", &alias, &suffix)? {
            result
        } else {
            crate::raw_ops::binary(c, crate::Arith::Add, &alias, &suffix)?
        };
    }
    let method = attr::get(c, &a.value(0), "alg_field_from_poly")?;
    let poly = if matches!(polynomial, Value::Builtin("cyclotomic_poly")) {
        let op = &super::special::CYCLOTOMIC_POLY;
        op.run(
            c,
            &crate::bind(
                op,
                vec![a.value(1), a.value(4)],
                Vec::<(String, Value)>::new(),
            )?,
        )?
    } else {
        base::construct(c, &polynomial, vec![a.value(1), a.value(4)], vec![])?
    };
    base::construct(
        c,
        &method,
        vec![poly],
        vec![("alias".into(), alias), ("root_index".into(), a.value(5))],
    )
}
crate::register_ops! { DOMAIN_ALG_FIELD_FROM_POLY, DOMAIN_CYCLOTOMIC_FIELD, }

/// The standalone equivalent of the adapter's algnum_of data conversion.
/// Read ordinary attributes and reuse the core constructor; no root solving.
pub fn field_from_number(c: &Ctx<'_>, number: &Value, alias: &Value) -> Result<Value> {
    use crate::object::iter;
    use bela_polytools::numberfields::AlgBase;
    let root = c.basic(&attr::get(c, number, "root")?)?;
    let minpoly = attr::get(c, number, "minpoly")?;
    let coefficients = attr::call(c, &minpoly, "all_coeffs", vec![])?;
    let coefficients = iter::items(c, &coefficients)?
        .iter()
        .map(|v| {
            c.basic(v)?
                .as_number()
                .and_then(|n| n.to_big_rational())
                .ok_or_else(|| {
                    bela_core::Error::Type(
                        "rational minimal polynomial coefficient expected".into(),
                    )
                    .into()
                })
        })
        .collect::<Result<Vec<_>>>()?;
    let rep = attr::get(c, number, "rep")?;
    let rep = attr::call(c, &rep, "to_sympy_list", vec![])?;
    let rep = iter::items(c, &rep)?
        .iter()
        .map(|v| c.basic(v))
        .collect::<Result<Vec<_>>>()?;
    let alias = if alias.is_none() {
        attr::get(c, number, "alias")?
    } else {
        alias.clone()
    };
    let alias = if alias.is_none() {
        None
    } else if let Some(s) = c.string_value(&alias) {
        Some(c.core.symbol(&s))
    } else {
        Some(c.basic(&alias)?)
    };
    let number_data = c
        .core
        .algnum_new(AlgBase::Pair(coefficients, root), Some(rep), alias)?;
    let original = c.basic(number)?;
    let field = c
        .core
        .algnum_field_orig(&number_data, std::slice::from_ref(&original));
    Ok(Value::Domain(bela_polys::domain::Dom::Alg(
        c.core.alg_field_with_generator(&field, &original),
    )))
}
