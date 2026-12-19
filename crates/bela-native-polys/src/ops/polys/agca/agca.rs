//! AGCA module values shared by the C and Python adapters.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use num_traits::ToPrimitive;
use bela_core::Error;
use bela_polys::{
    agca::{
        AgcaRing, ModKind, Module, Vector,
        module::{FreeKind, SubKind},
    },
    domain::{Coef, Dom},
};

use crate::{
    bind::Args,
    context::Ctx,
    error::Result,
    op::{Op, Ty, pos},
    value::{IdealValue, Value},
};

/// Python's concrete module class, both short name and source path.
pub fn module_type(module: &Module) -> (&'static str, &'static str) {
    macro_rules! class {
        ($name:literal) => {
            ($name, concat!("sympy.polys.agca.modules.", $name))
        };
    }
    match &module.kind {
        ModKind::Free(FreeKind::Plain) => class!("FreeModule"),
        ModKind::Free(FreeKind::PolyRing) => class!("FreeModulePolyRing"),
        ModKind::Free(FreeKind::QuotientRing { .. }) => class!("FreeModuleQuotientRing"),
        ModKind::Sub(s) => match &s.kind {
            SubKind::PolyRing { .. } => class!("SubModulePolyRing"),
            SubKind::QuotientRing { .. } => class!("SubModuleQuotientRing"),
            SubKind::SubQuotient { .. } => class!("SubQuotientModule"),
        },
        ModKind::Quotient { .. } => class!("QuotientModule"),
    }
}

/// A module's canonical representation, without Python ring or element
/// objects. Local rings print their DMF data, not the fraction expression.
pub fn module_repr(module: &Module) -> Result<String> {
    Ok(match &module.kind {
        ModKind::Free(FreeKind::QuotientRing { .. }) => {
            format!("({})**{}", module.ring.name(), module.rank)
        }
        ModKind::Free(_) => format!("{}**{}", module.ring.name(), module.rank),
        ModKind::Sub(s) => {
            let generators = s
                .gens
                .iter()
                .map(|v| element_repr(&s.container, v))
                .collect::<Result<Vec<_>>>()?;
            format!("<{}>", generators.join(", "))
        }
        ModKind::Quotient { base, killed } => {
            format!("{}/{}", module_repr(base)?, module_repr(killed)?)
        }
    })
}

fn expression(c: &Coef, domain: &Dom) -> String {
    bela_core::display::to_str(&bela_core::Context::global().domain_to_sympy(c, domain))
}

fn coefficient_repr(c: &Coef, domain: &Dom) -> Result<String> {
    Ok(match (domain.agca(), c) {
        (Some(AgcaRing::Local(r) | AgcaRing::Frac(r)), Coef::Frac(f)) => {
            crate::dense_fraction_format::dense_fraction_text(
                &f.numer.to_dense(),
                &f.denom.to_dense(),
                &r.dom,
            )?
        }
        (Some(AgcaRing::Quot(q)), _) => {
            let generators = q
                .ideal
                .gens()
                .iter()
                .map(|g| expression(&g[0], &q.ideal.ring))
                .collect::<Vec<_>>();
            format!(
                "{} + <{}>",
                expression(AgcaRing::quot_data(c), &q.base),
                generators.join(",")
            )
        }
        _ => expression(c, domain),
    })
}

pub fn element_repr(module: &Module, vector: &Vector) -> Result<String> {
    if module.is_quotient_like() {
        return Ok(format!(
            "{} + {}",
            element_repr(module.data_module().expect("a quotient"), vector)?,
            module_repr(module.killed_module().expect("a quotient"))?,
        ));
    }
    let parts = vector
        .iter()
        .map(|c| coefficient_repr(c, &module.ring))
        .collect::<Result<Vec<_>>>()?;
    Ok(format!("[{}]", parts.join(", ")))
}

fn domain_object(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Dom>> {
    match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let domain = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(Some(domain.clone()))
        }
        _ => ctx.host.domain_object(value),
    }
}

pub type FreeModuleFn = fn(&Dom, usize) -> Result<Arc<Module>>;
#[derive(Clone, Copy)]
pub struct FreeModulePlan {
    pub compute: FreeModuleFn,
}

fn free_module_data(ring: &Dom, rank: usize, quotient: bool) -> Result<Arc<Module>> {
    if quotient {
        Module::free_quotient_ring(ring, rank)
    } else {
        Module::free_poly_ring(ring, rank)
    }
    .map_err(super::dense::perr)
}

