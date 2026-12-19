//! Hash transport for source dictionaries and retained intrinsic polynomials.
use crate::op::{Ty, pos};
use crate::{Op, Value};
use std::hash::{Hash, Hasher};
use bela_polys::domain::Coef;

pub static HASH: Op = Op::method(
    "PolyElement.__hash__",
    "sympy.polys.rings.PolyElement.__hash__",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        if super::slim_po3_publish::source_instance(c, &a.value(0))? {
            let operation = &crate::ops::polys::sparse_element_general14::POLYELEMENT_DUNDER_HASH;
            return operation.run(c, a);
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        match super::slim_po3_sparse::carrier(c, &a.value(0))? {
            Some((_, Coef::Poly(poly))) => poly.hash(&mut hash),
            Some((_, Coef::BigPoly(poly))) => poly.hash(&mut hash),
            _ => return Err(bela_core::Error::Type("expected a PolyElement".into()).into()),
        }
        // Match the retained PyO3 hash slot's wrapping conversion to Py_hash_t.
        let hash = hash.finish() as isize;
        Ok(Value::int(if hash == -1 { -2 } else { hash as i64 }))
    },
)
.cached_hash("_hash")
.with_object_program(&crate::ops::polys::sparse_element_general14::HASH_PROGRAM)
.borrow_objects();
/// Keep the retained intrinsic fraction slot's exact hash sequence while the
/// source family uses its live fields and cached source hash program.
pub static FRACTION_HASH: Op = Op::method(
    "FracElement.__hash__",
    "sympy.polys.fields.FracElement.__hash__",
    "FracElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        if super::slim_po3_publish::source_instance(c, &this)? {
            return crate::ops::polys::fraction_element_general14::FRACELEMENT_DUNDER_HASH
                .run(c, a);
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        match super::slim_po3_sparse::carrier(c, &this)? {
            Some((_, Coef::Frac(fraction))) => {
                fraction.numer.ring.hash(&mut hash);
                fraction.numer.hash(&mut hash);
                fraction.denom.hash(&mut hash);
            }
            Some((_, Coef::BigFrac(fraction))) => {
                fraction.numer.ring.hash(&mut hash);
                fraction.numer.hash(&mut hash);
                fraction.denom.hash(&mut hash);
            }
            _ => return Err(bela_core::Error::Type("expected a FracElement".into()).into()),
        }
        let hash = hash.finish() as isize;
        Ok(Value::int(if hash == -1 { -2 } else { hash as i64 }))
    },
)
.borrow_objects();
crate::register_ops! { HASH, FRACTION_HASH }
