//! Shared parser for same-point value and slope data.

use super::util::*;
use crate::Result;
use crate::expr::{Context, Expr};

/// Recognize exactly a value and first derivative at a common finite point.
#[doc(hidden)]
pub fn second_order_initial_data(
    c: &Context,
    f: &Expr,
    x: &Expr,
    ics: &[(Expr, Expr)],
) -> Result<Option<(Expr, Expr, Expr)>> {
    use crate::expr::Compound;
    let derivative = diff(c, f, x)?;
    let mut data = [None, None];
    for (condition, value) in ics {
        let (index, point) = if is_applied_undef(condition)
            && head(condition) == head(f)
            && condition.args().len() == 1
        {
            (0, &condition.args()[0])
        } else if is_kind(condition, Compound::Subs) {
            let args = condition.args();
            if args[0] != derivative
                || args[1].args() != std::slice::from_ref(x)
                || args[2].args().len() != 1
            {
                return Ok(None);
            }
            (1, &args[2].args()[0])
        } else {
            return Ok(None);
        };
        if data[index].is_some()
            || has(point, x)
            || has(value, x)
            || crate::assume::facts(point).finite() != Some(true)
            || has_infinity(value)
        {
            return Ok(None);
        }
        data[index] = Some((point.clone(), value.clone()));
    }
    match data {
        [Some((point, value)), Some((point2, slope))] if point == point2 => {
            Ok(Some((point, value, slope)))
        }
        _ => Ok(None),
    }
}
