//! Explicit token-selected transports. Mathematical storage remains in its
//! original Arc/engine model; no classifier search or parallel typed enum.
#![allow(non_snake_case)]
use crate::Value;
use crate::payload::{
    ArcPayloadType, BorrowedArc, Exposure, Payload, PayloadSpec, PayloadType, ValueProtocols,
};
use crate::value_policy as policy;
use crate::{Element, PolyValue};
use std::sync::Arc;
use bela_core::Integer;
use bela_polytools::prelude::DomainsContext;

pub trait ValueExt {
    /// A SymPy `Poly` (or `PurePoly`) in its native representation: the
    /// polynomial functions take and return polys without building their
    /// expression node. C and Python see the `Poly` object; C can
    /// explicitly project its expression through [`Value::to_expr`].
    fn Poly(data: Arc<crate::PolyValue>) -> Value;
    /// A polynomial domain (`ZZ`, `QQ[x]`, `QQ.frac_field(x)`, an old
    /// polynomial ring): an opaque immutable handle. Python sees SymPy's
    /// domain object; C a `BELA_VAL_DOMAIN` printed as SymPy prints it.
    fn Domain(data: bela_polys::domain::Dom) -> Value;
    /// An element of a polynomial domain (`QQ(1, 2)`, a `PolyElement`, an
    /// `ANP`), with its domain: Python sees the domain's element type
    /// (`int` for `ZZ`, `PythonMPQ` for `QQ`, ...); C an element handle
    /// printed as Python prints it. `ZZ` elements are plain [`Value::Int`]s
    /// (Python's `int`), `EXRAW` elements expressions ([`ValueExt::element`]).
    fn Elem(data: Arc<crate::Element>) -> Value;
    /// A sparse polynomial ring or rational function field object (SymPy's
    /// `PolyRing` from `ring()`, `FracField` from `field()`): its ring, and
    /// whether it is the field of fractions.
    fn Ring(ring: Arc<bela_polys::rings::PolyRing>, field: bool) -> Value;
    /// A `DomainMatrix` (dense or sparse representation over a domain).
    fn DomainMatrix(data: Arc<bela_polys::matrices::Rep>) -> Value;
    /// An owned DDM/SDM snapshot, distinct from its DomainMatrix wrapper.
    fn MatrixRep(data: Arc<bela_polys::matrices::Rep>) -> Value;
    /// A reduced Groebner basis (SymPy's `GroebnerBasis`): its polys,
    /// generators, domain and order, and whether its items are `Poly`s.
    fn Groebner(data: Arc<crate::GroebnerValue>) -> Value;
    /// A module over an old polynomial ring or its quotient. The engine
    /// owns its ring, generators and cached module algorithms.
    fn AgcaModule(data: Arc<bela_polys::agca::Module>) -> Value;
    /// A module-implemented ideal (a rank-one submodule).
    fn AgcaIdeal(data: Arc<crate::IdealValue>) -> Value;
    /// An AGCA module element with its original parent and class metadata.
    fn AgcaElement(data: Arc<crate::ModuleElementValue>) -> Value;
    /// An owned dense polynomial retaining its level and full coefficient domain.
    fn DensePolynomial(data: Arc<crate::dense_polynomial::DensePolynomialValue>) -> Value;
    /// A standalone algebraic-number polynomial (`ANP`): representative, modulus, domain.
    fn Anp(data: Arc<crate::AnpValue>) -> Value;
    /// A sparse polynomial with rational (possibly negative) exponents.
    fn Puiseux(data: Arc<crate::PuiseuxValue>) -> Value;
    fn PuiseuxRing(data: Arc<bela_polys::rings::PolyRing>) -> Value;
    /// A poly value.
    fn poly(poly: bela_polytools::poly::Poly, pure: bool) -> Value;
    /// A domain element: `ZZ`'s as Python `int`s and `EXRAW`'s as
    /// expressions (their Python types), the others as [`ValueExt::Elem`].
    fn element(dom: &bela_polys::domain::Dom, coef: bela_polys::domain::Coef) -> Value;
}
impl ValueExt for Value {
    fn Poly(data: Arc<crate::PolyValue>) -> Value {
        POLY.value(Arc::new(data))
    }
    #[inline(always)]
    fn Domain(data: bela_polys::domain::Dom) -> Value {
        // These two context-free enum constants have neither source parents nor
        // mutable state. Reuse only their carrier allocation, not a live-domain
        // cache: every compound/finite/precision domain keeps its own graph.
        static ZZ: std::sync::LazyLock<Arc<bela_polys::domain::Dom>> =
            std::sync::LazyLock::new(|| Arc::new(bela_polys::domain::Dom::ZZ));
        static QQ: std::sync::LazyLock<Arc<bela_polys::domain::Dom>> =
            std::sync::LazyLock::new(|| Arc::new(bela_polys::domain::Dom::QQ));
        let data = match data {
            bela_polys::domain::Dom::ZZ => Arc::clone(&ZZ),
            bela_polys::domain::Dom::QQ => Arc::clone(&QQ),
            other => Arc::new(other),
        };
        DOMAIN.value(data)
    }
    #[inline(always)]
    fn Elem(data: Arc<crate::Element>) -> Value {
        ELEM.value(data)
    }
    fn Ring(ring: Arc<bela_polys::rings::PolyRing>, field: bool) -> Value {
        RING.value(Arc::new((ring, field)))
    }
    #[inline(always)]
    fn DomainMatrix(data: Arc<bela_polys::matrices::Rep>) -> Value {
        DOMAIN_MATRIX.value(data)
    }
    #[inline(always)]
    fn MatrixRep(data: Arc<bela_polys::matrices::Rep>) -> Value {
        MATRIX_REP.value(data)
    }
    fn Groebner(data: Arc<crate::GroebnerValue>) -> Value {
        GROEBNER.value(Arc::new(data))
    }
    fn AgcaModule(data: Arc<bela_polys::agca::Module>) -> Value {
        AGCA_MODULE.value(Arc::new(data))
    }
    fn AgcaIdeal(data: Arc<crate::IdealValue>) -> Value {
        AGCA_IDEAL.value(Arc::new(data))
    }
    fn AgcaElement(data: Arc<crate::ModuleElementValue>) -> Value {
        AGCA_ELEMENT.value(Arc::new(data))
    }
    fn DensePolynomial(data: Arc<crate::dense_polynomial::DensePolynomialValue>) -> Value {
        DENSE_POLYNOMIAL.value(Arc::new(data))
    }
    fn Anp(data: Arc<crate::AnpValue>) -> Value {
        ANP.value(Arc::new(data))
    }
    fn Puiseux(data: Arc<crate::PuiseuxValue>) -> Value {
        PUISEUX.value(Arc::new(data))
    }
    fn PuiseuxRing(data: Arc<bela_polys::rings::PolyRing>) -> Value {
        PUISEUX_RING.value(Arc::new(data))
    }
    fn poly(poly: bela_polytools::poly::Poly, pure: bool) -> Value {
        Value::Poly(Arc::new(PolyValue { poly, pure }))
    }
    fn element(dom: &bela_polys::domain::Dom, coef: bela_polys::domain::Coef) -> Value {
        use bela_polys::domain::{Coef, Dom};
        match (dom, coef) {
            (Dom::ZZ, Coef::Int(n)) => Value::Int(Integer::from(n)),
            (Dom::EXRAW(_), Coef::Ex(e)) => {
                Value::Expr(bela_core::Context::global().ex_elem_expr(&e))
            }
            (dom, coef) => Value::Elem(Arc::new(Element {
                rational_source: Default::default(),
                parent: match dom {
                    Dom::Poly(r) => policy::parent(r, false),
                    Dom::Frac(r) => policy::parent(r, true),
                    _ => None,
                },
                dom: dom.clone(),
                coef,
            })),
        }
    }
}

