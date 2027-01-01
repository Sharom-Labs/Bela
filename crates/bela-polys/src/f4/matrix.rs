//! The Macaulay matrix of one step, and its reduction to echelon form.
//!
//! A reducer is a multiple of a basis polynomial and the only one with its
//! leading monomial. The columns are the leading monomials of the reducers and
//! then the free ones, both in decreasing order. The other rows are reduced one
//! after the other, in a dense vector of accumulators, by the reducers and by
//! the rows before them.

use std::collections::HashSet;

use super::field::Field;
use super::monomials::{Layout, Overflow, Table};
use super::turns;
use crate::domain::{PResult, within_work};

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Row {
    start: usize,
    polynomial: u32,
}

/// Rows as multiples of basis polynomials, whose coefficients they share.
/// The columns are the monomials of `table`, sorted by [`Matrix::sort`].
pub(super) struct Matrix {
    pub(super) table: Table,
    columns: Vec<u32>,
    rows: Vec<Row>,
    /// The reducer with this leading monomial.
    reducer: Vec<u32>,
    lower: Vec<u32>,
    /// The monomials by column.
    order: Vec<u32>,
    /// The first free column.
    free: usize,
}

/// A row of the echelon form: its columns ascend, the first coefficient is 1.
#[derive(Clone, Debug)]
pub(super) struct Reduced<C> {
    pub(super) columns: Vec<u32>,
    pub(super) coefficients: Vec<C>,
}

/// The rows of an echelon form.
pub(super) type Found<C> = Vec<Reduced<C>>;

