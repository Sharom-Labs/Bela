//! Owner metadata only: no public operation or class registrations.
use crate::context_bridge::{POLYS_DOMAIN, POLYS_RING, Reader};
use crate::registry::RuntimeExtensions;
use crate::runtime::context;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

static RING: Reader = Reader {
    key: POLYS_RING,
    read: context::read_ring,
};
static DOMAIN: Reader = Reader {
    key: POLYS_DOMAIN,
    read: context::read_domain_snapshot,
};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    payloads: &[
        crate::models::transport::POLY.descriptor(),
        crate::models::transport::DOMAIN.descriptor(),
        crate::models::transport::ELEM.descriptor(),
        crate::models::transport::RING.descriptor(),
        crate::models::transport::DOMAIN_MATRIX.descriptor(),
        crate::models::transport::MATRIX_REP.descriptor(),
        crate::models::transport::GROEBNER.descriptor(),
        crate::models::transport::AGCA_MODULE.descriptor(),
        crate::models::transport::AGCA_IDEAL.descriptor(),
        crate::models::transport::AGCA_ELEMENT.descriptor(),
        crate::models::transport::DENSE_POLYNOMIAL.descriptor(),
        crate::models::transport::ANP.descriptor(),
        crate::models::transport::PUISEUX.descriptor(),
        crate::models::transport::PUISEUX_RING.descriptor(),
    ],
    services: &[
        SYMBOL_VALUE_SERVICE,
        CONVERSIONS_SERVICE,
        NUMERIC_SERVICE,
        EXPRESSION_HASH_SERVICE,
        BUILTIN_ATTRS_SERVICE,
        LATE_ATTRS_SERVICE,
        HOST_SERVICE,
        SCALAR_BINARY_SERVICE,
        VALUE_POLICY_SERVICE,
    ],
    legacy_routes: &[crate::runtime::legacy_boundary::ROUTE],
    snapshot_reprs: &[
        &crate::runtime::snapshot_repr::MPF,
        &crate::runtime::snapshot_repr::MPC,
        &crate::runtime::snapshot_repr::DOMAIN_SCALAR,
    ],
    context_readers: &[&RING, &DOMAIN],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }

static SYMBOL_VALUE: crate::registry::SymbolValue =
    crate::registry::SymbolValue(crate::runtime::legacy_boundary::symbol_value);
static SYMBOL_VALUE_SERVICE: &crate::registry::Service = &crate::registry::Service {
    key: "polys.legacy.symbol_value",
    value: &SYMBOL_VALUE,
};

static CONVERSIONS: crate::context::conversion::LegacyConversions =
    crate::context::conversion::LegacyConversions {
        descriptors: &[
            || crate::models::transport::POLY.descriptor(),
            || crate::models::transport::DOMAIN.descriptor(),
            || crate::models::transport::ELEM.descriptor(),
            || crate::models::transport::RING.descriptor(),
            || crate::models::transport::DOMAIN_MATRIX.descriptor(),
            || crate::models::transport::MATRIX_REP.descriptor(),
            || crate::models::transport::GROEBNER.descriptor(),
            || crate::models::transport::AGCA_MODULE.descriptor(),
            || crate::models::transport::AGCA_IDEAL.descriptor(),
            || crate::models::transport::AGCA_ELEMENT.descriptor(),
            || crate::models::transport::DENSE_POLYNOMIAL.descriptor(),
            || crate::models::transport::ANP.descriptor(),
            || crate::models::transport::PUISEUX.descriptor(),
            || crate::models::transport::PUISEUX_RING.descriptor(),
        ],
        convert: crate::runtime::legacy_protocols::native_convert,
        sympify: crate::runtime::legacy_protocols::native_sympify,
        runtime_object: crate::runtime::legacy_protocols::runtime_object_convert,
    };
static CONVERSIONS_SERVICE: &crate::registry::Service = &crate::registry::Service {
    key: "polys.legacy.conversions",
    value: &CONVERSIONS,
};

static NUMERIC: crate::context::protocols::inexact::LegacyNumeric =
    crate::context::protocols::inexact::LegacyNumeric {
        descriptors: &[
            || crate::models::transport::POLY.descriptor(),
            || crate::models::transport::DOMAIN.descriptor(),
            || crate::models::transport::ELEM.descriptor(),
            || crate::models::transport::RING.descriptor(),
            || crate::models::transport::DOMAIN_MATRIX.descriptor(),
            || crate::models::transport::MATRIX_REP.descriptor(),
            || crate::models::transport::GROEBNER.descriptor(),
            || crate::models::transport::AGCA_MODULE.descriptor(),
            || crate::models::transport::AGCA_IDEAL.descriptor(),
            || crate::models::transport::AGCA_ELEMENT.descriptor(),
            || crate::models::transport::DENSE_POLYNOMIAL.descriptor(),
            || crate::models::transport::ANP.descriptor(),
            || crate::models::transport::PUISEUX.descriptor(),
            || crate::models::transport::PUISEUX_RING.descriptor(),
        ],
        remainder_absent: crate::runtime::raw::remainder_absent,
        fraction: crate::runtime::legacy_protocols::exact_fraction,
        equal: crate::runtime::legacy_protocols::early_equal,
        compare: crate::runtime::legacy_protocols::early_compare,
    };