pub static POLY: PayloadType<Arc<crate::PolyValue>> = PayloadType::new(PayloadSpec {
    key: "polys.transport.poly",
    exposure: Exposure::Public,
    protocols: &POLY_PROTOCOLS,
    legacy_mro: Some(policy::mro),
    fallible_conversion: false,
    stream: None,
    legacy_type_name: policy::builtin_type_name,
    legacy_render: policy::render,
    debug: policy::debug,
    legacy_expr: policy::to_expr,
    legacy_truth: Some(policy::legacy_truth),
    context: policy::validate_context,
    runtime_free: policy::runtime_free,
    trace_unique: policy::trace_unique,
    clear_unique: None,
});
static POLY_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::RETAINED_EXPRESSION,
    type_name: |payload| {
        if POLY.borrow(payload).expect("Poly descriptor").pure {
            "PurePoly"
        } else {
            "Poly"
        }
    },
    class: |_| None,
    identity: |_| None,
    c_kind: |_| crate::protocols::SHARED_KIND,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
pub fn poly(value: &Value) -> Option<&Arc<crate::PolyValue>> {
    POLY.get(value)
}

pub static DOMAIN: PayloadType<bela_polys::domain::Dom> = PayloadType::new(PayloadSpec {
    key: "polys.transport.domain",
    exposure: Exposure::Public,
    protocols: &DOMAIN_PROTOCOLS,
    legacy_mro: Some(policy::mro),
    fallible_conversion: false,
    stream: None,
    legacy_type_name: policy::builtin_type_name,
    legacy_render: policy::render,
    debug: policy::debug,
    legacy_expr: policy::to_expr,
    legacy_truth: Some(policy::legacy_truth),
    context: policy::validate_context,
    runtime_free: policy::runtime_free,
    trace_unique: policy::trace_unique,
    clear_unique: None,
});
static DOMAIN_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 13,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: Some(policy::domain_attribute),
    call_method: None,
    copy: policy::copy,
};
#[inline(always)]
pub fn domain(value: &Value) -> Option<&bela_polys::domain::Dom> {
    DOMAIN.get(value)
}

