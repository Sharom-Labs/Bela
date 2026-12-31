//! The steps of the algorithm: selection, symbolic preprocessing, reduction,
//! and the reduced basis at the end.

use super::Terms;
use super::field::Field;
use super::matrix::{Matrix, Poly, Reduced};
use super::monomials::{Layout, Overflow, Table};
use super::pairs::{Lead, Pairs, compare_turn};
use crate::domain::{PResult, PolyError, within_work};

/// Why a computation ended early.
pub(super) enum Failure {
    /// An exponent outgrew the packing.
    Overflow,
    /// The user or the work limit stopped it.
    Stopped(PolyError),
}

impl From<Overflow> for Failure {
    fn from(_: Overflow) -> Failure {
        Failure::Overflow
    }
}

impl From<PolyError> for Failure {
    fn from(e: PolyError) -> Failure {
        Failure::Stopped(e)
    }
}

struct Engine<F: Field> {
    field: F,
    layout: Layout,
    /// The monomials of the polynomials.
    table: Table,
    polynomials: Vec<Poly<F::Coef>>,
    leads: Vec<Lead>,
    /// The polynomials whose leading monomial no later one divides, the
    /// shortest first, and their packed leading monomials.
    active: Vec<u32>,
    active_words: Vec<u64>,
    pairs: Pairs,
}

/// The reduced basis by decreasing leading monomial, its terms too.
pub(super) fn basis<F: Field>(
    field: F,
    layout: &Layout,
    polys: &[Terms],
) -> Result<Vec<Terms>, Failure> {
    let mut engine = Engine {
        field,
        layout: layout.clone(),
        table: Table::new(),
        polynomials: vec![],
        leads: vec![],
        active: vec![],
        active_words: vec![],
        pairs: Pairs::new(),
    };
    if engine.complete(polys)? {
        return Ok(vec![vec![(vec![0; layout.variables], 1)]]);
    }
    engine.reduced()
}

impl<F: Field> Engine<F> {
    /// Extend the ideal's generators to a Groebner basis. Whether the ideal
    /// is the whole ring.
    fn complete(&mut self, polys: &[Terms]) -> Result<bool, Failure> {
        let mut inputs = vec![];
        for p in polys.iter().filter(|p| !p.is_empty()) {
            inputs.push(self.input(p)?);
        }
        let layout = self.layout.clone();
        let turn_of = |a: &Lead, b: &Lead| compare_turn(&layout, a.view(), b.view());
        inputs.sort_by(|a, b| turn_of(&b.0, &a.0));
        let mut matrix = Matrix::new();
        loop {
            within_work()?;
            // An input counts as a pair whose lcm is its leading monomial.
            let mut turn = self.pairs.next(&self.layout);
            if let Some((input, _)) = inputs.last()
                && turn.as_ref().is_none_or(|t| turn_of(input, t).is_lt())
            {
                turn = Some(input.clone());
            }
            let Some(turn) = turn else {
                return Ok(false);
            };
            matrix.clear();
            self.add_pairs(&mut matrix, &turn)?;
            let first = self.polynomials.len();
            while inputs
                .last()
                .is_some_and(|(lead, _)| turn_of(lead, &turn).is_eq())
            {
                self.polynomials
                    .extend(inputs.pop().map(|(_, input)| input));
            }
            let one = vec![0; self.layout.words];
            for i in first..self.polynomials.len() {
                self.add_row(&mut matrix, i as u32, &one, false)?;
            }
            self.preprocess(&mut matrix, |_| false)?;
            let found = matrix.reduce(self.field, &self.layout, &self.polynomials)?;
            self.polynomials.truncate(first);
            for r in found {
                if self.insert(&matrix, r)? {
                    return Ok(true);
                }
            }
        }
    }

    fn input(&mut self, terms: &Terms) -> Result<(Lead, Poly<F::Coef>), Overflow> {
        let mut sorted = vec![];
        let mut words = vec![];
        for (m, c) in terms {
            words.clear();
            self.layout.pack(m, &mut words)?;
            sorted.push((
                self.table.insert(&self.layout, &words),
                self.field.element(*c),
            ));
        }
        sorted.sort_by(|a, b| self.table.compare(&self.layout, b.0, a.0));
        let scale = self.field.inverse(sorted[0].1);
        let poly = Poly {
            monomials: sorted.iter().map(|t| t.0).collect(),
            coefficients: sorted.iter().map(|t| self.field.mul(t.1, scale)).collect(),
        };
        let lead = Lead {
            words: self.table.words(&self.layout, sorted[0].0).to_vec(),
            degree: self.table.degree(sorted[0].0),
        };
        Ok((lead, poly))
    }

    fn add_row(
        &self,
        matrix: &mut Matrix,
        polynomial: u32,
        factor: &[u64],
        reduces: bool,
    ) -> Result<(), Overflow> {
        matrix.add(
            &self.layout,
            &self.table,
            &self.polynomials,
            polynomial,
            factor,
            reduces,
        )
    }