impl Matrix {
    pub(super) fn new() -> Matrix {
        Matrix {
            table: Table::new(),
            columns: vec![],
            rows: vec![],
            reducer: vec![],
            lower: vec![],
            order: vec![],
            free: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.table.clear();
        self.columns.clear();
        self.rows.clear();
        self.reducer.clear();
        self.lower.clear();
        self.order.clear();
    }

    /// Add `factor` times the polynomial as a row: as the reducer of its
    /// leading monomial if `reduces` and there is none yet.
    pub(super) fn add(
        &mut self,
        layout: &Layout,
        basis: &Table,
        monomials: &[u32],
        polynomial: u32,
        factor: &[u64],
        reduces: bool,
    ) -> Result<(), Overflow> {
        let start = self.columns.len();
        self.table
            .insert_products(layout, factor, basis, monomials, &mut self.columns)?;
        self.reducer.resize(self.table.len(), NONE);
        let row = self.rows.len() as u32;
        self.rows.push(Row { start, polynomial });
        let lead = self.columns[start] as usize;
        if reduces && self.reducer[lead] == NONE {
            self.reducer[lead] = row;
        } else {
            self.lower.push(row);
        }
        Ok(())
    }

    /// Whether a reducer has this leading monomial.
    pub(super) fn has_reducer(&self, monomial: u32) -> bool {
        self.reducer
            .get(monomial as usize)
            .is_some_and(|r| *r != NONE)
    }

    /// Number the columns by decreasing monomial.
    pub(super) fn sort(&mut self, layout: &Layout) {
        let table = &self.table;
        self.reducer.resize(table.len(), NONE);
        let (mut order, mut free): (Vec<u32>, Vec<u32>) =
            (0..table.len() as u32).partition(|&m| self.reducer[m as usize] != NONE);
        order.sort_unstable_by(|&a, &b| table.compare(layout, b, a));
        free.sort_unstable_by(|&a, &b| table.compare(layout, b, a));
        self.free = order.len();
        order.append(&mut free);
        self.order = order;
        let mut column = vec![0; self.order.len()];
        for (i, &m) in self.order.iter().enumerate() {
            column[m as usize] = i as u32;
        }
        for c in &mut self.columns {
            *c = column[*c as usize];
        }
        self.reducer = self
            .order
            .iter()
            .map(|&m| self.reducer[m as usize])
            .collect();
    }

    /// Whether the tails of the lower rows have none of the columns `leads`,
    /// and there are no reducers: the echelon form is what is there already.
    pub(super) fn is_reduced(&self, leads: &HashSet<u32>) -> bool {
        // Only lower rows are left then.
        let starts: HashSet<usize> = self.rows.iter().map(|r| r.start).collect();
        self.free == 0
            && self
                .columns
                .iter()
                .enumerate()
                .all(|(i, c)| starts.contains(&i) || !leads.contains(c))
    }

    /// The polynomial of a row.
    pub(super) fn polynomial(&self, row: u32) -> usize {
        self.rows[row as usize].polynomial as usize
    }

    /// The polynomial of the reducer that leads a column.
    pub(super) fn reducer(&self, column: usize) -> usize {
        self.polynomial(self.reducer[column])
    }

    /// The number of reducers, whose columns come first.
    pub(super) fn reducers(&self) -> usize {
        self.free
    }

    /// Write `row` as a combination of the reducers and of `basis`, which has
    /// the columns `columns`: the factors of the reducers by column, then those
    /// of the basis. `None` when that isn't possible.
    pub(super) fn combination<F: Field>(
        &self,
        field: F,
        polynomials: &[Vec<F::Coef>],
        row: u32,
        columns: &[Vec<u32>],
        basis: &[Vec<F::Coef>],
        dense: &mut Vec<F::Acc>,
    ) -> PResult<Option<Vec<F::Coef>>> {
        turns::charge(2 * self.order.len() * F::COST)?;
        dense.clear();
        dense.resize(self.order.len(), F::Acc::default());
        let row = self.row(row, polynomials);
        for (&c, &a) in row.0.iter().zip(row.1) {
            dense[c as usize] = field.load(a);
        }
        let mut factors = vec![field.element(0); self.free + basis.len()];
        let leads = (0..self.free).chain(columns.iter().map(|c| c[0] as usize));
        for (k, lead) in leads.enumerate() {
            let Some(a) = field.reduce(dense[lead]) else {
                continue;
            };
            factors[k] = a;
            let (at, by) = if k < self.free {
                self.row(self.reducer[k], polynomials)
            } else {
                (&columns[k - self.free][..], &basis[k - self.free][..])
            };
            work::<F>(at.len())?;
            for (&c, &b) in at.iter().zip(by) {
                let x = &mut dense[c as usize];
                *x = field.sub_mul(*x, a, b);
            }
        }
        let zero = dense.iter().all(|x| field.reduce(*x).is_none());
        Ok(zero.then_some(factors))
    }

    /// The monomial of a column.
    pub(super) fn monomial<'a>(&'a self, layout: &Layout, column: u32) -> &'a [u64] {
        self.table.words(layout, self.order[column as usize])
    }

    fn row<'a, C>(&'a self, row: u32, polynomials: &'a [Vec<C>]) -> (&'a [u32], &'a [C]) {
        let Row { start, polynomial } = self.rows[row as usize];
        let coefficients = &polynomials[polynomial as usize];
        (&self.columns[start..][..coefficients.len()], coefficients)
    }

    /// The rows without a pivot of their own.
    pub(super) fn lower(&self) -> &[u32] {
        &self.lower
    }

    /// The rows of the reduced echelon form of the reducers and `rows` that no
    /// reducer leads, by increasing leading monomial, and those of `rows` that
    /// weren't combinations of the ones before them.
    pub(super) fn echelon<F: Field>(
        &self,
        field: F,
        polynomials: &[Vec<F::Coef>],
        rows: &[u32],
    ) -> PResult<(Found<F::Coef>, Vec<u32>)> {
        let mut dense = vec![F::Acc::default(); self.order.len()];
        let mut found: Vec<Reduced<F::Coef>> = vec![];
        let mut leads = vec![NONE; self.order.len()];
        let mut useful = vec![];
        for &r in rows {
            let row = self.row(r, polynomials);
            let new = self.eliminate(field, polynomials, row, &found, &leads, &mut dense)?;
            if let Some(new) = new {
                leads[new.columns[0] as usize] = found.len() as u32;
                found.push(new);
                useful.push(r);
            }
        }
        // The rows reduce each other, the one with the least lead first.
        let mut order: Vec<usize> = (0..found.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(found[i].columns[0]));
        for &i in &order {
            let lead = found[i].columns[0] as usize;
            let tail = &found[i].columns[1..];
            if tail.iter().any(|&c| leads[c as usize] != NONE) {
                leads[lead] = NONE;
                let row = (&found[i].columns[..], &found[i].coefficients[..]);
                let new = self.eliminate(field, polynomials, row, &found, &leads, &mut dense)?;
                found[i] = new.expect("the leading term stays");
                leads[lead] = i as u32;
            }
        }
        found.sort_by_key(|r| std::cmp::Reverse(r.columns[0]));
        Ok((found, useful))
    }

    /// `row` reduced and made monic, or `None` for zero. `dense` is zero
    /// before and after.
    fn eliminate<F: Field>(
        &self,
        field: F,
        polynomials: &[Vec<F::Coef>],
        row: (&[u32], &[F::Coef]),
        found: &[Reduced<F::Coef>],
        leads: &[u32],
        dense: &mut [F::Acc],
    ) -> PResult<Option<Reduced<F::Coef>>> {
        turns::charge(dense.len() * F::COST)?;
        for (&c, &a) in row.0.iter().zip(row.1) {
            dense[c as usize] = field.load(a);
        }
        let mut columns = vec![];
        let mut coefficients = vec![];
        // The columns of reducers come first, also when a free one leads.
        let start = row.0.iter().min().map_or(0, |&c| c as usize);
        for c in start..dense.len() {
            let Some(a) = field.reduce(std::mem::take(&mut dense[c])) else {
                continue;
            };
            let (at, by) = if c < self.free {
                self.row(self.reducer[c], polynomials)
            } else if leads[c] != NONE {
                let r = &found[leads[c] as usize];
                (&r.columns[..], &r.coefficients[..])
            } else {
                columns.push(c as u32);
                coefficients.push(a);
                continue;
            };
            work::<F>(at.len())?;
            for (&c, &b) in at[1..].iter().zip(&by[1..]) {
                let x = &mut dense[c as usize];
                *x = field.sub_mul(*x, a, b);
            }
        }
        let Some(&lead) = coefficients.first() else {
            return Ok(None);
        };
        let scale = field.inverse(lead);
        for a in &mut coefficients {
            *a = field.mul(*a, scale);
        }
        Ok(Some(Reduced {
            columns,
            coefficients,
        }))
    }
}

/// Count the subtraction of a multiple of a row, and stop when asked to.
#[inline]
fn work<F: Field>(terms: usize) -> PResult<()> {
    bela_par::work::charge(1 + terms / 32);
    turns::charge(10 + terms * F::COST)?;
    within_work()
}
