//! Source-family factory bodies for the coupled PO3 switch.
//!
//! These are not registered until the Python views and every producer switch
//! together. Immutable carrier factories remain production owners meanwhile.
use crate::object::{attr, base};
use crate::ops::polys::{field_general14, order_object15, ring_general14};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// The module globals and definition-time defaults denote the same objects.
/// Publish the engine's default graph rather than constructing a second set of
/// runtime singletons with equal values but different identities.
pub static ORDER_DEFAULTS: crate::Op = crate::Op::function(
    "_slim_po3_order_defaults",
    "sympy_bela._runtime._slim_po3_order_defaults",
    &[],
    crate::Ty::Any,
    |_, _| {
        Ok(Value::Tuple(
            (0..6).map(order_object15::default_order).collect(),
        ))
    },
);

fn parent(c: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let (module, name, spec) = if field {
        ("sympy.polys.fields", "FracField", &field_general14::CLASS)
    } else {
        ("sympy.polys.rings", "PolyRing", &ring_general14::CLASS)
    };
    // Immutable engine class identities, not runtime class bindings. Every
    // call still resolves the source constructor live. Avoid rehashing the
    // descriptor's qualified key in the shared identity catalog each time.
    static RING: std::sync::OnceLock<crate::class_identity::Class> = std::sync::OnceLock::new();
    static FIELD: std::sync::OnceLock<crate::class_identity::Class> = std::sync::OnceLock::new();
    let identity = if field { &FIELD } else { &RING }.get_or_init(|| spec.identity());
    let constructor = base::global_value(c, module, name, Value::ClassIdentity(identity.clone()))?;
    let order = match a.value(2) {
        // The existing factory signature's native wire default denotes the
        // definition-time lex object, not a later lookup of a mutable global.
        Value::Builtin("lex") => order_object15::default_order(0),
        value => value,
    };
    super::slim_po3_family::factory_construct(
        c,
        &constructor,
        field,
        &[a.value(0), a.value(1), order],
    )
}

/// Whole runtime return expression; the source getter and tuple reflected
/// dispatch remain live. Native callers retain the portable expression below.
pub static FLAT_RESULT: crate::payload::CapabilitySpec = crate::payload::CapabilitySpec {
    key: "polys.po3.flat_result",
    native: |_, _, _| Ok(crate::payload::Attempt::Declined),
};
pub const GENERATOR_FIELD: &str = "gens";

fn flat(c: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let owner = parent(c, a, field)?;
    if let Some(result) = c.host.owner_service(&FLAT_RESULT, &[owner.clone()]) {
        return result;
    }
    let generators = attr::get(c, &owner, "gens")?;
    let prefix = Value::Tuple(vec![owner]);
    // This left operand is a source tuple, never a scalar. Hosted tuple
    // concatenation owns reflected-subclass dispatch; do not recursively
    // classify its parents/elements as candidate numeric operands first.
    if c.host.exports_containers()
        && let Some(value) = c.host.binary_object("+", &prefix, &generators)?
    {
        return Ok(value);
    }
    crate::raw_ops::binary(c, crate::Arith::Add, &prefix, &generators)
}
fn nested(c: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let owner = parent(c, a, field)?;
    let generators = attr::get(c, &owner, "gens")?;
    Ok(Value::Tuple(vec![owner, generators]))
}

