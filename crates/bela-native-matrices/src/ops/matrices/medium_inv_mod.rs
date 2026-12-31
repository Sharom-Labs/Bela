//! RepMatrix.inv_mod: the finite-field/adjugate source algorithm (SymPy 1.14).
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, NativeError, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;

pub static REPMATRIX_INV_MOD: Op = Op::method(
    "RepMatrix.inv_mod",
    "sympy.matrices.repmatrix.RepMatrix.inv_mod",
    "RepMatrix",
    &[pos("M", Ty::Any), pos("m", Ty::Any)],
    Ty::Any,
    inverse,
)
.borrow_objects();
crate::register_ops! { REPMATRIX_INV_MOD, }
const MODULE: &str = "sympy.matrices.repmatrix";

/// Source module globals are live; absence selects the shared native default.
fn replacement(c: &Ctx<'_>, name: &str) -> Result<Option<Value>> {
    let v = base::global_value(c, MODULE, name, Value::None)?;
    Ok((!c.host.same_object(&v, &Value::None)).then_some(v))
}
/// Resolve real runtime exception classes, including subclass-aware catches.
fn catches(c: &Ctx<'_>, error: &NativeError, name: &str) -> Result<bool> {
    let path = if c.host.exports_containers() {
        match name {
            "ValueError" => "builtins.ValueError",
            "CoercionFailed" => "sympy.polys.polyerrors.CoercionFailed",
            "NotInvertible" => "sympy.polys.polyerrors.NotInvertible",
            "DMNonInvertibleMatrixError" => {
                "sympy.polys.matrices.exceptions.DMNonInvertibleMatrixError"
            }
            _ => name,
        }
    } else {
        name
    };
    c.host.exception_matches(error, &Value::Class(path.into()))
}
/// The public conversion, retaining its source's ValueError catch boundary.
fn integer(c: &Ctx<'_>, value: Value) -> Result<Value> {
    let result = if let Some(f) = replacement(c, "as_int")? {
        base::construct(c, &f, vec![value], vec![])
    } else {
        let op = crate::ops::find("as_int").expect("as_int");
        op.run(
            c,
            &crate::bind(op, vec![value], std::iter::empty::<(&str, Value)>())?,
        )
    };
    match result {
        Err(e) if catches(c, &e, "ValueError")? => {
            Err(Error::Type("inv_mod: modulus m must be an integer".into()).into())
        }
        other => other,
    }
}
/// The actual finite residue domain, including nonprime moduli and sign checks.
fn field(c: &Ctx<'_>, modulus: &Value) -> Result<Value> {
    if let Some(f) = replacement(c, "GF")? {
        return base::construct(
            c,
            &f,
            vec![modulus.clone()],
            vec![("symmetric".into(), Value::Bool(false))],
        );
    }
    let p = c.host.index_integer(modulus)?.to_big();
    if p < num_bigint::BigInt::from(1) {
        return Err(
            Error::InvalidArgument(format!("modulus must be a positive integer, got {p}")).into(),
        );
    }
    Ok(Value::Domain(Dom::FF(std::sync::Arc::new(
        bela_polys::ff::FFDom::new(p, false),
    ))))
}
/// Canonical C matrices use their existing table methods; retained runtime and
/// SDK instance callables still use their own descriptor/MRO dispatch.
fn method(c: &Ctx<'_>, receiver: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    if name == "adj_det" && !c.host.overrides(receiver, name) {
        let dm = match receiver {
            Value::Payload(__n16_payload_0)
                if bela_native_polys::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let dm = bela_native_polys::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some((**dm).clone())
            }
            _ => c.host.domain_matrix(receiver)?,
        };
        if let Some(dm) = dm {
            let (rows, cols) = dm.shape();
            // SymPy's nonempty zero-ring charpoly has no coefficient at
            // -1. Preserve its IndexError (also the previous frontend's),
            // rather than letting the backend's len-1 slice underflow.
            if rows != 0
                && rows == cols
                && matches!(dm.dom(), Dom::FF(k) if k.p == num_bigint::BigInt::from(1))
            {
                return Err(Error::Index("list index out of range".into()).into());
            }
        }
    }
    if !c.host.exports_containers() {
        let owner = match receiver {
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
            if let Some(op) = crate::ops::find(&format!("{owner}.{name}")) {
                return crate::method_dispatch::invoke(c, op, receiver.clone(), args);
            }
        }
    }
    crate::method_dispatch::call(c, receiver, name, args)
}
/// Preserve source tuple unpacking, without draining a user iterator.
fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let it = iter::of(c, value)?;
    let first = c.host.next_object(&it)?;
    let second = c.host.next_object(&it)?;
    if first.is_none() || second.is_none() {
        let count = usize::from(first.is_some()) + usize::from(second.is_some());
        return Err(Error::InvalidArgument(format!(
            "not enough values to unpack (expected 2, got {count})"
        ))
        .into());
    }
    if c.host.next_object(&it)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into());
    }
    Ok((first.unwrap(), second.unwrap()))
}
/// `1 / det`: runtime numeric slots or native arithmetic in the determinant's
/// actual coefficient domain, never rational division of a residue's printout.
fn reciprocal(c: &Ctx<'_>, det: &Value) -> Result<Value> {
    let one = Value::int(1);
    if let Some(v) = c.host.binary_operator("/", &one, det)? {
        return Ok(v);
    }
    if let Some((domain, coef)) = crate::elements::element_of(c, det)? {
        let inv = domain
            .exquo(&domain.one(), &coef)
            .map_err(crate::ops::polys::dense::perr)?;
        return Ok(Value::element(&domain, inv));
    }
    if let Some(v) = slot::binary(c, "/", &one, det)? {
        return Ok(v);
    }
    c.host.div(c.core, &one, det)
}
/// `adj * detinv` keeps real runtime/SDK multiplication overrides.
fn multiply(c: &Ctx<'_>, adj: &Value, scalar: Value) -> Result<Value> {
    if let Some(v) = c.host.binary_operator("*", adj, &scalar)? {
        return Ok(v);
    }
    if match &(adj) {
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_polys::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    } {
        return method(c, adj, "scalarmul", vec![scalar]);
    }
    if let Some(v) = slot::binary(c, "*", adj, &scalar)? {
        return Ok(v);
    }
    c.host.mul(c.core, adj, &scalar)
}
/// Source's named exception, with its original argument shape.
fn not_invertible(c: &Ctx<'_>, modulus: &Value) -> Result<NativeError> {
    Ok(NativeError::raised(
        c,
        "sympy.matrices.exceptions",
        "NonInvertibleMatrixError",
        vec![Value::str(&format!(
            "Matrix is not invertible (mod {})",
            c.host.to_str(modulus)?
        ))],
    ))
}
fn inverse(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let square = if !c.host.exports_containers()
        && (matrix_owner::get(&(&this)).is_some()
            || matches!(&this, Value::Expr(e) if bela_matrices::is_matrix(e))
            || matches!(&this, Value::Shared(o) if bela_native_matrix_support::storage::matrix(o)?.is_some()))
    {
        let (r, s) = c.host.matrix_dimensions(&this)?;
        r == s
    } else {
        c.truthy(&attr::get(c, &this, "is_square")?)?
    };
    if !square {
        return Err(NativeError::raised(
            c,
            "sympy.matrices.exceptions",
            "NonSquareMatrixError",
            vec![],
        ));
    }
    let modulus = integer(c, a.value(1))?;
    let domain = field(c, &modulus)?;
    let dm = match method(c, &this, "to_DM", vec![domain.clone()]) {
        Err(e) if catches(c, &e, "CoercionFailed")? => {
            return Err(
                Error::InvalidArgument("inv_mod: matrix entries must be integers".into()).into(),
            );
        }
        other => other?,
    };
    let prime = if let Some(Dom::FF(k)) = bela_native_polys::models::transport::domain(&(&domain))
    {
        c.detached_value(|| k.is_field())?
    } else {
        c.truthy(&attr::get(c, &domain, "is_Field")?)?
    };
    let trivial = c.host.index_integer(&modulus)?.to_big() == num_bigint::BigInt::from(1);
    let inv = if trivial {
        // All integers are equal modulo 1: every matrix is its own inverse.
        dm
    } else if prime {
        match method(c, &dm, "inv", vec![]) {
            Err(e) if catches(c, &e, "DMNonInvertibleMatrixError")? => {
                return Err(not_invertible(c, &modulus)?);
            }
            other => other?,
        }
    } else {
        let (adj, det) = pair(c, &method(c, &dm, "adj_det", vec![])?)?;
        let detinv = match reciprocal(c, &det) {
            Err(e) if catches(c, &e, "NotInvertible")? => {
                return Err(not_invertible(c, &modulus)?);
            }
            other => other?,
        };
        multiply(c, &adj, detinv)?
    };
    method(c, &inv, "to_Matrix", vec![])
}