static NUMERIC_SERVICE: &crate::registry::Service = &crate::registry::Service {
    key: "polys.legacy.numeric",
    value: &NUMERIC,
};

static EXPRESSION_HASH: crate::value_hash::ExpressionHash =
    crate::value_hash::ExpressionHash(crate::runtime::hash::expression_hash);
static EXPRESSION_HASH_SERVICE: &crate::registry::Service = &crate::registry::Service {
    key: "polys.legacy.expression_hash",
    value: &EXPRESSION_HASH,
};

static BUILTIN_ATTRS: crate::object::value::BuiltinAttrs =
    crate::object::value::BuiltinAttrs(crate::runtime::object_value::BUILTIN);
static BUILTIN_ATTRS_SERVICE: &crate::registry::Service = &crate::registry::Service {
    key: "polys.legacy.builtin_attrs",
    value: &BUILTIN_ATTRS,
};
static LATE_ATTRS: crate::object::value::LateAttrs =
    crate::object::value::LateAttrs(crate::runtime::object_value::late_attribute);
static LATE_ATTRS_SERVICE: &crate::registry::Service = &crate::registry::Service {
    key: "polys.legacy.late_attrs",
    value: &LATE_ATTRS,
};

static HOST_POLICY: crate::context::host::LegacyHost = crate::context::host::LegacyHost {
    descriptors: &[
        || crate::models::transport::POLY.descriptor(),
        || crate::models::transport::DOMAIN.descriptor(),
        || crate::models::transport::ELEM.descriptor(),
        || crate::models::transport::RING.descriptor(),
        || crate::models::transport::DOMAIN_MATRIX.descriptor(),
        || crate::models::transport::MATRIX_REP.descriptor(),
        || crate::models::transport::GROEBNER.descriptor(),
        || crate::models::transport::AGCA_MODULE.descriptor(),
        || crate::models::transport::AGCA_IDEAL.descriptor(),
        || crate::models::transport::AGCA_ELEMENT.descriptor(),
        || crate::models::transport::DENSE_POLYNOMIAL.descriptor(),
        || crate::models::transport::ANP.descriptor(),
        || crate::models::transport::PUISEUX.descriptor(),
        || crate::models::transport::PUISEUX_RING.descriptor(),
    ],
    other: crate::runtime::shared_services::service,
    call: crate::runtime::host_service::service,
};
static HOST_SERVICE: &crate::registry::Service = &crate::registry::Service {
    key: "polys.legacy.host",
    value: &HOST_POLICY,
};

static SCALAR_BINARY: crate::raw_ops::ScalarBinary =
    crate::raw_ops::ScalarBinary(crate::ops::polys::elements::operators::binary);
static SCALAR_BINARY_SERVICE: &crate::registry::Service = &crate::registry::Service {
    key: "polys.scalar.binary",
    value: &SCALAR_BINARY,
};

static VALUE_POLICY_SERVICE: &crate::registry::Service = &crate::registry::Service {
    key: bela_native_poly_values::value_policy::POLICY_KEY,
    value: &VALUE_POLICY,
};

static VALUE_POLICY: bela_native_poly_values::value_policy::Policy =
    bela_native_poly_values::value_policy::Policy {
        mro: crate::runtime::object_value::payload_mro,
        builtin_type_name: crate::models::value_protocols::builtin_type_name,
        type_name: crate::models::value_protocols::type_name,
        render: crate::models::value_protocols::render,
        debug: crate::models::value_protocols::debug,
        to_expr: crate::models::value_protocols::to_expr,
        legacy_truth: crate::runtime::legacy_protocols::legacy_truth,
        payload_hash: crate::runtime::hash::payload_hash,
        domain_attribute: crate::runtime::object_value::domain_attribute,
        parent: |ring, field| {
            crate::ops::polys::parents::source_of(ring, field).or_else(|| {
                crate::ops::polys::parents::lookup(ring, field).map(|parent| parent.object())
            })
        },
        perr: crate::ops::polys::dense::perr,
        domain: crate::runtime::context::domain,
    };
