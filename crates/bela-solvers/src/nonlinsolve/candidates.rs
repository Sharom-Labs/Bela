//! The solutions `solveset` gives for one unknown of an equation, as
//! candidate values with the conditions they carry.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::periods::{Period, open_image};
use crate::Context;
use crate::error::Result;
use crate::expr::{Compound, Expr};
use crate::set_node::{is_false, is_finiteset, is_set, is_true, set_kind};

/// One value (or an opaque set of values) of the unknown.
#[derive(Clone)]
pub(crate) struct Candidate {
    pub value: Expr,
    pub periods: Vec<Period>,
    /// Conditions on the other unknowns and the parameters.
    pub conditions: Vec<Expr>,
    /// Sets the value must not lie in.
    pub excluded: Vec<Expr>,
    /// Sets the value must lie in.
    pub within: Vec<Expr>,
}

/// What an equation says about one unknown. No candidate and `complete`:
/// there is no solution. Not `complete`: some or all solutions are missing.
pub(crate) struct Candidates {
    pub values: Vec<Candidate>,
    pub complete: bool,
}

impl Candidates {
    pub(crate) fn single(value: Expr) -> Self {
        Self {
            values: vec![plain(value, vec![])],
            complete: true,
        }
    }

    pub fn has_conditions(&self) -> bool {
        self.values.iter().any(|v| !v.conditions.is_empty())
    }
}

fn is_whole_line_or_plane(set: &Expr) -> bool {
    matches!(set_kind(set), Some(Compound::Reals | Compound::Complexes))
}

/// Read a solution set for `symbol`.
pub(crate) fn candidates(c: &Context, set: &Expr, symbol: &Expr) -> Result<Candidates> {
    let mut out = Candidates {
        values: vec![],
        complete: true,
    };
    match set_kind(set) {
        Some(Compound::EmptySet) => {}
        Some(Compound::Union) => {
            for part in set.args() {
                let part = candidates(c, part, symbol)?;
                out.values.extend(part.values);
                out.complete &= part.complete;
            }
        }
        Some(Compound::ConditionSet) => {
            let [variable, condition, base] = set.args() else {
                unreachable!("a ConditionSet has three arguments")
            };
            if is_whole_line_or_plane(base) {
                out.complete = false;
                return Ok(out);
            }
            out = candidates(c, base, symbol)?;
            let mut kept = vec![];
            for mut value in out.values {
                let condition = c.subs(condition, variable, &value.value)?;
                if is_false(&condition) {
                    continue;
                }
                if !is_true(&condition) {
                    value.conditions.push(condition);
                }
                kept.push(value);
            }
            out.values = kept;
        }
        Some(Compound::Complement) => {
            out = candidates(c, &set.args()[0], symbol)?;
            for value in &mut out.values {
                value.excluded.push(set.args()[1].clone());
            }
        }
        Some(Compound::Intersection) => {
            let mut parts = set.args().to_vec();
            let solutions = parts
                .iter()
                .position(|p| {
                    is_finiteset(p)
                        || matches!(
                            set_kind(p),
                            Some(Compound::ImageSet | Compound::Union | Compound::ConditionSet)
                        )
                })
                .unwrap_or(parts.len() - 1);
            let solutions = parts.remove(solutions);
            out = candidates(c, &solutions, symbol)?;
            // A complex value of an equation solved over the reals still
            // solves it.
            parts.retain(|p| !is_whole_line_or_plane(p));
            for value in &mut out.values {
                value.within.extend(parts.iter().cloned());
            }
        }
        _ if is_finiteset(set) => {
            for element in c.elements(set).to_vec() {
                if is_set(&element) {
                    let part = candidates(c, &element, symbol)?;
                    out.values.extend(part.values);
                    out.complete &= part.complete;
                } else {
                    out.values.push(plain(element, vec![]));
                }
            }
        }
        _ => match open_image(c, set)? {
            Some((value, periods)) => out.values.push(plain(value, periods)),
            None => out.values.push(plain(set.clone(), vec![])),
        },
    }
    Ok(out)
}

fn plain(value: Expr, periods: Vec<Period>) -> Candidate {
    Candidate {
        value,
        periods,
        conditions: vec![],
        excluded: vec![],
        within: vec![],
    }
}
