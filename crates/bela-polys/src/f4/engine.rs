//! The steps of the algorithm: selection, symbolic preprocessing, reduction,
//! and the reduced basis at the end.

use super::Terms;
use super::field::Field;
use super::matrix::{Found, Matrix, Reduced};
use super::monomials::{Layout, Overflow, Table};
use super::pairs::{Lead, Pairs, compare_turn};
use super::turns;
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

/// The matrix of a step, for its repetition over another field.
pub(super) struct Step {
    pub(super) matrix: Matrix,
    /// The rows that gave the new polynomials.
    pub(super) useful: Vec<u32>,
    pub(super) degree: u64,
    /// The first new polynomial.
    pub(super) first: usize,
    /// The columns of the new polynomials.
    pub(super) columns: Vec<Vec<u32>>,
}

pub(super) struct Engine<F: Field> {
    field: F,
    pub(super) layout: Layout,
    /// The monomials of the polynomials.
    pub(super) table: Table,
    /// The generators and then the polynomials of the basis: their monomials
    /// in decreasing order and their coefficients, the first one 1.
    pub(super) monomials: Vec<Vec<u32>>,
    pub(super) coefficients: Vec<Vec<F::Coef>>,
    pub(super) leads: Vec<Lead>,
    /// The number of generators, and which of the given ones they are.
    pub(super) inputs: usize,
    pub(super) origins: Vec<usize>,
    /// The polynomials whose leading monomial no later one divides, the
    /// shortest first, and their packed leading monomials.
    active: Vec<u32>,
    active_words: Vec<u64>,
    pairs: Pairs,
    steps: Option<Vec<Step>>,
}

/// The reduced basis by decreasing leading monomial, its terms too.
pub(super) fn basis<F: Field>(
    field: F,
    layout: &Layout,
    polys: &[Terms],
) -> Result<Vec<Terms>, Failure> {
    let mut engine = Engine::new(field, layout, polys)?;
    if engine.complete()? {
        return Ok(vec![vec![(vec![0; layout.variables], 1)]]);
    }
    engine.reduced()
}

/// A basis and the steps that led to it.
type Learned<F> = (Engine<F>, Vec<Step>);

/// The basis of homogeneous polynomials with the steps that led to it. Each
/// polynomial found is one of the reduced basis: only those of a lower degree
/// and those found with it could reduce it. `None` if a constant turned up,
/// which ends the computation before all pairs had their turn.
pub(super) fn learn<F: Field>(
    field: F,
    layout: &Layout,
    polys: &[Terms],
) -> Result<Option<Learned<F>>, Failure> {
    let mut engine = Engine::new(field, layout, polys)?;
    engine.steps = Some(vec![]);
    if engine.complete()? {
        return Ok(None);
    }
    let steps = engine.steps.take();
    Ok(steps.map(|steps| (engine, steps)))
}