    /// The rows of the pairs whose turn it is. For each lcm the multiples of
    /// the polynomials with a pair, one of them as the reducer of the others.
    fn add_pairs(&mut self, matrix: &mut Matrix, turn: &Lead) -> Result<(), Overflow> {
        let pairs = self.pairs.take(&self.layout, turn);
        for group in pairs.chunk_by(|a, b| a.lcm == b.lcm) {
            let mut members: Vec<u32> = group.iter().flat_map(|p| [p.first, p.second]).collect();
            members.sort_unstable();
            members.dedup();
            let lcm = self.pairs.lcms.words(&self.layout, group[0].lcm);
            members.sort_by_key(|&i| self.polynomials[i as usize].monomials.len());
            for i in members {
                let factor: Vec<u64> = lcm
                    .iter()
                    .zip(&self.leads[i as usize].words)
                    .map(|(a, b)| a - b)
                    .collect();
                self.add_row(matrix, i, &factor, true)?;
            }
        }
        Ok(())
    }

    /// Add a reducer for each monomial of the matrix that a leading monomial
    /// of the basis divides, except where `skip`.
    fn preprocess(
        &self,
        matrix: &mut Matrix,
        skip: impl Fn(&[u64]) -> bool,
    ) -> Result<(), Failure> {
        let size = self.layout.words;
        let mut factor = vec![0; size];
        let mut next = 0;
        while next < matrix.table.len() as u32 {
            let monomial = next;
            next += 1;
            if matrix.has_reducer(monomial) {
                continue;
            }
            let words = matrix.table.words(&self.layout, monomial);
            let Some(k) = self
                .active_words
                .chunks_exact(size)
                .position(|lead| self.layout.divides(lead, words))
            else {
                continue;
            };
            if skip(words) {
                continue;
            }
            for (f, (a, b)) in factor
                .iter_mut()
                .zip(words.iter().zip(&self.active_words[k * size..]))
            {
                *f = a - b;
            }
            within_work()?;
            let polynomial = self.active[k];
            bela_par::work::charge(1 + self.polynomials[polynomial as usize].monomials.len() / 8);
            self.add_row(matrix, polynomial, &factor, true)?;
        }
        Ok(())
    }

    /// Add a row of the echelon form to the basis. Whether it is a constant.
    fn insert(&mut self, matrix: &Matrix, row: Reduced<F::Coef>) -> Result<bool, Failure> {
        within_work()?;
        let monomials: Vec<u32> = row
            .columns
            .iter()
            .map(|&c| {
                self.table
                    .insert(&self.layout, matrix.monomial(&self.layout, c))
            })
            .collect();
        let words = self.table.words(&self.layout, monomials[0]).to_vec();
        let degree = self.table.degree(monomials[0]);
        if degree == 0 {
            return Ok(true);
        }
        let new = self.polynomials.len() as u32;
        self.polynomials.push(Poly {
            monomials,
            coefficients: row.coefficients,
        });
        self.leads.push(Lead { words, degree });
        self.pairs
            .update(&self.layout, &self.leads, &self.active, new);
        let lead = &self.leads[new as usize].words;
        let (layout, leads) = (&self.layout, &self.leads);
        self.active
            .retain(|&i| !layout.divides(lead, &leads[i as usize].words));
        // The first divisor found is the shortest one.
        let length = |i: u32| self.polynomials[i as usize].monomials.len();
        let at = self.active.partition_point(|&i| length(i) <= length(new));
        self.active.insert(at, new);
        self.active_words.clear();
        for &i in &self.active {
            self.active_words.extend(&leads[i as usize].words);
        }
        Ok(false)
    }

    /// The reduced basis: the polynomials with minimal leading monomials,
    /// their tails reduced.
    fn reduced(&self) -> Result<Vec<Terms>, Failure> {
        let (layout, leads) = (&self.layout, &self.leads);
        // By increasing leading monomial, a divisor comes before its
        // multiples.
        let mut order = self.active.clone();
        order.sort_by(|&a, &b| {
            let lead = |i: u32| (leads[i as usize].degree, &leads[i as usize].words[..]);
            layout.compare(lead(a), lead(b))
        });
        let mut minimal: Vec<u32> = vec![];
        for i in order {
            let words = &leads[i as usize].words;
            if !minimal
                .iter()
                .any(|&k| layout.divides(&leads[k as usize].words, words))
            {
                minimal.push(i);
            }
        }
        let mut matrix = Matrix::new();
        let one = vec![0; layout.words];
        for &i in &minimal {
            self.add_row(&mut matrix, i, &one, false)?;
        }
        let known: std::collections::HashSet<&[u64]> = minimal
            .iter()
            .map(|&i| &leads[i as usize].words[..])
            .collect();
        self.preprocess(&mut matrix, |m| known.contains(m))?;
        let found = matrix.reduce(self.field, layout, &self.polynomials)?;
        Ok(found
            .iter()
            .rev()
            .map(|r| {
                r.columns
                    .iter()
                    .zip(&r.coefficients)
                    .map(|(&c, &a)| {
                        (
                            layout.unpack(matrix.monomial(layout, c)),
                            self.field.residue(a),
                        )
                    })
                    .collect()
            })
            .collect())
    }
}

impl Failure {
    /// The error of a computation that the packing doesn't explain.
    pub(super) fn stopped(self) -> PResult<()> {
        match self {
            Failure::Overflow => Ok(()),
            Failure::Stopped(e) => Err(e),
        }
    }
}
