//! What one file may cost, for the writer and the reader alike.
//!
//! These limits may be raised, never lowered: a file inside them must stay
//! readable.

use std::collections::{HashMap, HashSet};

use bela_core::{Compound, Expr};

use crate::error::{Error, Result};

/// The most cells of sparse matrices, and coefficients of dense polynomials,
/// zeros included: both can take far more memory than they have bytes.
const CELLS: u64 = 1 << 24;

/// The most nodes that the engine may walk while it interns the nodes of a
/// file whose classes look at their whole content (see [`Budget::walk`]).
const WALKED: u64 = 1 << 22;

/// How deep polynomial rings and fraction fields may be nested.
pub(crate) const DOMAINS: usize = 8;

/// The most generators of a `Poly`: its dense form nests once for each.
pub(crate) const GENERATORS: usize = 1000;

/// How deep Python containers may be nested: they are dropped, compared, and
/// converted recursively.
pub const CONTAINERS: usize = 1000;

pub(crate) fn check_containers(depth: usize) -> Result<()> {
    if depth > CONTAINERS {
        return Err(Error::Limit(format!(
            "a file cannot hold more than {CONTAINERS} containers inside each other"
        )));
    }
    Ok(())
}

/// How many different nodes may share a slot of a hash table.
pub(crate) const PER_SLOT: usize = 1000;

/// The longest numerator and denominator, in bits, that are checked for a
/// common factor: the check takes quadratic time.
pub(crate) const REDUCED_BITS: u64 = 8 * 4096;

/// What is left of the limits.
pub(crate) struct Budget {
    cells: u64,
    walked: u64,
}

impl Budget {
    pub fn new() -> Self {
        Budget {
            cells: CELLS,
            walked: WALKED,
        }
    }

    #[cfg(test)]
    pub fn of(cells: u64, walked: u64) -> Self {
        Budget { cells, walked }
    }

    pub fn cells(&mut self, n: u64) -> Result<()> {
        take(&mut self.cells, n, || {
            format!("more than {CELLS} cells of sparse matrices and polynomials")
        })
    }

    pub fn walk(&mut self, n: u64) -> Result<()> {
        take(&mut self.walked, n, || {
            "too many large sums, products, and integrals inside each other".into()
        })
    }
}

/// Pay for interning `e`, if its class makes the engine walk everything
/// below it.
pub(crate) fn charge_interning(budget: &mut Budget, class: Compound, args: &[Expr]) -> Result<()> {
    if !matches!(
        class,
        Compound::Sum
            | Compound::Product
            | Compound::Integral
            | Compound::NonElementaryIntegral
            | Compound::RootSum
    ) {
        return Ok(());
    }
    let mut seen = HashSet::new();
    let mut stack: Vec<&Expr> = args.iter().collect();
    while let Some(e) = stack.pop() {
        if seen.insert(e.id()) {
            budget.walk(1)?;
            stack.extend(e.args());
        }
    }
    Ok(())
}

/// The hashes of the expressions of a file. The engine's hash has no secret,
/// so that a file can be made whose expressions all have the same one.
pub(crate) struct Hashes {
    slots: Vec<u16>,
    first: HashMap<u64, Expr>,
    colliding: usize,
}

impl Hashes {
    pub fn new(nodes: usize) -> Self {
        Hashes {
            slots: vec![0; nodes.next_power_of_two()],
            first: HashMap::new(),
            colliding: 0,
        }
    }

    /// Count a node. Not every one is a new expression, but a file has no
    /// reason to repeat one a thousand times.
    pub fn add(&mut self, e: &Expr) -> Result<()> {
        let hash = e.structural_hash();
        let first = self.first.entry(hash).or_insert_with(|| e.clone());
        // Equal expressions share a hash by right.
        self.colliding += usize::from(*first != *e);
        let mask = self.slots.len() as u64 - 1;
        let slot = &mut self.slots[(hash & mask) as usize];
        *slot = slot.saturating_add(1);
        if usize::from(*slot) > PER_SLOT || self.colliding > PER_SLOT {
            return Err(Error::Limit(
                "a file cannot hold so many expressions with the same hash".into(),
            ));
        }
        Ok(())
    }
}

fn take(left: &mut u64, n: u64, what: impl FnOnce() -> String) -> Result<()> {
    *left = left
        .checked_sub(n)
        .ok_or_else(|| Error::Limit(format!("a file cannot hold {}", what())))?;
    Ok(())
}

/// The coefficients, zeros included, of a dense polynomial with these
/// exponents, in decreasing order: the lengths of its nested lists.
pub(crate) fn dense_length(exponents: &[&[u64]]) -> u64 {
    let mut total = 0u64;
    let mut groups = vec![(0, exponents)];
    while let Some((variable, group)) = groups.pop() {
        let Some(highest) = group.first().and_then(|e| e.get(variable)) else {
            continue;
        };
        total = total.saturating_add(highest.saturating_add(1));
        groups.extend(
            group
                .chunk_by(|a, b| a[variable] == b[variable])
                .map(|same| (variable + 1, same)),
        );
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_lengths_count_every_list() {
        assert_eq!(dense_length(&[]), 0);
        assert_eq!(dense_length(&[&[4], &[0]]), 5);
        // x^2*y + y^3 - 2: three in x, then two in y at x^2 and four at x^0.
        assert_eq!(dense_length(&[&[2, 1], &[0, 3], &[0, 0]]), 9);
        assert_eq!(dense_length(&[&[u64::MAX]]), u64::MAX);
    }

    #[test]
    fn a_budget_is_shared_and_runs_out() {
        let mut budget = Budget::new();
        budget.cells(CELLS - 1).unwrap();
        budget.cells(1).unwrap();
        assert!(matches!(budget.cells(1), Err(Error::Limit(_))));
        budget.walk(WALKED).unwrap();
        assert!(budget.walk(1).is_err());
    }

    #[test]
    fn too_many_nodes_in_one_slot_are_refused() {
        let c = bela_core::Context::new();
        let mut hashes = Hashes::new(1);
        for i in 0..PER_SLOT {
            hashes.add(&c.symbol(&format!("x{i}"))).unwrap();
        }
        let error = hashes.add(&c.symbol("y")).unwrap_err();
        assert!(matches!(error, Error::Limit(_)), "{error}");
    }
}
