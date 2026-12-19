//! Matrix normal-form wrappers around the existing shared domain algorithms.
use crate::object::{attr, base, callable};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;

pub static HERMITE_NORMAL_FORM: Op = Op::function(
    "hermite_normal_form",
    "sympy.matrices.normalforms.hermite_normal_form",
    &[
        pos("A", Ty::Any),
        kwonly("D", Ty::Any, Lit::None),
        kwonly("check_rank", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    hermite,
)
.borrow_objects();
crate::register_ops! {
    HERMITE_NORMAL_FORM,
    SMITH_NORMAL_FORM,
    TO_DOMAIN,
    CELL,
    SMITH_NORMAL_DECOMP,
}
const MODULE: &str = "sympy.matrices.normalforms";

/// Canonical C values invoke their existing shared methods, runtime and SDK
/// instances retain their own source descriptors and callbacks.
fn method(c: &Ctx<'_>, receiver: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers() {
        let owner = match receiver {
            Value::Class(name) if name.as_ref() == "DomainMatrix" => Some("DomainMatrix"),
            Value::Payload(__n16_payload_0)
                if bela_native_polys::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = bela_native_polys::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some("Domain")
            }
            Value::Payload(__n16_payload_0)
                if bela_native_polys::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = bela_native_polys::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some("DomainMatrix")
            }
            Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
                Some("RepMatrix")
            }
            Value::Expr(e) if bela_matrices::is_matrix(e) => Some("RepMatrix"),
            Value::Shared(o) if bela_native_matrix_support::storage::matrix(o)?.is_some() => {
                Some("RepMatrix")
            }
            _ => None,
        };
        if let Some(owner) = owner {
            let op = crate::ops::find(&format!("{owner}.{name}")).or_else(|| {
                (owner == "RepMatrix")
                    .then(|| crate::ops::find(&format!("MatrixBase.{name}")))
                    .flatten()
            });
            if let Some(op) = op {
                return crate::method_dispatch::invoke(c, op, receiver.clone(), args);
            }
        }
    }
    crate::method_dispatch::call(c, receiver, name, args)
}
/// The live ZZ owner is looked up separately at each source use.
fn zz(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(c, MODULE, "ZZ", Value::Domain(Dom::ZZ))
}

/// Read the source _rep, retaining arbitrary representation replacements.
/// Matrix storage transports have no polynomial-domain wrapper; expose their
/// exact data through the existing shared to_DM conversion, without calling
/// the receiver's (unrelated, replaceable) to_DM method.
pub fn representation(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    let op = crate::ops::find("RepMatrix.to_DM").expect("matrix domain conversion");
    if !c.host.exports_containers() {
        let canonical = matrix_owner::get(&(receiver)).is_some()
            || matches!(receiver, Value::Expr(e) if bela_matrices::is_matrix(e))
            || matches!(receiver, Value::Shared(o) if bela_native_matrix_support::storage::matrix(o)?.is_some());
        if canonical {
            return crate::method_dispatch::invoke(c, op, receiver.clone(), vec![]);
        }
    }
    if let Some(rep) = c.host.optional_attribute(receiver, "_rep")? {
        if let Some(storage) = c.host.shared_object(&rep)?
            && let Some(matrix) = bela_native_matrix_support::storage::matrix(&storage)?
        {
            let value = matrix_owner::values::from_arc(std::sync::Arc::new((
                matrix,
                crate::MatrixClass::MutableDense,
            )));
            return crate::method_dispatch::invoke(c, op, value, vec![]);
        }
        return Ok(rep);
    }
    // Immutable Basic-backed matrices do not expose the transport attribute.
    if let Some(matrix) = c.host.basic_expr(receiver)?
        && bela_matrices::is_matrix(&matrix)
    {
        return crate::method_dispatch::invoke(c, op, Value::Expr(matrix), vec![]);
    }
    attr::get(c, receiver, "_rep")
}

fn hermite(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut modulus = a.value(1);
    if !c.host.same_object(&modulus, &Value::None)
        && !c.truthy(&method(c, &zz(c)?, "of_type", vec![modulus.clone()])?)?
    {
        // Capture ZZ before int(D), which may itself rebind the global.
        let domain = zz(c)?;
        let integer = Value::Int(c.host.int(&modulus)?);
        modulus = if match &(domain) {
            Value::Payload(__n16_payload_0)
                if bela_native_polys::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, Dom::ZZ)) =>
            {
                let Dom::ZZ = bela_native_polys::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor")
                else {
                    unreachable!("checked owner pattern")
                };
                true
            }
            _ => false,
        } {
            integer
        } else {
            base::construct(c, &domain, vec![integer], vec![])?
        };
    }
    let algorithm = base::global_value(c, MODULE, "_hnf", Value::None)?;
    let matrix = representation(c, &a.value(0))?;
    let native_default = c.host.same_object(&algorithm, &Value::None)
        || c.host
            .native_function(&algorithm)
            .is_some_and(|op| op.name == "dm_normalforms.hermite_normal_form");
    let result = if !native_default {
        base::construct(
            c,
            &algorithm,
            vec![matrix],
            vec![("D".into(), modulus), ("check_rank".into(), a.value(2))],
        )?
    } else {
        // ZZ's builtin int dtype includes bool. The native coefficient model
        // spells that same integer as Int, rather than a boolean result value.
        let modulus = match c.host.primitive_value(&modulus)?.unwrap_or(modulus) {
            Value::Bool(b) => Value::int(i64::from(b)),
            value => value,
        };
        let op = crate::ops::find("dm_normalforms.hermite_normal_form").expect("domain HNF");
        op.run(
            c,
            &crate::bind(
                op,
                vec![matrix],
                [("D", modulus), ("check_rank", a.value(2))],
            )?,
        )?
    };
    method(c, &result, "to_Matrix", vec![])
}

