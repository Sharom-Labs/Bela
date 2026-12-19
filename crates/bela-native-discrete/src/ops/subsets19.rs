//! The k-subset stream, using the existing combinations kernel.
use crate::object::{base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_combinatorics::iterables::arrangements::Combinations;
use bela_core::Error;

pub static KSUBSETS: Op = Op::function(
    "ksubsets",
    "sympy.combinatorics.subsets.ksubsets",
    &[pos("superset", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    |c, a| {
        base::call_global(
            c,
            "sympy.combinatorics.subsets",
            "combinations",
            vec![a.value(0), a.value(1)],
            vec![],
            combinations,
        )
    },
)
.borrow_objects();

// itertools is an interpreter primitive, not a frontend mathematical body.
// Without a runtime the existing mathematical combinations iterator owns the
// pool once and emits tuples lazily, including duplicates by position.
pub fn combinations(c: &Ctx<'_>, args: Vec<Value>) -> Result<Value> {
    let r =
        c.host.index_integer(&args[1])?.to_i64().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?;
    let pool = iter::items(c, &args[0])?;
    if r < 0 {
        return Err(Error::InvalidArgument("r must be non-negative".into()).into());
    }
    if r as u64 > pool.len() as u64 {
        // CPython still allocates its index buffer for an empty stream.
        // Reserve without initializing: enormous r must raise MemoryError,
        // not silently become empty (and must never trigger Rust's OOM abort).
        Vec::<usize>::new()
            .try_reserve_exact(r as usize)
            .map_err(|_| crate::NativeError::Memory)?;
        return Ok(Value::iter(|| Ok(None)));
    }
    let mut indices = Combinations::new(pool.len(), r as usize);
    Ok(Value::iter(move || {
        Ok(indices
            .next()
            .map(|p| Value::Tuple(p.into_iter().map(|i| pool[i].clone()).collect())))
    }))
}
crate::register_ops! { KSUBSETS, }