impl<F: Field> Engine<F> {
    fn new(field: F, layout: &Layout, polys: &[Terms]) -> Result<Engine<F>, Failure> {
        let mut engine = Engine {
            field,
            layout: layout.clone(),
            table: Table::new(),
            monomials: vec![],
            coefficients: vec![],
            leads: vec![],
            inputs: 0,
            origins: vec![],
            active: vec![],
            active_words: vec![],
            pairs: Pairs::new(),
            steps: None,
        };
        let mut inputs = vec![];
        for (i, p) in polys.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
            inputs.push((engine.input(p)?, i));
        }
        inputs.sort_by(|a, b| compare_turn(layout, a.0.0.view(), b.0.0.view()));
        engine.inputs = inputs.len();
        for ((lead, monomials, coefficients), origin) in inputs {
            engine.origins.push(origin);
            engine.leads.push(lead);
            engine.monomials.push(monomials);
            engine.coefficients.push(coefficients);
        }
        Ok(engine)
    }

    #[expect(clippy::type_complexity)]
    fn input(&mut self, terms: &Terms) -> Result<(Lead, Vec<u32>, Vec<F::Coef>), Overflow> {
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
        let lead = Lead {
            words: self.table.words(&self.layout, sorted[0].0).to_vec(),
            degree: self.table.degree(sorted[0].0),
        };
        Ok((
            lead,
            sorted.iter().map(|t| t.0).collect(),
            sorted.iter().map(|t| self.field.mul(t.1, scale)).collect(),
        ))
    }

    /// Extend the generators to a Groebner basis. Whether the ideal is the
    /// whole ring.
    fn complete(&mut self) -> Result<bool, Failure> {
        let layout = self.layout.clone();
        let turn_of = |a: &Lead, b: &Lead| compare_turn(&layout, a.view(), b.view());
        let one = vec![0; self.layout.words];
        let mut inputs = 0..self.inputs;
        let mut matrix = Matrix::new();
        loop {
            within_work()?;
            // An input counts as a pair whose lcm is its leading monomial.
            let mut turn = self.pairs.next(&self.layout);
            if let Some(input) = inputs.clone().next().map(|i| &self.leads[i])
                && turn.as_ref().is_none_or(|t| turn_of(input, t).is_lt())
            {
                turn = Some(input.clone());
            }
            let Some(turn) = turn else {
                return Ok(false);
            };
            matrix.clear();
            self.add_pairs(&mut matrix, &turn)?;
            while !inputs.is_empty() && turn_of(&self.leads[inputs.start], &turn).is_eq() {
                self.add_row(&mut matrix, inputs.start as u32, &one, false)?;
                inputs.start += 1;
            }
            self.preprocess(&mut matrix, |_| false)?;
            matrix.sort(&self.layout);
            let (found, useful) = matrix.echelon(self.field, &self.coefficients, matrix.lower())?;
            let first = self.monomials.len();
            let columns = found.iter().map(|r| r.columns.clone()).collect();
            for r in found {
                if self.insert(&matrix, r)? {
                    return Ok(true);
                }
            }
            if let Some(steps) = &mut self.steps {
                steps.push(Step {
                    matrix: std::mem::replace(&mut matrix, Matrix::new()),
                    useful,
                    degree: turn.degree,
                    first,
                    columns,
                });
            }
        }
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
            &self.monomials[polynomial as usize],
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
            members.sort_by_key(|&i| self.monomials[i as usize].len());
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
            let terms = self.monomials[polynomial as usize].len();
            bela_par::work::charge(1 + terms / 8);
            turns::charge(20 * terms)?;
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
        let new = self.monomials.len() as u32;
        self.monomials.push(monomials);
        self.coefficients.push(row.coefficients);
        self.leads.push(Lead { words, degree });
        self.pairs
            .update(&self.layout, &self.leads, &self.active, new);
        let lead = &self.leads[new as usize].words;
        let (layout, leads) = (&self.layout, &self.leads);
        self.active
            .retain(|&i| !layout.divides(lead, &leads[i as usize].words));
        // The first divisor found is the shortest one.
        let length = |i: u32| self.monomials[i as usize].len();
        let at = self.active.partition_point(|&i| length(i) <= length(new));
        self.active.insert(at, new);
        self.active_words.clear();
        for &i in &self.active {
            self.active_words.extend(&leads[i as usize].words);
        }
        Ok(false)
    }

    /// The step from a basis to the reduced one: the polynomials with minimal
    /// leading monomials, by increasing leading monomial, their tails reduced.
    pub(super) fn last_step(&self) -> Result<(Step, Found<F::Coef>), Failure> {
        let (layout, leads) = (&self.layout, &self.leads);
        // By increasing leading monomial, a divisor comes before its
        // multiples.
        let mut order = self.active.clone();
        order.sort_by(|&a, &b| layout.compare(leads[a as usize].view(), leads[b as usize].view()));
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
        matrix.sort(layout);
        let (found, useful) = matrix.echelon(self.field, &self.coefficients, matrix.lower())?;
        let step = Step {
            matrix,
            useful,
            degree: 0,
            first: self.monomials.len(),
            columns: found.iter().map(|r| r.columns.clone()).collect(),
        };
        Ok((step, found))
    }

    fn reduced(&self) -> Result<Vec<Terms>, Failure> {
        let (step, found) = self.last_step()?;
        let term = |(&c, &a): (&u32, &F::Coef)| {
            let words = step.matrix.monomial(&self.layout, c);
            (self.layout.unpack(words), self.field.residue(a))
        };
        Ok(found
            .iter()
            .rev()
            .map(|r| r.columns.iter().zip(&r.coefficients).map(term).collect())
            .collect())
    }

    /// The polynomials of a homogeneous basis without the last variable.
    pub(super) fn dehomogenize(&self, layout: &Layout) -> Engine<F> {
        let mut table = Table::new();
        let mut words = vec![];
        let ids: Vec<u32> = (0..self.table.len() as u32)
            .map(|i| {
                let mut m = self.layout.unpack(self.table.words(&self.layout, i));
                m.pop();
                words.clear();
                layout
                    .pack(&m, &mut words)
                    .expect("a part of a monomial that fits");
                table.insert(layout, &words)
            })
            .collect();
        let monomials: Vec<Vec<u32>> = self
            .monomials
            .iter()
            .map(|f| f.iter().map(|&m| ids[m as usize]).collect())
            .collect();
        let leads: Vec<Lead> = monomials
            .iter()
            .map(|f| Lead {
                words: table.words(layout, f[0]).to_vec(),
                degree: table.degree(f[0]),
            })
            .collect();
        let mut active: Vec<u32> = (self.inputs as u32..monomials.len() as u32).collect();
        active.sort_by_key(|&i| monomials[i as usize].len());
        let active_words = active
            .iter()
            .flat_map(|&i| leads[i as usize].words.iter().copied())
            .collect();
        Engine {
            field: self.field,
            layout: layout.clone(),
            table,
            monomials,
            coefficients: self.coefficients.clone(),
            leads,
            inputs: self.inputs,
            origins: vec![],
            active,
            active_words,
            pairs: Pairs::new(),
            steps: None,
        }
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