fn free_module(ctx: &Ctx<'_>, a: &Args, quotient: bool) -> Result<Value> {
    let receiver = a.value(0);
    let Some(ring) = domain_object(ctx, &receiver)? else {
        let kind = if quotient { "quotient" } else { "polynomial" };
        return Err(Error::NotImplemented(format!(
            "This implementation only works over {kind} rings, got {}",
            ctx.host.to_str(&receiver)?
        ))
        .into());
    };
    // Preserve the previous binding's full usize range and __index__
    // protocol. Non-index and negative ranks remain compatibility debt:
    // SymPy stores them as metadata, not as vector dimensions.
    let rank_value = ctx.host.index_integer(&a.value(1))?;
    let rank = rank_value.to_big().to_usize().ok_or_else(|| {
        Error::Overflow(
            if rank_value.is_negative() {
                "can't convert negative int to unsigned"
            } else {
                "Python int too large to convert to C unsigned long"
            }
            .into(),
        )
    })?;
    Ok(Value::AgcaModule(free_module_data(&ring, rank, quotient)?))
}

macro_rules! constructor {
    ($stat:ident, $class:literal, $home:literal, $quotient:expr) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".free_module"),
            concat!("sympy.polys.domains.", $home, ".", $class, ".free_module"),
            $class,
            &[pos("self", Ty::Any), pos("rank", Ty::Any)],
            Ty::Any,
            |ctx, a| free_module(ctx, a, $quotient),
        )
        .fast(crate::Fast::Owner(&crate::op::OwnerFastPlan::new(
            concat!($class, ".free_module"),
            "domain-and-index",
            &FreeModulePlan {
                compute: |ring, rank| free_module_data(ring, rank, $quotient),
            },
        )));
    };
}

constructor!(
    POLY_FREE_MODULE,
    "PolynomialRingBase",
    "old_polynomialring",
    false
);
constructor!(QUOT_FREE_MODULE, "QuotientRing", "quotientring", true);

/// Read a native module or a host module without reconstructing its ring,
/// generators or Groebner caches.
pub fn module_of(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Arc<Module>>> {
    match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let module = crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(Some(module.clone()))
        }
        _ => ctx.host.agca_module(value),
    }
}

/// The ideal's generators in their declared order (not a Groebner basis).
pub fn ideal_repr(ideal: &Module) -> Result<String> {
    ideal_repr_in(ideal, &ideal.ring)
}

fn ideal_repr_in(ideal: &Module, ring: &Dom) -> Result<String> {
    for row in ideal.gens() {
        unpack_length(row.len())?;
    }
    let generators = ideal
        .gens()
        .iter()
        .map(|v| expression(&v[0], ring))
        .collect::<Vec<_>>();
    Ok(format!("<{}>", generators.join(",")))
}

pub fn ideal_value_repr(ideal: &IdealValue) -> Result<String> {
    ideal_repr_in(&ideal.m, &ideal.ring)
}

pub fn ideal_of(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Arc<IdealValue>>> {
    match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let ideal = crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(Some(ideal.clone()))
        }
        _ if !ctx.host.exports_containers()
            && crate::object::instance::of(value)
                .map(|state| crate::object::instance::spec(&state))
                .transpose()?
                .is_some_and(|spec| {
                    crate::object::class::mro(spec)
                        .any(|base| base.key == "sympy.polys.agca.ideals.Ideal")
                }) =>
        {
            let ring = crate::object::attr::get(ctx, value, "ring")?;
            let module = crate::object::attr::get(ctx, value, "_module")?;
            let ring = super::domains::dom(ctx, &ring)?;
            let m =
                module_of(ctx, &module)?.ok_or_else(|| Error::Type("expected a module".into()))?;
            Ok(Some(Arc::new(IdealValue { ring, m })))
        }
        _ => ctx.host.agca_ideal(value),
    }
}