fn injected(c: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let owner = parent(c, a, field)?;
    // Capture LOAD_GLOBAL before iterating symbols: iteration can rebind it.
    let pollute = if c.host.exports_containers() {
        Some(base::global_value(
            c,
            if field {
                "sympy.polys.fields"
            } else {
                "sympy.polys.rings"
            },
            "pollute",
            Value::None,
        )?)
    } else {
        None
    };
    let symbols = attr::get(c, &owner, "symbols")?;
    let mut names = Vec::new();
    let iterator = crate::object::iter::of(c, &symbols)?;
    while let Some(symbol) = c.host.next_object(&iterator)? {
        names.push(attr::get(c, &symbol, "name")?);
    }
    let generators = attr::get(c, &owner, "gens")?;
    if let Some(pollute) = pollute {
        // pollute addresses its caller's caller. Supply the source factory's
        // otherwise missing interpreter frame, including for live replacements.
        c.host
            .call_kw_source_frame(&pollute, vec![Value::List(names), generators], vec![])?;
    } else {
        let names = names
            .iter()
            .map(|name| {
                c.string_value(name).ok_or_else(|| {
                    bela_core::Error::Unsupported(
                        "non-string pollute names require a runtime namespace".into(),
                    )
                    .into()
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let iterator = crate::object::iter::of(c, &generators)?;
        let mut values = Vec::new();
        while let Some(generator) = c.host.next_object(&iterator)? {
            values.push(generator);
        }
        c.host.pollute(&names, values)?;
    }
    Ok(owner)
}

pub fn vring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    injected(c, a, false)
}
pub fn vfield(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    injected(c, a, true)
}

pub fn ring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    flat(c, a, false)
}
pub fn xring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    nested(c, a, false)
}
pub fn field(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    flat(c, a, true)
}
pub fn xfield(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    nested(c, a, true)
}

// Descriptor shapes come from the existing shared API. These replacement
// descriptors join the public table only with the complete family switch.
macro_rules! descriptor {
    ($id:ident, $base:path, $body:expr) => {
        pub static $id: crate::Op =
            crate::Op::function($base.name, $base.sympy, $base.params, $base.result, $body)
                .borrow_objects();
    };
}
descriptor!(RING, crate::ops::polys::rings::RING, ring);
descriptor!(XRING, crate::ops::polys::rings::XRING, xring);
descriptor!(VRING, crate::ops::polys::rings::VRING, vring);
descriptor!(FIELD, crate::ops::polys::rings::FIELD, field);
descriptor!(XFIELD, crate::ops::polys::rings::XFIELD, xfield);
descriptor!(VFIELD, crate::ops::polys::rings::VFIELD, vfield);

fn inferred(c: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let old = if field {
        &crate::ops::polys::rings::SFIELD
    } else {
        &crate::ops::polys::rings::SRING
    };
    // Domain inference is the existing engine algorithm, not a second parser.
    let result = old.run(c, a)?;
    // This is an engine-produced pair, not caller-controlled unpacking.
    // Sending it through runtime iteration boxes the nested coefficient list
    // and loses its native List shape before the publication below.
    let pair = match result {
        Value::Tuple(pair) if pair.len() == 2 => pair,
        value => super::slim_po3_monomials::unpack(c, &value, 2)?,
    };
    let (ring, _) = c
        .poly_ring(&pair[0])?
        .ok_or_else(|| bela_core::Error::Type("expected an inferred parent".into()))?;
    let owner = super::slim_po3_publish::definition_parent(c, &ring, field)?;
    let publish = |value: &Value| -> Result<Value> {
        let (_, coefficient) = crate::elements::element_of(c, value)?.ok_or_else(|| {
            bela_core::Error::Type("expected an inferred polynomial or fraction".into())
        })?;
        if !field {
            return super::slim_po3_publish::sparse_coefficient(c, &owner, &coefficient);
        }
        let (numerator, denominator) = match coefficient {
            bela_polys::domain::Coef::Frac(fraction) => (
                bela_polys::domain::Coef::Poly(std::sync::Arc::new(fraction.numer.clone())),
                bela_polys::domain::Coef::Poly(std::sync::Arc::new(fraction.denom.clone())),
            ),
            bela_polys::domain::Coef::BigFrac(fraction) => (
                bela_polys::domain::Coef::BigPoly(std::sync::Arc::new(fraction.numer.clone())),
                bela_polys::domain::Coef::BigPoly(std::sync::Arc::new(fraction.denom.clone())),
            ),
            _ => {
                return Err(bela_core::Error::Type("expected an inferred fraction".into()).into());
            }
        };
        let parent = attr::get(c, &owner, "ring")?;
        let numerator = super::slim_po3_publish::sparse_coefficient(c, &parent, &numerator)?;
        let denominator = super::slim_po3_publish::sparse_coefficient(c, &parent, &denominator)?;
        attr::call(c, &owner, "raw_new", vec![numerator, denominator])
    };
    let values = match &pair[1] {
        Value::List(values) => Value::List(values.iter().map(publish).collect::<Result<_>>()?),
        value => publish(value)?,
    };
    Ok(Value::Tuple(vec![owner, values]))
}
descriptor!(SRING, crate::ops::polys::rings::SRING, |c, a| inferred(
    c, a, false
));
descriptor!(SFIELD, crate::ops::polys::rings::SFIELD, |c, a| inferred(
    c, a, true
));

pub fn puiseux_parent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let spec = &super::slim_po3_puiseux_state::RING_CLASS;
    let cls = base::global_value(
        c,
        spec.module,
        spec.name,
        Value::ClassIdentity(spec.identity()),
    )?;
    base::construct(c, &cls, vec![a.value(0), a.value(1)], vec![])
}
fn puiseux_flat(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = puiseux_parent(c, a)?;
    let generators = attr::get(c, &owner, "gens")?;
    crate::raw_ops::binary(
        c,
        crate::Arith::Add,
        &Value::Tuple(vec![owner]),
        &generators,
    )
}
descriptor!(
    PUISEUX_PARENT,
    crate::ops::polys::puiseux::RING,
    puiseux_parent
);
descriptor!(
    PUISEUX_RING,
    crate::ops::tier1_poly_finish::PUISEUX_RING,
    puiseux_flat
);

crate::register_ops! { ORDER_DEFAULTS, RING, XRING, VRING, FIELD, XFIELD, VFIELD, SRING, SFIELD, PUISEUX_PARENT, PUISEUX_RING, }
