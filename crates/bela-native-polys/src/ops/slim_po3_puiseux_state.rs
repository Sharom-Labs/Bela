//! Source dictionaries of the Puiseux family. Kept private until the coupled
//! A7 view/factory/result-publication switch is complete.
use crate::object::{
    attr, base,
    class::{ClassSpec, Layout, Property, Shape},
    iter,
};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};

pub static RING_CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.puiseux.PuiseuxRing",
    name: "PuiseuxRing",
    module: "sympy.polys.puiseux",
    properties: &[],
    methods: &[&RING_INIT, &FROM_POLY],
};
pub static POLY_CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.puiseux.PuiseuxPoly",
    name: "PuiseuxPoly",
    module: "sympy.polys.puiseux",
    properties: &[Property {
        name: "is_term",
        get: super::slim_po3_puiseux_protocols::is_term,
        set: None,
    }],
    methods: &[
        &POLY_NEW,
        &NEW,
        &super::slim_po3_puiseux_normalize::NORMALIZE,
        &NEW_RAW,
    ],
};
pub static RING_SHAPE: Shape = Shape {
    class: &RING_CLASS,
    layout: Layout::Dict,
    mro: &[],
};
pub static POLY_SHAPE: Shape = Shape {
    class: &POLY_CLASS,
    layout: Layout::Dict,
    mro: &[],
};
crate::register_shapes! {RING_SHAPE,POLY_SHAPE}
crate::register_classes! { RING_CLASS, POLY_CLASS, }

pub static RING_INIT: Op = Op::method(
    "PuiseuxRing.__init__",
    "sympy.polys.puiseux.PuiseuxRing.__init__",
    "PuiseuxRing",
    &[
        pos("self", Ty::Any),
        pos("symbols", Ty::Any),
        pos("domain", Ty::Any),
    ],
    Ty::Any,
    initialize,
)
.borrow_objects();

pub fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let cls = base::global_value(
        c,
        "sympy.polys.puiseux",
        "PolyRing",
        Value::ClassIdentity(crate::ops::polys::ring_general14::CLASS.identity()),
    )?;
    let ring = base::construct(c, &cls, vec![a.value(1), a.value(2)], vec![])?;
    let domain = attr::get(c, &ring, "domain")?;
    let n = attr::get(c, &ring, "ngens")?;
    attr::set(c, &this, "poly_ring", ring.clone())?;
    attr::set(c, &this, "domain", domain)?;
    attr::set(c, &this, "symbols", attr::get(c, &ring, "symbols")?)?;
    let mut generators = Vec::new();
    let iterator = iter::of(c, &attr::get(c, &ring, "gens")?)?;
    while let Some(g) = c.host.next_object(&iterator)? {
        generators.push(attr::call(c, &this, "from_poly", vec![g])?);
    }
    attr::set(c, &this, "gens", Value::Tuple(generators))?;
    attr::set(c, &this, "ngens", n)?;
    attr::set(
        c,
        &this,
        "zero",
        attr::call(c, &this, "from_poly", vec![attr::get(c, &ring, "zero")?])?,
    )?;
    attr::set(
        c,
        &this,
        "one",
        attr::call(c, &this, "from_poly", vec![attr::get(c, &ring, "one")?])?,
    )?;
    attr::set(c, &this, "zero_monom", attr::get(c, &ring, "zero_monom")?)?;
    attr::set(
        c,
        &this,
        "monomial_mul",
        attr::get(c, &ring, "monomial_mul")?,
    )?;
    Ok(Value::None)
}
pub static FROM_POLY: Op = Op::method(
    "PuiseuxRing.from_poly",
    "sympy.polys.puiseux.PuiseuxRing.from_poly",
    "PuiseuxRing",
    &[pos("self", Ty::Any), pos("poly", Ty::Any)],
    Ty::Any,
    |c, a| {
        let cls = base::global_value(
            c,
            "sympy.polys.puiseux",
            "PuiseuxPoly",
            Value::ClassIdentity(POLY_CLASS.identity()),
        )?;
        base::construct(c, &cls, vec![a.value(1), a.value(0)], vec![])
    },
)
.borrow_objects();
pub static POLY_NEW: Op = Op::method(
    "PuiseuxPoly.__new__",
    "sympy.polys.puiseux.PuiseuxPoly.__new__",
    "PuiseuxPoly",
    &[
        pos("cls", Ty::Any),
        pos("poly", Ty::Any),
        pos("ring", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        attr::call(
            c,
            &a.value(0),
            "_new",
            vec![a.value(2), a.value(1), Value::None, Value::None],
        )
    },
)
.staticmethod()
.borrow_objects();
pub static NEW: Op = Op::method(
    "PuiseuxPoly._new",
    "sympy.polys.puiseux.PuiseuxPoly._new",
    "PuiseuxPoly",
    &[
        pos("cls", Ty::Any),
        pos("ring", Ty::Any),
        pos("poly", Ty::Any),
        pos("monom", Ty::Any),
        pos("ns", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let cls = a.value(0);
        let result = attr::call(
            c,
            &cls,
            "_normalize",
            vec![a.value(2), a.value(3), a.value(4)],
        )?;
        let normalized = super::slim_po3_monomials::unpack(c, &result, 3)?;
        attr::call(
            c,
            &cls,
            "_new_raw",
            vec![
                a.value(1),
                normalized[0].clone(),
                normalized[1].clone(),
                normalized[2].clone(),
            ],
        )
    },
)
.classmethod()
.borrow_objects();
pub static NEW_RAW: Op = Op::method(
    "PuiseuxPoly._new_raw",
    "sympy.polys.puiseux.PuiseuxPoly._new_raw",
    "PuiseuxPoly",
    &[
        pos("cls", Ty::Any),
        pos("ring", Ty::Any),
        pos("poly", Ty::Any),
        pos("monom", Ty::Any),
        pos("ns", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let object = super::slim_po3_family::allocate(c, &a.value(0), &POLY_CLASS)?;
        for (name, value) in [
            ("ring", a.value(1)),
            ("poly", a.value(2)),
            ("monom", a.value(3)),
            ("ns", a.value(4)),
        ] {
            attr::set(c, &object, name, value)?;
        }
        Ok(object)
    },
)
.classmethod()
.borrow_objects();
/// Mathematical projection of an actual source record. Its field objects
/// remain authoritative; no independent mutable Puiseux payload is retained.
pub use crate::ops::polys::puiseux_general14::snapshot;
// Source-field math snapshots and all result producers must be wired before
// these constructors join the public operation table.
crate::register_ops! { RING_INIT, FROM_POLY, POLY_NEW, NEW, NEW_RAW, }

// Preserve the original public C kinds while ordinary records own the fields.
static C_KINDS: crate::object::class::LegacyKinds =
    crate::object::class::LegacyKinds(&[(&POLY_CLASS, 80), (&RING_CLASS, 81)]);
static KIND_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "polys.puiseux.legacy_c_kinds",
    value: &C_KINDS,
};
static KIND_EXTENSIONS: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&KIND_SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { KIND_EXTENSIONS }
