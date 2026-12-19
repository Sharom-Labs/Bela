//! Native object-key hashing; polynomial compatibility stays with N16.
use crate::{NativeError, Result, Value};
use bela_core::Error;

pub mod numeric;

/// Hashing of native values for the native runtime's object cache.
/// Explicit numbers use Python numeric keys. Root objects hash their
/// canonical PurePoly form.
/// Runtime strings use the installed hash or seed zero without Python.
pub fn hash_value(value: &Value) -> Result<i64> {
    use num_traits::ToPrimitive;
    use bela_core::python_hash::{string_hash, tuple_hash_values};
    Ok(match value {
        Value::Bool(b) => i64::from(*b),
        Value::Int(i) => {
            let modulus = num_bigint::BigInt::from((1_u64 << 61) - 1);
            let h = (i.to_big() % modulus)
                .to_i64()
                .expect("integer hash residue");
            if h == -1 { -2 } else { h }
        }
        Value::Str(s) => string_hash(s),
        Value::Float(value) => crate::context::hashing::float(*value),

        Value::Expr(e) => {
            if let Some(hash) = numeric::key_hash(e) {
                return Ok(hash);
            }
            if let Some(hash) = expression_hash().and_then(|hash| hash(e)) {
                return Ok(hash);
            }
            let h = e.structural_hash() as i64;
            if h == -1 { -2 } else { h }
        }
        Value::Tuple(values) => {
            tuple_hash_values(values.iter().map(hash_value).collect::<Result<Vec<_>>>()?)
        }
        // Existing immutable mathematical ring storage has the same intrinsic
        // hash as its adapter primitive. General source owners still dispatch
        // their actual __hash__ in object::key before reaching this codec.
        Value::Payload(_) => {
            return crate::payload::hash(&crate::protocols::native_ctx(), value).unwrap_or_else(
                || {
                    Err(NativeError::Core(Error::Unsupported(format!(
                        "hashing native {} values",
                        value.builtin_type_name().unwrap_or("object")
                    ))))
                },
            );
        }
        Value::List(_) | Value::Dict(_) | Value::Set(_) => {
            return Err(NativeError::Core(Error::Type(format!(
                "unhashable type: '{}'",
                value.builtin_type_name().expect("a container")
            ))));
        }
        _ => {
            return Err(NativeError::Core(Error::Unsupported(format!(
                "hashing native {} values",
                value.builtin_type_name().unwrap_or("object")
            ))));
        }
    })
}

/// The existing optional expression canonicalization policy. Registration is
/// resolved once; no registry traversal or owner classification occurs per
/// expression, and the core construction kernel is unchanged.
pub struct ExpressionHash(pub fn(&bela_core::Expr) -> Option<i64>);
fn expression_hash() -> Option<fn(&bela_core::Expr) -> Option<i64>> {
    static HASH: std::sync::OnceLock<Option<fn(&bela_core::Expr) -> Option<i64>>> =
        std::sync::OnceLock::new();
    *HASH.get_or_init(|| {
        let mut owners = crate::registry::services::<ExpressionHash>();
        let hash = owners.next().map(|owner| owner.0);
        assert!(
            owners.next().is_none(),
            "duplicate expression canonical hash policy"
        );
        hash
    })
}