/// `smith_normal_form(m, domain=None)`
pub static SMITH_NORMAL_FORM: Op = Op::function(
    "smith_normal_form",
    "sympy.matrices.normalforms.smith_normal_form",
    &[pos("m", Ty::Any), opt("domain", Ty::Any, Lit::None)],
    Ty::Any,
    smith_normal_form,
)
.borrow_objects();

fn smith_normal_form(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let converter = base::global_value(c, MODULE, "_to_domain", Value::Builtin("_to_domain"))?;
    let domain_matrix = c.call_value(&converter, vec![a.value(0), a.value(1)])?;
    let algorithm = base::global_value(
        c,
        MODULE,
        "_snf",
        Value::Builtin("dm_normalforms.smith_normal_form"),
    )?;
    let result = c.call_value(&algorithm, vec![domain_matrix])?;
    method(c, &result, "to_Matrix", vec![])
}

/// The source private conversion is shared too: the public wrappers never
/// delegate their normalization or their Poly test to a Python helper body.
pub static TO_DOMAIN: Op = Op::function(
    "_to_domain",
    "sympy.matrices.normalforms._to_domain",
    &[pos("m", Ty::Any), opt("domain", Ty::Any, Lit::None)],
    Ty::Any,
    to_domain,
)
.borrow_objects();

/// Source-local `lambda e: e.as_expr() if isinstance(e, Poly) else e`.
static CELL: Op = Op::function(
    "_matrix_normalforms_cell",
    "sympy_bela._runtime.matrix_normalforms_cell",
    &[pos("captures", Ty::Any), pos("e", Ty::Any)],
    Ty::Any,
    cell,
)
.borrow_objects();
fn cell(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(1);
    let poly = base::global_value(c, MODULE, "Poly", Value::Class("Poly".into()))?;
    if c.host.instance_of(&value, &poly)? {
        method(c, &value, "as_expr", vec![])
    } else {
        Ok(value)
    }
}
fn to_domain(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = a.value(0);
    let ring = c
        .host
        .optional_attribute(&matrix, "ring")?
        .unwrap_or(Value::None);
    let transform = callable::function(callable::Function {
        op: &CELL,
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "<lambda>",
        qualname: "_to_domain.<locals>.<lambda>",
        module: MODULE,
    });
    let matrix = method(c, &matrix, "applyfunc", vec![transform])?;
    let class = base::global_value(
        c,
        MODULE,
        "DomainMatrix",
        Value::Class("DomainMatrix".into()),
    )?;
    let mut result = method(c, &class, "from_Matrix", vec![matrix])?;
    let domain = a.value(1);
    let domain = if c.truthy(&domain)? { domain } else { ring };
    if !c.host.same_object(&domain, &Value::None) {
        result = method(c, &result, "convert_to", vec![domain])?;
    }
    Ok(result)
}

/// `smith_normal_decomp(m, domain=None)`
pub static SMITH_NORMAL_DECOMP: Op = Op::function(
    "smith_normal_decomp",
    "sympy.matrices.normalforms.smith_normal_decomp",
    &[pos("m", Ty::Any), opt("domain", Ty::Any, Lit::None)],
    Ty::Any,
    smith_normal_decomp,
)
.borrow_objects();

fn smith_normal_decomp(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let converter = base::global_value(c, MODULE, "_to_domain", Value::Builtin("_to_domain"))?;
    let matrix = c.call_value(&converter, vec![a.value(0), a.value(1)])?;
    let algorithm = base::global_value(
        c,
        MODULE,
        "_snd",
        Value::Builtin("dm_normalforms.smith_normal_decomp"),
    )?;
    let result = c.call_value(&algorithm, vec![matrix])?;
    let parts = if let Some(parts) = c.host.exact_unpack_items(&result)? {
        if parts.len() != 3 {
            return Err(bela_core::Error::Unpack {
                expected: 3,
                got: parts.len(),
            }
            .into());
        }
        parts
    } else {
        let iterator = c.host.unpack_iterator(&result)?;
        let mut parts = Vec::with_capacity(3);
        for count in 0..3 {
            let part = c
                .host
                .next_object(&iterator)?
                .ok_or(bela_core::Error::Unpack {
                    expected: 3,
                    got: count,
                })?;
            parts.push(part);
        }
        if c.host.next_object(&iterator)?.is_some() {
            return Err(bela_core::Error::InvalidArgument(
                "too many values to unpack (expected 3)".into(),
            )
            .into());
        }
        parts
    };
    let converted = parts
        .iter()
        .map(|part| method(c, part, "to_Matrix", vec![]))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Tuple(converted))
}
