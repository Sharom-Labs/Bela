//! `KroneckerDelta(i, j, delta_range)`
//! (`sympy/functions/special/tensor_functions.py`).

use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

impl Context {
    /// `KroneckerDelta(i, j)`, or with `range` (a `Tuple(lo, hi)`) the
    /// delta over that range of indices.
    pub fn kronecker_delta(&self, i: &Expr, j: &Expr, range: Option<&Expr>) -> Result<Expr> {
        let mut args = vec![i.clone(), j.clone()];
        args.extend(range.cloned());
        self.func(Func::KroneckerDelta, &args)
    }

    /// The second-quantization properties of a `KroneckerDelta` (see
    /// [`kronecker_fermi`]), `None` for another expression.
    pub fn kronecker_fermi_properties(&self, e: &Expr) -> Option<[bool; 6]> {
        match e.node() {
            Node::Func(Func::KroneckerDelta, a) => Some(kronecker_fermi(&a[0], &a[1])),
            _ => None,
        }
    }

    /// `KroneckerDelta.eval(i, j, delta_range)`.
    pub(crate) fn eval_kronecker_delta(
        &self,
        i: &Expr,
        j: &Expr,
        range: Option<&Expr>,
    ) -> Option<Expr> {
        let is_true = |k: Compound, a: Expr, b: &Expr| {
            self.relational(k, &a, b)
                .is_ok_and(|r| matches!(r.node(), Node::Special(Special::True)))
        };
        let zero = self.zero();
        if let Some(r) = range {
            if let [lo, hi] = r.args() {
                if is_true(Compound::StrictGreaterThan, self.sub_(lo, i), &zero)
                    || is_true(Compound::StrictGreaterThan, self.sub_(lo, j), &zero)
                    || is_true(Compound::StrictLessThan, self.sub_(hi, i), &zero)
                    || is_true(Compound::StrictLessThan, self.sub_(hi, j), &zero)
                {
                    return Some(zero);
                }
            }
        }
        let diff = self.sub_(i, j);
        match ask(&diff, Fact::Zero) {
            Some(true) => return Some(self.one()),
            Some(false) => return Some(zero),
            None => {}
        }
        // the indices of second quantization: below and above the Fermi
        // level
        let fermi = |e: &Expr, k: &str| custom_fact(e, k) == Some(true);
        if (fermi(i, "below_fermi") && fermi(j, "above_fermi"))
            || (fermi(j, "below_fermi") && fermi(i, "above_fermi"))
        {
            return Some(zero);
        }
        // The canonical order of the indices.
        if crate::order::sort_key(j) < crate::order::sort_key(i) {
            let mut args = vec![j.clone(), i.clone()];
            args.extend(range.cloned());
            return Some(self.func_(Func::KroneckerDelta, args));
        }
        None
    }
}

/// `e.assumptions0.get(key)` for an assumption outside SymPy's facts
/// (`below_fermi`, ...): only symbols have them.
pub fn custom_fact(e: &Expr, key: &str) -> Option<bool> {
    let Node::Symbol(s) = e.node() else {
        return None;
    };
    s.custom_assumptions()
        .iter()
        .find(|(k, _)| &**k == key)
        .map(|(_, v)| *v)
}

/// The second-quantization properties of `KroneckerDelta(i, j)` (from the
/// `below_fermi`/`above_fermi` assumptions of its indices):
/// `is_above_fermi`, `is_below_fermi`, `is_only_above_fermi`,
/// `is_only_below_fermi`, `indices_contain_equal_information` and whether
/// the second index is the preferred one (`_get_preferred_index`).
pub fn kronecker_fermi(i: &Expr, j: &Expr) -> [bool; 6] {
    let f = |e: &Expr, k: &str| custom_fact(e, k) == Some(true);
    let above = !(f(i, "below_fermi") || f(j, "below_fermi"));
    let below = !(f(i, "above_fermi") || f(j, "above_fermi"));
    let only_above = f(i, "above_fermi") || f(j, "above_fermi");
    let only_below = f(i, "below_fermi") || f(j, "below_fermi");
    let equal = (f(i, "below_fermi") && f(j, "below_fermi"))
        || (f(i, "above_fermi") && f(j, "above_fermi"))
        || (below && above);
    let second = if !above {
        !f(i, "below_fermi")
    } else if !below {
        !f(i, "above_fermi")
    } else {
        false
    };
    [above, below, only_above, only_below, equal, second]
}
