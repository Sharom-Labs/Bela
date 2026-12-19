//! Immutable captured prime mathematics plus the original, live maximal-order view.
use super::{slim_po4_nf_modules as modules, slim_po4_source_types as source};
use crate::object::attr;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::polys::nf_algint_support9::none;
use crate::payload::{
    Attempt, CapabilityRequest, CapabilitySpec, Exposure, Payload, PayloadSpec, PayloadType,
    Render, ValueProtocols,
};
use crate::{Args, Ctx, NativeError, Result, Value};
use num_bigint::BigInt;
use std::sync::Arc;
use bela_core::Error;
use bela_polys::numberfields::primes::{self, PrimeIdeal};

pub struct PrimeRecord {
    pub inner: Arc<PrimeIdeal>,
    pub zk: Value,
    // Original arena retained for the context-free C renderer, not a cache.
    pub context: bela_core::Context,
}
fn data(p: &Payload) -> &PrimeRecord {
    PRIME.borrow(p).expect("prime descriptor")
}
fn no_pickle() -> NativeError {
    Error::Type("cannot pickle 'sympy_bela._sympy_bela.polys.numberfields.primes.PrimeIdeal' object".into())
        .into()
}
fn legacy_text(p: &Payload, mode: Render) -> Result<String> {
    let record = data(p);
    let context = Ctx::new(&record.context, &crate::NativeHost);
    match mode {
        Render::Str => string(&context, record),
        Render::Repr => representation(&context, record, &Value::None, false),
    }
}
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: bela_native_base::payload::ValueFlags::EMPTY,
    type_name: |_| "PrimeIdeal",
    class: |_| None,
    identity: |p| Some(data(p) as *const PrimeRecord as usize),
    c_kind: |_| 185,
    render: |p, c, mode| match mode {
        Render::Str => string(c, data(p)),
        Render::Repr => representation(c, data(p), &Value::None, false),
    },
    to_expr: |_, _| Err(Error::SympifyType("sympy_bela.polys.numberfields.primes.PrimeIdeal").into()),
    truth: Some(|_, _| Ok(true)),
    hash: None,
    compare: Some(|p, c, other, op| {
        use crate::payload::CompareOp;
        if !matches!(op, CompareOp::Eq | CompareOp::Ne) || read(c, other).is_err() {
            return Ok(Attempt::Declined);
        }
        let other = attr::call(c, other, "as_submodule", vec![])?;
        let equal = c.host.eq(&submodule(c, data(p))?, &other)?;
        Ok(Attempt::Handled(Value::Bool(if op == CompareOp::Eq {
            equal
        } else {
            !equal
        })))
    }),
    binary: Some(|p, c, other, op, _| {
        use crate::payload::BinaryOp;
        let result = match op {
            BinaryOp::Add => {
                crate::raw_ops::binary(c, crate::Arith::Add, &submodule(c, data(p))?, other)?
            }
            BinaryOp::Mul => {
                let other = if read(c, other).is_ok() {
                    attr::call(c, other, "as_submodule", vec![])?
                } else {
                    other.clone()
                };
                crate::raw_ops::binary(c, crate::Arith::Mul, &submodule(c, data(p))?, &other)?
            }
            BinaryOp::Pow => {
                let exponent = source::signed(c, other)?;
                match exponent {
                    0 => data(p).zk.clone(),
                    1 => Value::Payload(p.clone()),
                    e if e > 1 => c
                        .host
                        .binary_object("**", &submodule(c, data(p))?, &Value::int(e))?
                        .ok_or_else(|| Error::Type("unsupported module power".into()))?,
                    _ => return Ok(Attempt::Declined),
                }
            }
            _ => return Ok(Attempt::Declined),
        };
        Ok(Attempt::Handled(result))
    }),
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: Some(|p, c, name| {
        Ok(match name {
            "ZK" => Attempt::Handled(data(p).zk.clone()),
            "p" => Attempt::Handled(Value::Int(data(p).inner.p.clone().into())),
            "f" => Attempt::Handled(Value::int_u64(data(p).inner.f as u64)),
            "e" => Attempt::Handled(Value::int_u64(data(p).inner.e as u64)),
            "is_inert" => Attempt::Handled(Value::Bool(data(p).inner.is_inert())),
            "alpha" => Attempt::Handled(modules::wrap_element(
                c,
                data(p).inner.alpha.clone(),
                &data(p).zk,
            )?),
            _ => Attempt::Declined,
        })
    }),
    call_method: Some(|p, c, name, mut arguments, keywords| {
        let op = match name {
            "repr" => &REPR,
            "as_submodule" => &AS_SUBMODULE,
            "test_factor" => &TEST_FACTOR,
            "valuation" => &VALUATION,
            "reduce_element" => &REDUCE_ELEMENT,
            "reduce_ANP" => &REDUCE_ANP,
            "reduce_alg_num" => &REDUCE_ALG_NUM,
            _ => return Ok(Attempt::Declined),
        };
        arguments.insert(0, Value::Payload(p.clone()));
        let args = crate::bind(op, arguments, keywords)?;
        Ok(Attempt::Handled(op.run(c, &args)?))
    }),
    copy: |_, _, _, _| Err(no_pickle()),
};
pub static PRIME: PayloadType<PrimeRecord> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    stream: None,
    legacy_type_name: |p| Some((p.descriptor().spec().protocols.type_name)(p)),
    key: "polys.po4.PrimeIdeal",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: legacy_text,
    debug: |_, f| f.write_str("PrimeIdeal"),
    legacy_expr: |_| None,
    legacy_truth: Some(|_| Ok(true)),
    // Captured arithmetic contains integer matrices only. The retained view is
    // traversed as a Value; it is never interpreted with a manufactured context.
    context: |p, c| {
        if data(p).context.ptr_eq(c) {
            Ok(())
        } else {
            Err(Error::InvalidArgument("prime owner context mismatch".into()).into())
        }
    },
    runtime_free: |_| false,
    trace_unique: |p, visit| visit(&data(p).zk),
    clear_unique: None,
});
pub static SNAPSHOT: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.prime_view",
    native: |_, value, _| {
        Ok(if PRIME.get(value).is_some() {
            Attempt::Handled(value.clone())
        } else {
            Attempt::Declined
        })
    },
};
pub fn read(c: &Ctx<'_>, value: &Value) -> Result<Arc<PrimeRecord>> {
    if let Some(value) = PRIME.retain(value) {
        if !value.context.ptr_eq(c.core) {
            return Err(Error::InvalidArgument("prime owner context mismatch".into()).into());
        }
        return Ok(value);
    }
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &SNAPSHOT,
            arguments: &[],
        },
    )? {
        Attempt::Handled(value) => PRIME
            .retain(&value)
            .ok_or_else(|| Error::Type("invalid prime view".into()).into()),
        _ => Err(Error::Type("expected PrimeIdeal".into()).into()),
    }
}
pub fn construct(
    c: &Ctx<'_>,
    zk: Value,
    p: BigInt,
    alpha: &Value,
    f: usize,
    e: Option<usize>,
) -> Result<Arc<PrimeRecord>> {
    let inner = PrimeIdeal::new(
        &modules::read(c, &zk)?,
        p,
        modules::read_element(c, alpha)?,
        f,
        e,
    )
    .map_err(|e| modules::error(c, e))?;
    Ok(Arc::new(PrimeRecord {
        inner,
        zk,
        context: c.core.clone(),
    }))
}
pub fn submodule(c: &Ctx<'_>, record: &PrimeRecord) -> Result<Value> {
    let module = record
        .inner
        .as_submodule()
        .map_err(|e| modules::error(c, e))?;
    let parent = attr::get(c, &record.zk, "parent")?;
    modules::wrap_sub(c, module, &parent)
}
pub fn string(c: &Ctx<'_>, record: &PrimeRecord) -> Result<String> {
    if record.inner.is_inert() {
        return Ok(format!("({})", record.inner.p));
    }
    let alpha = modules::wrap_element(c, record.inner.alpha.clone(), &record.zk)?;
    let expression = attr::call(c, &alpha, "as_expr", vec![])?;
    Ok(format!(
        "({}, {})",
        record.inner.p,
        c.host.to_str(&expression)?
    ))
}
pub fn representation(
    c: &Ctx<'_>,
    record: &PrimeRecord,
    generator: &Value,
    just_gens: bool,
) -> Result<String> {
    let generator = if !none(c, generator) && c.host.truthy(generator)? {
        generator.clone()
    } else {
        attr::get(
            c,
            &attr::get(c, &attr::get(c, &record.zk, "parent")?, "T")?,
            "gen",
        )?
    };
    let alpha = modules::wrap_element(c, record.inner.alpha.clone(), &record.zk)?;
    let numerator = attr::call(c, &alpha, "numerator", vec![generator])?;
    let expression = attr::call(c, &numerator, "as_expr", vec![])?;
    let mut text = c.host.to_str(&expression)?;
    if record.inner.alpha.denom > BigInt::from(1) {
        text = format!("({text})/{}", record.inner.alpha.denom);
    }
    let gens = format!("({}, {text})", record.inner.p);
    Ok(if just_gens {
        gens
    } else {
        format!("[ {gens} e={}, f={} ]", record.inner.e, record.inner.f)
    })
}
fn new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = source::integer(c, &a.value(1), "p")?;
    let f = source::unsigned(c, &a.value(3), "f")?;
    let e = a.value(4);
    let e = if none(c, &e) {
        None
    } else {
        Some(source::unsigned(c, &e, "e")?)
    };
    Ok(PRIME.value(construct(c, a.value(0), p, &a.value(2), f, e)?))
}
fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let just = source::boolean(c, &a.value(2), "just_gens")?;
    let record = read(c, &a.value(0))?;
    Ok(Value::str(&representation(c, &record, &a.value(1), just)?))
}
fn as_submodule(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let record = read(c, &a.value(0))?;
    submodule(c, &record)
}
fn test_factor(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let record = read(c, &a.value(0))?;
    let element = record
        .inner
        .test_factor()
        .map_err(|e| modules::error(c, e))?;
    modules::wrap_element(c, element, &record.zk)
}
fn valuation(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let record = read(c, &a.value(0))?;
    let value = primes::prime_valuation(&modules::read(c, &a.value(1))?, &record.inner)
        .map_err(|e| modules::error(c, e))?;
    Ok(Value::int_u64(value as u64))
}
fn reduce(c: &Ctx<'_>, record: &PrimeRecord, element: &Value) -> Result<Value> {
    let element_data = modules::read_element(c, element)?;
    let result = record
        .inner
        .reduce_element(&element_data)
        .map_err(|e| modules::error(c, e))?;
    modules::wrap_element(c, result, &attr::get(c, element, "module")?)
}
fn reduce_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let record = read(c, &a.value(0))?;
    reduce(c, &record, &a.value(1))
}
fn reduce_anp(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let record = read(c, &a.value(0))?;
    let parent = attr::get(c, &record.zk, "parent")?;
    let element = attr::call(c, &parent, "element_from_ANP", vec![a.value(1)])?;
    attr::call(c, &reduce(c, &record, &element)?, "to_ANP", vec![])
}
fn reduce_alg_num(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let record = read(c, &a.value(0))?;
    let parent = attr::get(c, &record.zk, "parent")?;
    let element = attr::call(c, &parent, "element_from_alg_num", vec![a.value(1)])?;
    let reduced = reduce(c, &record, &element)?;
    let coefficients = attr::call(c, &attr::get(c, &reduced, "QQ_col")?, "flat", vec![])?;
    let mut coefficients = source::objects(c, &coefficients, "")?;
    coefficients.reverse();
    attr::call(
        c,
        &a.value(1),
        "field_element",
        vec![Value::List(coefficients)],
    )
}
fn check(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    primes::check_maximal_order(&modules::read(c, &a.value(0))?)
        .map_err(|e| modules::error(c, e))?;
    Ok(Value::None)
}
fn prime_valuation(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ideal = modules::read(c, &a.value(0))?;
    let prime = read(c, &a.value(1))?;
    Ok(Value::int_u64(
        primes::prime_valuation(&ideal, &prime.inner).map_err(|e| modules::error(c, e))? as u64,
    ))
}
fn two_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let gens = source::objects(c, &a.value(0), "gens")?;
    let p = source::integer(c, &a.value(2), "p")?;
    let f = a.value(3);
    let f = if none(c, &f) {
        None
    } else {
        Some(source::unsigned(c, &f, "f")?)
    };
    let np = a.value(4);
    let np = if none(c, &np) {
        None
    } else {
        Some(source::integer(c, &np, "Np")?)
    };
    let gens = gens
        .iter()
        .map(|g| modules::read_element(c, g))
        .collect::<Result<Vec<_>>>()?;
    let zk = a.value(1);
    let result = primes::two_elt_rep(&gens, &modules::read(c, &zk)?, &p, f, np)
        .map_err(|e| modules::error(c, e))?;
    modules::wrap_element(c, result, &zk)
}
fn decompose(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = source::integer(c, &a.value(0), "p")?;
    let dk = a.value(3);
    let dk = if none(c, &dk) {
        None
    } else {
        Some(source::integer(c, &dk, "dK")?)
    };
    let polynomial = a.value(1);
    let order = a.value(2);
    if none(c, &polynomial) && none(c, &order) {
        return Err(
            Error::InvalidArgument("At least one of T or ZK must be provided.".into()).into(),
        );
    }
    if !none(c, &order) {
        primes::check_maximal_order(&modules::read(c, &order)?)
            .map_err(|e| modules::error(c, e))?;
    }
    let dict = source::view_class(c, "dict")?;
    let radicals = super::slim_po4_source_types::construct(c, &dict, vec![], vec![])?;
    let (zk, dk) = if !none(c, &order) && dk.is_some() {
        (order.clone(), dk.unwrap())
    } else {
        let polynomial = if !none(c, &polynomial) {
            polynomial
        } else {
            attr::get(c, &attr::get(c, &order, "parent")?, "T")?
        };
        let op = &super::slim_po4_nf_basis::ROUND_TWO;
        let arguments = crate::bind(
            op,
            vec![polynomial, radicals.clone()],
            std::iter::empty::<(&str, Value)>(),
        )?;
        let [zk, dk] = source::pair(c, &op.run(c, &arguments)?)?;
        (zk, source::integer(c, &dk, "")?)
    };
    let radical = a.value(4);
    let radical = if !none(c, &radical) && c.host.truthy(&radical).unwrap_or(false) {
        Some(radical)
    } else {
        let value = if c.host.exports_containers() {
            let get = attr::get(c, &dict, "get")?;
            super::slim_po4_source_types::construct(
                c,
                &get,
                vec![radicals, Value::Int(p.clone().into())],
                vec![],
            )?
        } else {
            let key = Value::Int(p.clone().into());
            if crate::object::slot::contains(c, &radicals, &key)? {
                crate::object::slot::get_item(c, &radicals, &key)?
            } else {
                Value::None
            }
        };
        if none(c, &value) { None } else { Some(value) }
    };
    let radical = radical.as_ref().map(|r| modules::read(c, r)).transpose()?;
    let result = primes::prime_decomp(&p, &modules::read(c, &zk)?, &dk, radical)
        .map_err(|e| modules::error(c, e))?;
    Ok(Value::List(
        result
            .into_iter()
            .map(|inner| {
                PRIME.value(Arc::new(PrimeRecord {
                    inner,
                    zk: zk.clone(),
                    context: c.core.clone(),
                }))
            })
            .collect(),
    ))
}
macro_rules! method {
    ($id:ident,$name:literal,$params:expr,$body:ident) => {
        pub static $id: Op = Op::method(
            concat!("PrimeIdeal.", $name),
            concat!("sympy.polys.numberfields.primes.PrimeIdeal.", $name),
            "PrimeIdeal",
            $params,
            Ty::Any,
            $body,
        )
        .borrow_objects()
        .source_documentation(super::slim_po4_docs::$id);
    };
}
const SELF: crate::op::Param = pos("self", Ty::Any);
method!(
    REPR,
    "repr",
    &[
        SELF,
        opt("field_gen", Ty::Any, Lit::None),
        opt("just_gens", Ty::Any, Lit::Bool(false))
    ],
    repr
);
method!(AS_SUBMODULE, "as_submodule", &[SELF], as_submodule);
method!(TEST_FACTOR, "test_factor", &[SELF], test_factor);
method!(
    VALUATION,
    "valuation",
    &[SELF, pos("I", Ty::Any)],
    valuation
);
method!(
    REDUCE_ELEMENT,
    "reduce_element",
    &[SELF, pos("elt", Ty::Any)],
    reduce_element
);
method!(
    REDUCE_ANP,
    "reduce_ANP",
    &[SELF, pos("a", Ty::Any)],
    reduce_anp
);
method!(
    REDUCE_ALG_NUM,
    "reduce_alg_num",
    &[SELF, pos("a", Ty::Any)],
    reduce_alg_num
);
pub static NEW: Op = Op::function(
    "PrimeIdeal",
    "sympy.polys.numberfields.primes.PrimeIdeal",
    &[
        pos("ZK", Ty::Any),
        pos("p", Ty::Any),
        pos("alpha", Ty::Any),
        pos("f", Ty::Any),
        opt("e", Ty::Any, Lit::None),
    ],
    Ty::Any,
    new,
)
.borrow_objects()
.source_documentation(super::slim_po4_docs::NEW);
pub static CHECK: Op = Op::function(
    "_check_formal_conditions_for_maximal_order",
    "sympy.polys.numberfields.primes._check_formal_conditions_for_maximal_order",
    &[pos("submodule", Ty::Any)],
    Ty::Any,
    check,
)
.borrow_objects()
.source_documentation(super::slim_po4_docs::CHECK);
pub static VALUE: Op = Op::function(
    "prime_valuation",
    "sympy.polys.numberfields.primes.prime_valuation",
    &[pos("I", Ty::Any), pos("P", Ty::Any)],
    Ty::Any,
    prime_valuation,
)
.borrow_objects();
pub static TWO: Op = Op::function(
    "_two_elt_rep",
    "sympy.polys.numberfields.primes._two_elt_rep",
    &[
        pos("gens", Ty::Any),
        pos("ZK", Ty::Any),
        pos("p", Ty::Any),
        opt("f", Ty::Any, Lit::None),
        opt("Np", Ty::Any, Lit::None),
    ],
    Ty::Any,
    two_element,
)
.borrow_objects()
.source_documentation(super::slim_po4_docs::TWO);
pub static DECOMP: Op = Op::function(
    "prime_decomp",
    "sympy.polys.numberfields.primes.prime_decomp",
    &[
        pos("p", Ty::Any),
        opt("T", Ty::Any, Lit::None),
        opt("ZK", Ty::Any, Lit::None),
        opt("dK", Ty::Any, Lit::None),
        opt("radical", Ty::Any, Lit::None),
    ],
    Ty::Any,
    decompose,
)
.borrow_objects();
crate::register_ops!(
    NEW,
    REPR,
    AS_SUBMODULE,
    TEST_FACTOR,
    VALUATION,
    REDUCE_ELEMENT,
    REDUCE_ANP,
    REDUCE_ALG_NUM,
    CHECK,
    VALUE,
    TWO,
    DECOMP
);
