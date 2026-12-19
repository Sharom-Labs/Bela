//! Independent closed-data decisions for strategic tree traversal.
//! Typed retained values are projected without host protocols or lazy-frame
//! emulation. No lock is acquired; destruction keeps the source ordering.
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Items, Result, Value};
use bela_core::Error;

/// None means retain the original expression without rebuilding it.
/// If every argument is an identity, retain the first, as the source does.
pub fn remove_identities<T: Clone>(arguments: &mut Vec<T>, identities: &[bool]) -> Option<Vec<T>> {
    let count = identities.iter().filter(|&&identity| identity).count();
    if count == 0 {
        None
    } else if count == identities.len() {
        // Keep the original vector alive across reconstruction, exactly as
        // the source does in this branch. Arbitrary T may own finalizers.
        Some(vec![arguments[0].clone()])
    } else {
        // Consume and drop removed values before reconstruction, in order.
        Some(
            std::mem::take(arguments)
                .into_iter()
                .zip(identities.iter().copied())
                .filter(|(_, identity)| !identity)
                .map(|(argument, _)| argument)
                .collect(),
        )
    }
}

pub fn identity_positions(identities: &[bool]) -> Option<Vec<usize>> {
    let mut positions = (0..identities.len()).collect();
    remove_identities(&mut positions, identities)
}

/// Advance the existing product state, last coordinate fastest. Taking a
/// closed-data size accessor avoids allocating a dimension vector per yield.
pub fn advance_product(index: &mut Option<Vec<usize>>, size: impl Fn(usize) -> usize) {
    let Some(at) = index.as_mut() else { return };
    let mut position = at.len();
    loop {
        if position == 0 {
            *index = None;
            break;
        }
        position -= 1;
        at[position] += 1;
        if at[position] < size(position) {
            break;
        }
        at[position] = 0;
    }
}

fn sequence(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    match c.items(value)? {
        Some(Items::Sequence(values)) => Ok(values),
        _ => Err(Error::Type("expected a sequence".into()).into()),
    }
}
fn indices(c: &Ctx<'_>, value: &Value) -> Result<Vec<usize>> {
    sequence(c, value)?
        .iter()
        .map(|value| {
            let value = c.index(value, "index")?;
            usize::try_from(value)
                .map_err(|_| Error::InvalidArgument("negative product index".into()).into())
        })
        .collect()
}
fn positions_value(value: Option<Vec<usize>>) -> Value {
    value.map_or(Value::None, |values| {
        Value::Tuple(
            values
                .into_iter()
                .map(|value| Value::int(value as i64))
                .collect(),
        )
    })
}

pub static IDENTITIES: Op = Op::function(
    "_r1_identity_positions",
    "sympy_bela._runtime.r1_identity_positions",
    &[pos("identities", Ty::Any)],
    Ty::Any,
    |c, args| {
        let values = sequence(c, &args.value(0))?;
        let flags = values
            .iter()
            .map(|value| c.host.strict_bool(value, "identity"))
            .collect::<Result<Vec<_>>>()?;
        Ok(positions_value(identity_positions(&flags)))
    },
);
pub static PRODUCT: Op = Op::function(
    "_r1_product_advance",
    "sympy_bela._runtime.r1_product_advance",
    &[pos("index", Ty::Any), pos("sizes", Ty::Any)],
    Ty::Any,
    |c, args| {
        let sizes = indices(c, &args.value(1))?;
        let mut index = if args.value(0).is_none() {
            None
        } else {
            Some(indices(c, &args.value(0))?)
        };
        if let Some(at) = &index {
            if at.len() != sizes.len() || at.iter().zip(&sizes).any(|(&index, &size)| index >= size)
            {
                return Err(Error::InvalidArgument("invalid product index".into()).into());
            }
        }
        advance_product(&mut index, |position| sizes[position]);
        Ok(positions_value(index))
    },
);
crate::register_ops! { IDENTITIES, PRODUCT, }
