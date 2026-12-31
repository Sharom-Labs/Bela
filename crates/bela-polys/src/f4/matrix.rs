//! The Macaulay matrix of one step, and its reduction to echelon form.
//!
//! A reducer is a multiple of a basis polynomial and the only one with its
//! leading monomial. The columns are the leading monomials of the reducers and
//! then the free ones, both in decreasing order. The other rows are reduced one
//! after the other, in a dense vector of accumulators, by the reducers and by
//! the rows before them.

use super::field::Field;
use super::monomials::{Layout, Overflow, Table};
use crate::domain::{PResult, within_work};

/// A polynomial with leading coefficient 1, its monomials in decreasing
/// order in the basis's table.
#[derive(Clone, Debug)]
pub(super) struct Poly<C> {
    pub(super) monomials: Vec<u32>,
    pub(super) coefficients: Vec<C>,
}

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
    pub(super) fn add<C>(
        &mut self,
        layout: &Layout,
        basis: &Table,
        polynomials: &[Poly<C>],
        polynomial: u32,
        factor: &[u64],
        reduces: bool,
    ) -> Result<(), Overflow> {
        let start = self.columns.len();
        self.table.insert_products(
            layout,
            factor,
            basis,
            &polynomials[polynomial as usize].monomials,
            &mut self.columns,
        )?;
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
    fn sort(&mut self, layout: &Layout) {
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

    /// The monomial of a column.
    pub(super) fn monomial<'a>(&'a self, layout: &Layout, column: u32) -> &'a [u64] {
        self.table.words(layout, self.order[column as usize])
    }

    fn row<'a, C>(&'a self, row: u32, polynomials: &'a [Poly<C>]) -> (&'a [u32], &'a [C]) {
        let Row { start, polynomial } = self.rows[row as usize];
        let coefficients = &polynomials[polynomial as usize].coefficients;
        (&self.columns[start..][..coefficients.len()], coefficients)
    }

    /// The nonzero rows of the reduced echelon form that no reducer leads, by
    /// increasing leading monomial.
    pub(super) fn reduce<F: Field>(
        &mut self,
        field: F,
        layout: &Layout,
        polynomials: &[Poly<F::Coef>],
    ) -> PResult<Vec<Reduced<F::Coef>>> {
        self.sort(layout);
        let mut dense = vec![F::Acc::default(); self.order.len()];
        let mut found: Vec<Reduced<F::Coef>> = vec![];
        let mut leads = vec![NONE; self.order.len()];
        for &r in &self.lower {
            let row = self.row(r, polynomials);
            let new = self.eliminate(field, polynomials, row, &found, &leads, &mut dense)?;
            if let Some(new) = new {
                leads[new.columns[0] as usize] = found.len() as u32;
                found.push(new);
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
        Ok(found)
    }

    /// `row` reduced and made monic, or `None` for zero. `dense` is zero
    /// before and after.
    fn eliminate<F: Field>(
        &self,
        field: F,
        polynomials: &[Poly<F::Coef>],
        row: (&[u32], &[F::Coef]),
        found: &[Reduced<F::Coef>],
        leads: &[u32],
        dense: &mut [F::Acc],
    ) -> PResult<Option<Reduced<F::Coef>>> {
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
            work(at.len())?;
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
fn work(terms: usize) -> PResult<()> {
    bela_par::work::charge(1 + terms / 32);
    within_work()
}