pub static ELEM: ArcPayloadType<crate::Element> = ArcPayloadType::new(PayloadSpec {
    key: "polys.transport.elem",
    exposure: Exposure::Public,
    protocols: &ELEM_PROTOCOLS,
    legacy_mro: Some(policy::mro),
    fallible_conversion: true,
    stream: None,
    legacy_type_name: policy::builtin_type_name,
    legacy_render: policy::render,
    debug: policy::debug,
    legacy_expr: policy::to_expr,
    legacy_truth: Some(policy::legacy_truth),
    context: policy::validate_context,
    runtime_free: policy::runtime_free,
    trace_unique: policy::trace_unique,
    clear_unique: None,
});
static ELEM_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 14,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: Some(crate::raw::compare),
    binary: Some(crate::raw::binary),
    unary: Some(crate::raw::unary),
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
#[inline(always)]
pub fn elem(value: &Value) -> Option<BorrowedArc<'_, crate::Element>> {
    ELEM.get(value)
}

pub static RING: PayloadType<(Arc<bela_polys::rings::PolyRing>, bool)> =
    PayloadType::new(PayloadSpec {
        key: "polys.transport.ring",
        exposure: Exposure::Public,
        protocols: &RING_PROTOCOLS,
        legacy_mro: Some(policy::mro),
        fallible_conversion: false,
        stream: None,
        legacy_type_name: policy::builtin_type_name,
        legacy_render: policy::render,
        debug: policy::debug,
        legacy_expr: policy::to_expr,
        legacy_truth: Some(policy::legacy_truth),
        context: policy::validate_context,
        runtime_free: policy::runtime_free,
        trace_unique: policy::trace_unique,
        clear_unique: None,
    });
static RING_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 15,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
pub fn ring(value: &Value) -> Option<&(Arc<bela_polys::rings::PolyRing>, bool)> {
    RING.get(value)
}

pub static DOMAIN_MATRIX: ArcPayloadType<bela_polys::matrices::Rep> =
    ArcPayloadType::new(PayloadSpec {
        key: "polys.transport.domain_matrix",
        exposure: Exposure::Public,
        protocols: &DOMAIN_MATRIX_PROTOCOLS,
        legacy_mro: Some(policy::mro),
        fallible_conversion: false,
        stream: None,
        legacy_type_name: policy::builtin_type_name,
        legacy_render: policy::render,
        debug: policy::debug,
        legacy_expr: policy::to_expr,
        legacy_truth: Some(policy::legacy_truth),
        context: policy::validate_context,
        runtime_free: policy::runtime_free,
        trace_unique: policy::trace_unique,
        clear_unique: None,
    });
static DOMAIN_MATRIX_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 16,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
#[inline(always)]
pub fn domain_matrix(value: &Value) -> Option<BorrowedArc<'_, bela_polys::matrices::Rep>> {
    DOMAIN_MATRIX.get(value)
}

