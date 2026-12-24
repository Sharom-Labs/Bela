//! The range of a continuous function on an interval from its extreme values.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Context, Expr, Func};

/// The interval between the smallest and the largest of `values`. Each comes
/// with whether the function takes it: a limit at an open end may be missed,
/// but not when another point has the same value. `None` when it can't be told
/// whether two of them are the same.
pub(crate) fn interval_between(c: &Context, values: &[(Expr, bool)]) -> Result<Option<Expr>> {
    let all: Vec<Expr> = values.iter().map(|(v, _)| v.clone()).collect();
    let is_attained = |bound: &Expr| -> Result<Option<bool>> {
        let mut known = true;
        for (value, attained) in values {
            if !attained {
                continue;
            }
            if value == bound {
                return Ok(Some(true));
            }
            if crate::assume::facts(value).finite() == Some(false)
                || crate::assume::facts(bound).finite() == Some(false)
            {
                continue;
            }
            match c.vanishes(&c.sub(value, bound)?)? {
                Some(true) => return Ok(Some(true)),
                Some(false) => {}
                None => known = false,
            }
        }
        Ok(known.then_some(false))
    };
    let (low, high) = (c.func(Func::Min, &all)?, c.func(Func::Max, &all)?);
    let (Some(from), Some(to)) = (is_attained(&low)?, is_attained(&high)?) else {
        return Ok(None);
    };
    c.interval(&low, &high, !from, !to).map(Some)
}