fn make_ideal(ctx: &Ctx<'_>, receiver: &Value, generators: Vec<Value>) -> Result<Value> {
    // Ring.ideal imports the constructor before evaluating its arguments.
    let cls = crate::object::base::global_value(
        ctx,
        "sympy.polys.agca.ideals",
        "ModuleImplementedIdeal",
        Value::ClassIdentity(super::agca_ideal_impl13::CLASS.identity()),
    )?;
    if ctx.host.overrides(receiver, "free_module") {
        let free = ctx
            .host
            .call_method(receiver, "free_module", vec![Value::int(1)], vec![])?;
        let rows = generators
            .into_iter()
            .map(|g| Value::List(vec![g]))
            .collect();
        let module = ctx.host.call_method(&free, "submodule", rows, vec![])?;
        return crate::object::base::construct(ctx, &cls, vec![receiver.clone(), module], vec![]);
    }
    let ring = domain_object(ctx, receiver)?.ok_or_else(|| {
        Error::Attribute(format!(
            "'{}' object has no attribute 'free_module'",
            ctx.host.type_name(receiver)
        ))
    })?;
    if ring.agca().is_none() {
        return Err(Error::NotImplemented(String::new()).into());
    }
    // The free-module check must precede conversion of the generators:
    // rings over a non-field fail even if a generator is not convertible.
    let free = Module::free_module(&ring, 1).map_err(super::dense::perr)?;
    let rows = generators
        .iter()
        .map(|g| match super::dense::coef_in(ctx, g, &ring) {
            Ok(c) => Ok(vec![c]),
            Err(e) if crate::exception_class(&e) == Some("CoercionFailed") => {
                Err(crate::elements::coercion_failed(format!(
                    "Cannot convert {} to type {}",
                    ctx.host.to_str(g)?,
                    ring.name()
                )))
            }
            Err(e) => Err(e),
        })
        .collect::<Result<Vec<_>>>()?;
    let module = free.submodule(rows, None).map_err(super::dense::perr)?;
    crate::object::base::construct(
        ctx,
        &cls,
        vec![receiver.clone(), Value::AgcaModule(module)],
        vec![],
    )
}

pub static IDEAL: Op = Op::method(
    "Ring.ideal",
    "sympy.polys.domains.ring.Ring.ideal",
    "Ring",
    &[pos("self", Ty::Any), crate::op::varargs("gens", Ty::Any)],
    Ty::Any,
    |ctx, a| make_ideal(ctx, &a.value(0), a.varargs.clone()),
);

/// Build the domain without Python ownership or name construction.
pub fn quotient_ring_of(base: &Dom, module: Arc<Module>) -> Result<Dom> {
    let ideal = IdealValue {
        ring: module.ring.clone(),
        m: module,
    };
    quotient_ring_of_ideal(base, &ideal)
}

pub fn quotient_ring_of_ideal(base: &Dom, ideal: &IdealValue) -> Result<Dom> {
    if ideal.ring != *base {
        return Err(Error::InvalidArgument(format!(
            "Ideal must belong to {}, got {}",
            base.name(),
            ideal_value_repr(ideal)?
        ))
        .into());
    }
    if !matches!(base.agca(), Some(AgcaRing::Global(_) | AgcaRing::Local(_))) {
        return Err(
            Error::NotImplemented("quotients of quotient rings or fraction fields".into()).into(),
        );
    }
    let name = format!("{}/{}", base.name(), ideal_value_repr(ideal)?);
    Ok(Dom::Agca(Arc::new(AgcaRing::Quot(
        bela_polys::agca::QuotRing {
            base: base.clone(),
            ideal: ideal.m.clone(),
            name,
        },
    ))))
}