pub static MATRIX_REP: ArcPayloadType<bela_polys::matrices::Rep> =
    ArcPayloadType::new(PayloadSpec {
        key: "polys.transport.matrix_rep",
        exposure: Exposure::Public,
        protocols: &MATRIX_REP_PROTOCOLS,
        legacy_mro: Some(policy::mro),
        fallible_conversion: false,
        stream: None,
        legacy_type_name: policy::builtin_type_name,
        legacy_render: policy::render,
        debug: policy::debug,
        legacy_expr: policy::to_expr,
        legacy_truth: Some(policy::legacy_truth),
        context: policy::validate_context,
        runtime_free: policy::runtime_free,
        trace_unique: policy::trace_unique,
        clear_unique: None,
    });
static MATRIX_REP_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 90,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
#[inline(always)]
pub fn matrix_rep(value: &Value) -> Option<BorrowedArc<'_, bela_polys::matrices::Rep>> {
    MATRIX_REP.get(value)
}

pub static GROEBNER: PayloadType<Arc<crate::GroebnerValue>> = PayloadType::new(PayloadSpec {
    key: "polys.transport.groebner",
    exposure: Exposure::Public,
    protocols: &GROEBNER_PROTOCOLS,
    legacy_mro: Some(policy::mro),
    fallible_conversion: false,
    stream: None,
    legacy_type_name: policy::builtin_type_name,
    legacy_render: policy::render,
    debug: policy::debug,
    legacy_expr: policy::to_expr,
    legacy_truth: Some(policy::legacy_truth),
    context: policy::validate_context,
    runtime_free: policy::runtime_free,
    trace_unique: policy::trace_unique,
    clear_unique: None,
});
static GROEBNER_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 17,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
pub fn groebner(value: &Value) -> Option<&Arc<crate::GroebnerValue>> {
    GROEBNER.get(value)
}

pub static AGCA_MODULE: PayloadType<Arc<bela_polys::agca::Module>> =
    PayloadType::new(PayloadSpec {
        key: "polys.transport.agca_module",
        exposure: Exposure::Public,
        protocols: &AGCA_MODULE_PROTOCOLS,
        legacy_mro: Some(policy::mro),
        fallible_conversion: false,
        stream: None,
        legacy_type_name: policy::builtin_type_name,
        legacy_render: policy::render,
        debug: policy::debug,
        legacy_expr: policy::to_expr,
        legacy_truth: Some(policy::legacy_truth),
        context: policy::validate_context,
        runtime_free: policy::runtime_free,
        trace_unique: policy::trace_unique,
        clear_unique: None,
    });
static AGCA_MODULE_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 22,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
pub fn agca_module(value: &Value) -> Option<&Arc<bela_polys::agca::Module>> {
    AGCA_MODULE.get(value)
}

pub static AGCA_IDEAL: PayloadType<Arc<crate::IdealValue>> = PayloadType::new(PayloadSpec {
    key: "polys.transport.agca_ideal",
    exposure: Exposure::Public,
    protocols: &AGCA_IDEAL_PROTOCOLS,
    legacy_mro: Some(policy::mro),
    fallible_conversion: false,
    stream: None,
    legacy_type_name: policy::builtin_type_name,
    legacy_render: policy::render,
    debug: policy::debug,
    legacy_expr: policy::to_expr,
    legacy_truth: Some(policy::legacy_truth),
    context: policy::validate_context,
    runtime_free: policy::runtime_free,
    trace_unique: policy::trace_unique,
    clear_unique: None,
});
static AGCA_IDEAL_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 23,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
pub fn agca_ideal(value: &Value) -> Option<&Arc<crate::IdealValue>> {
    AGCA_IDEAL.get(value)
}

pub static AGCA_ELEMENT: PayloadType<Arc<crate::ModuleElementValue>> =
    PayloadType::new(PayloadSpec {
        key: "polys.transport.agca_element",
        exposure: Exposure::Public,
        protocols: &AGCA_ELEMENT_PROTOCOLS,
        legacy_mro: Some(policy::mro),
        fallible_conversion: false,
        stream: None,
        legacy_type_name: policy::builtin_type_name,
        legacy_render: policy::render,
        debug: policy::debug,
        legacy_expr: policy::to_expr,
        legacy_truth: Some(policy::legacy_truth),
        context: policy::validate_context,
        runtime_free: policy::runtime_free,
        trace_unique: policy::trace_unique,
        clear_unique: None,
    });
static AGCA_ELEMENT_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 24,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
pub fn agca_element(value: &Value) -> Option<&Arc<crate::ModuleElementValue>> {
    AGCA_ELEMENT.get(value)
}