pub static QUOTIENT_RING: Op = Op::method(
    "Ring.quotient_ring",
    "sympy.polys.domains.ring.Ring.quotient_ring",
    "Ring",
    &[pos("self", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let receiver = a.value(0);
        let value = a.value(1);
        let ideal = if let Some(ideal) = ideal_of(ctx, &value)? {
            ideal
        } else {
            let iterator = ctx.host.iterator(&value).map_err(|error| {
                let name = ctx.host.type_name(&value);
                if error.to_string() == format!("'{name}' object is not iterable") {
                    Error::Type(format!(
                        "sympy.polys.domains.ring.Ring.ideal() argument after * must be an iterable, not {name}"
                    )).into()
                } else { error }
            })?;
            let mut generators = Vec::new();
            while let Some(g) = ctx.host.next_item(&iterator)? {
                generators.push(g);
            }
            let ideal = if ctx.host.overrides(&receiver, "ideal") {
                ctx.host
                    .call_method(&receiver, "ideal", generators, vec![])?
            } else {
                if domain_object(ctx, &receiver)?.is_none() {
                    return Err(Error::Attribute(format!(
                        "'{}' object has no attribute 'ideal'",
                        ctx.host.type_name(&receiver)
                    ))
                    .into());
                }
                make_ideal(ctx, &receiver, generators)?
            };
            ideal_of(ctx, &ideal)?.ok_or_else(|| Error::Type("expected an ideal".into()))?
        };
        let ring = match domain_object(ctx, &receiver)? {
            Some(ring) => ring,
            None => {
                return Err(Error::InvalidArgument(format!(
                    "Ideal must belong to {}, got {}",
                    ctx.host.to_str(&receiver)?,
                    ideal_value_repr(&ideal)?
                ))
                .into());
            }
        };
        Ok(Value::Domain(quotient_ring_of_ideal(&ring, &ideal)?))
    },
);

macro_rules! ideal_method {
    ($stat:ident, $name:literal, $result:expr, $kernel:expr) => {
        pub static $stat: Op = Op::method(
            concat!("ModuleImplementedIdeal.", $name),
            concat!("sympy.polys.agca.ideals.ModuleImplementedIdeal.", $name),
            "ModuleImplementedIdeal",
            &[pos("self", Ty::Any)],
            $result,
            $kernel,
        )
        .borrow_objects();
    };
}

fn unpack_length(length: usize) -> Result<()> {
    if length == 1 {
        return Ok(());
    }
    Err(Error::InvalidArgument(
        if length == 0 {
            "not enough values to unpack (expected 1, got 0)"
        } else {
            "too many values to unpack (expected 1)"
        }
        .into(),
    )
    .into())
}

ideal_method!(IDEAL_REPR, "__repr__", Ty::Str, |ctx, a| {
    let value = a.value(0);
    if ctx.host.native_attributes(&value, &["_module"])
        && let Some(ideal) = ideal_of(ctx, &value)?
        && ctx
            .host
            .native_attributes(&Value::AgcaModule(ideal.m.clone()), &["gens"])
        && (ideal.m.gens().is_empty()
            || (ctx.host.native_attributes(&value, &["ring"])
                && !ctx
                    .host
                    .overrides(&Value::Domain(ideal.ring.clone()), "to_sympy")))
    {
        return Ok(Value::str(&ideal_value_repr(&ideal)?));
    }
    let module = ctx.host.get_attr(&value, "_module")?;
    let gens = ctx.host.get_attr(&module, "gens")?;
    let iterator = ctx.host.iterator(&gens)?;
    let mut expressions = Vec::new();
    while let Some(row) = ctx.host.next_item(&iterator)? {
        let items = ctx.host.iterator(&row).map_err(|error| {
            let name = ctx.host.type_name(&row);
            if error.to_string() == format!("'{name}' object is not iterable") {
                Error::Type(format!("cannot unpack non-iterable {name} object")).into()
            } else {
                error
            }
        })?;
        let Some(elem) = ctx.host.next_item(&items)? else {
            unpack_length(0)?;
            unreachable!()
        };
        if ctx.host.next_item(&items)?.is_some() {
            unpack_length(2)?;
        }
        let ring = ctx.host.get_attr(&value, "ring")?;
        expressions.push(
            ctx.host
                .call_method(&ring, "to_sympy", vec![elem], vec![])?,
        );
    }
    let mut parts = Vec::new();
    for expression in expressions {
        let text = ctx.host.doprint(
            ctx.core,
            "sympy.printing.str.StrPrinter",
            &[],
            &expression,
            None,
        )?;
        parts.push(ctx.host.to_str(&text)?);
    }
    Ok(Value::str(&format!("<{}>", parts.join(","))))
});

fn ideal_whole(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let method = "is_full_module";
    if ctx.host.native_attributes(&value, &["_module"])
        && let Some(ideal) = ideal_of(ctx, &value)?
        && !ctx
            .host
            .overrides(&Value::AgcaModule(ideal.m.clone()), method)
    {
        return Ok(Value::Bool(
            bela_polys::agca::ideal::is_whole_ring(&ideal.m).map_err(super::dense::perr)?,
        ));
    }
    let module = ctx.host.get_attr(&value, "_module")?;
    ctx.host.call_method_verbatim(&module, method)
}

ideal_method!(IDEAL_IS_WHOLE, "is_whole_ring", Ty::Any, |ctx, a| {
    ideal_whole(ctx, a)
});

/// The canonical module predicate, also used by borrowed adapter calls.
pub fn ideal_zero_data(module: &Arc<Module>) -> Result<bool> {
    module.is_zero().map_err(super::dense::perr)
}

pub static IDEAL_IS_ZERO: Op = Op::method(
    "ModuleImplementedIdeal.is_zero",
    "sympy.polys.agca.ideals.ModuleImplementedIdeal.is_zero",
    "ModuleImplementedIdeal",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let value = a.value(0);
        if ctx.host.native_attributes(&value, &["_module"])
            && let Some(ideal) = ideal_of(ctx, &value)?
            && !ctx
                .host
                .overrides(&Value::AgcaModule(ideal.m.clone()), "is_zero")
        {
            return Ok(Value::Bool(ideal_zero_data(&ideal.m)?));
        }
        let module = ctx.host.get_attr(&value, "_module")?;
        ctx.host.call_method_verbatim(&module, "is_zero")
    },
)
.borrow_objects()
.fast(crate::Fast::AgcaIdealZero);