pub static DENSE_POLYNOMIAL: PayloadType<Arc<crate::dense_polynomial::DensePolynomialValue>> =
    PayloadType::new(PayloadSpec {
        key: "polys.transport.dense_polynomial",
        exposure: Exposure::Public,
        protocols: &DENSE_POLYNOMIAL_PROTOCOLS,
        legacy_mro: Some(policy::mro),
        fallible_conversion: false,
        stream: None,
        legacy_type_name: policy::builtin_type_name,
        legacy_render: policy::render,
        debug: policy::debug,
        legacy_expr: policy::to_expr,
        legacy_truth: Some(policy::legacy_truth),
        context: policy::validate_context,
        runtime_free: policy::runtime_free,
        trace_unique: policy::trace_unique,
        clear_unique: None,
    });
static DENSE_POLYNOMIAL_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 26,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
pub fn dense_polynomial(
    value: &Value,
) -> Option<&Arc<crate::dense_polynomial::DensePolynomialValue>> {
    DENSE_POLYNOMIAL.get(value)
}

pub static ANP: PayloadType<Arc<crate::AnpValue>> = PayloadType::new(PayloadSpec {
    key: "polys.transport.anp",
    exposure: Exposure::Public,
    protocols: &ANP_PROTOCOLS,
    legacy_mro: Some(policy::mro),
    fallible_conversion: false,
    stream: None,
    legacy_type_name: policy::builtin_type_name,
    legacy_render: policy::render,
    debug: policy::debug,
    legacy_expr: policy::to_expr,
    legacy_truth: Some(policy::legacy_truth),
    context: policy::validate_context,
    runtime_free: policy::runtime_free,
    trace_unique: policy::trace_unique,
    clear_unique: None,
});
static ANP_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 30,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
pub fn anp(value: &Value) -> Option<&Arc<crate::AnpValue>> {
    ANP.get(value)
}

pub static PUISEUX: PayloadType<Arc<crate::PuiseuxValue>> = PayloadType::new(PayloadSpec {
    key: "polys.transport.puiseux",
    exposure: Exposure::Public,
    protocols: &PUISEUX_PROTOCOLS,
    legacy_mro: Some(policy::mro),
    fallible_conversion: false,
    stream: None,
    legacy_type_name: policy::builtin_type_name,
    legacy_render: policy::render,
    debug: policy::debug,
    legacy_expr: policy::to_expr,
    legacy_truth: Some(policy::legacy_truth),
    context: policy::validate_context,
    runtime_free: policy::runtime_free,
    trace_unique: policy::trace_unique,
    clear_unique: None,
});
static PUISEUX_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 80,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
pub fn puiseux(value: &Value) -> Option<&Arc<crate::PuiseuxValue>> {
    PUISEUX.get(value)
}

pub static PUISEUX_RING: PayloadType<Arc<bela_polys::rings::PolyRing>> =
    PayloadType::new(PayloadSpec {
        key: "polys.transport.puiseux_ring",
        exposure: Exposure::Public,
        protocols: &PUISEUX_RING_PROTOCOLS,
        legacy_mro: Some(policy::mro),
        fallible_conversion: false,
        stream: None,
        legacy_type_name: policy::builtin_type_name,
        legacy_render: policy::render,
        debug: policy::debug,
        legacy_expr: policy::to_expr,
        legacy_truth: Some(policy::legacy_truth),
        context: policy::validate_context,
        runtime_free: policy::runtime_free,
        trace_unique: policy::trace_unique,
        clear_unique: None,
    });
static PUISEUX_RING_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: Some(policy::mro),
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: policy::type_name,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 81,
    render: |p, _, mode| policy::render(p, mode),
    to_expr: |p, _| Ok(policy::to_expr(p)),
    truth: Some(policy::truth),
    hash: Some(policy::payload_hash),
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: policy::copy,
};
pub fn puiseux_ring(value: &Value) -> Option<&Arc<bela_polys::rings::PolyRing>> {
    PUISEUX_RING.get(value)
}

/// Reconstitute only the neutral descriptor handle, never mathematical data.
pub fn value(payload: &Payload) -> Value {
    Value::Payload(payload.clone())
}

/// Consume the transport envelope while retaining the original storage Arc.
/// Shared envelopes clone only that Arc, exactly as the old Value case did.
pub fn into_matrix_rep(value: Value) -> Option<Arc<bela_polys::matrices::Rep>> {
    MATRIX_REP.into_arc(value)
}
