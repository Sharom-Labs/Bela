//! Prioritized grammar enumeration for real scalar symbolic regression.
mod atoms;
mod family;
mod fit;

pub use atoms::Unary;
pub use family::{Family, Row, family};

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bela_core::{Context, Error, Expr, assume::Fact};

use self::{atoms::Atom, family::Rows};
use crate::Program;

/// The clock is cooperative. The numerical service is a single scaled
/// least-squares solve (with rank cutoff `eps * max(rows, columns)`) and its
/// residual mean square. Neither service controls the search or the fit policy.
pub trait NumericHost {
    type Error: From<Error>;
    fn clock(&mut self) -> Result<f64, Self::Error>;
    fn least_squares(
        &mut self,
        a: &[f64],
        y: &[f64],
        columns: usize,
    ) -> Result<Option<(Vec<f64>, f64)>, Self::Error>;
}

pub struct Options {
    pub atom_size: usize,
    pub terms: usize,
    pub unary: Vec<Unary>,
    pub frequency_bounds: (f64, f64),
    pub beam_width: usize,
    pub max_candidates: Option<usize>,
    pub start: f64,
    pub deadline: Option<f64>,
    pub deduplicate: bool,
}

pub struct SearchResult {
    pub expression: Expr,
    pub nmse: f64,
    pub candidates: usize,
    pub skips: usize,
    pub attempts: usize,
    pub fitted: usize,
    pub elapsed: f64,
    pub reason: &'static str,
}

#[derive(Clone)]
enum Column {
    Linear(Arc<[f64]>),
    Nonlinear(Arc<Program>),
}
type Rank = (f64, usize);
type Model = Vec<Atom>;

struct Search<'a> {
    c: &'a Context,
    variables: &'a [Expr],
    x: &'a [&'a [f64]],
    y: Vec<f64>,
    options: &'a Options,
    frequency: Expr,
    scale: f64,
    variance: f64,
    ones: Vec<f64>,
    rank: Rank,
    result: SearchResult,
    rows: Rows,
    seen: HashSet<(bool, Family)>,
    beams: Vec<Vec<(Rank, Model)>>,
    columns: HashMap<Atom, Column>,
}

fn mean(xs: impl IntoIterator<Item = f64>, n: usize) -> f64 {
    xs.into_iter().sum::<f64>() / n as f64
}

fn evaluate(program: &Program, x: &[&[f64]], n: usize, w: Option<f64>) -> Result<Vec<f64>, Error> {
    let mut inputs = x.to_vec();
    if let Some(w) = &w {
        inputs.push(std::slice::from_ref(w));
    }
    let mut data = vec![0.0; n];
    program.evaluate_batch_into(n, &inputs, &mut [&mut data], &mut Default::default())?;
    Ok(data)
}

impl Search<'_> {
    fn column(&mut self, atom: &Atom) -> Result<Column, Error> {
        if let Some(col) = self.columns.get(atom) {
            return Ok(col.clone());
        }
        let mut args = self.variables.to_vec();
        if atom.nonlinear {
            args.push(self.frequency.clone());
        }
        let p = Program::compile(&args, std::slice::from_ref(&atom.expr))?;
        let col = if atom.nonlinear {
            Column::Nonlinear(Arc::new(p))
        } else {
            Column::Linear(evaluate(&p, self.x, self.y.len(), None)?.into())
        };
        self.columns.insert(atom.clone(), col.clone());
        Ok(col)
    }

    fn visit<H: NumericHost>(&mut self, model: Model, host: &mut H) -> Result<bool, H::Error> {
        let deadline = self.options.deadline.unwrap_or(f64::INFINITY);
        if host.clock()? >= deadline {
            self.result.reason = "deadline";
            return Ok(false);
        }
        if self
            .options
            .max_candidates
            .is_some_and(|max| self.result.candidates >= max)
        {
            self.result.reason = "candidate_limit";
            return Ok(false);
        }
        self.result.candidates += 1;
        let nonlinear = model.iter().find(|a| a.nonlinear);
        if self.options.deduplicate {
            let bases = std::iter::once(self.c.one()).chain(model.iter().map(|a| a.expr.clone()));
            let key = self.rows.affine(self.c, bases, &self.c.zero())?;
            if !self.seen.insert((nonlinear.is_some(), key)) {
                self.result.skips += 1;
                return Ok(true);
            }
        }
        if host.clock()? >= deadline {
            self.result.reason = "deadline";
            return Ok(false);
        }
        self.result.attempts += 1;
        let mut linear_columns = Vec::new();
        for atom in model.iter().filter(|a| !a.nonlinear) {
            let Column::Linear(col) = self.column(atom)? else {
                unreachable!("linear atom")
            };
            linear_columns.push(col);
        }
        let program = nonlinear.map(|a| self.column(a)).transpose()?;
        let mut linear = vec![self.ones.as_slice()];
        linear.extend(linear_columns.iter().map(AsRef::as_ref));
        let (x, n) = (self.x, self.y.len());
        let (fit, timeout) = fit::profile(
            host,
            &self.y,
            &linear,
            self.options.frequency_bounds,
            program.map(|p| {
                move |w| {
                    let Column::Nonlinear(p) = &p else {
                        unreachable!("frequency atom")
                    };
                    Ok(evaluate(p, x, n, Some(w))?)
                }
            }),
            self.options.deadline,
        )?;
        if timeout {
            self.result.reason = "deadline";
            return Ok(false);
        }
        let Some(mut fit) = fit else {
            return Ok(true);
        };
        for coef in &mut fit.coefficients {
            *coef *= self.scale;
        }
        if fit.coefficients.iter().any(|v| !v.is_finite()) {
            return Ok(true);
        }
        self.result.fitted += 1;
        let nmse = fit.loss / self.variance;
        let rank = (nmse.max(1e-24), model.iter().map(|a| a.cost + 1).sum());
        if rank < self.rank {
            let mut terms = vec![self.c.one()];
            terms.extend(
                model
                    .iter()
                    .filter(|a| !a.nonlinear)
                    .map(|a| a.expr.clone()),
            );
            if let (Some(a), Some(w)) = (nonlinear, fit.frequency) {
                terms.push(self.c.xreplace1(&a.expr, &self.frequency, &self.c.float(w)));
            }
            let expr = self.c.add(
                terms
                    .into_iter()
                    .zip(fit.coefficients)
                    .map(|(t, v)| self.c.mul(vec![self.c.float(v), t]))
                    .collect::<Result<Vec<_>, _>>()?,
            )?;
            self.result.expression = expr;
            self.rank = rank;
            self.result.nmse = nmse;
        }
        let beam = &mut self.beams[model.len() - 1];
        beam.push((rank, model));
        // Stable sorting keeps the first model when the rank and cost tie.
        beam.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        beam.truncate(self.options.beam_width);
        Ok(true)
    }
}

pub fn search<H: NumericHost>(
    c: &Context,
    variables: &[Expr],
    x: &[&[f64]],
    y: &[f64],
    options: &Options,
    host: &mut H,
) -> Result<SearchResult, H::Error> {
    if variables.len() != x.len()
        || x.is_empty()
        || y.is_empty()
        || x.iter().any(|col| col.len() != y.len())
        || options.terms == 0
        || options.atom_size == 0
        || options.beam_width == 0
    {
        return Err(Error::InvalidArgument(
            "invalid symbolic regression dimensions or limits".into(),
        )
        .into());
    }
    let scale = y.iter().map(|y| y.abs()).fold(0.0, f64::max);
    let scale = if scale == 0.0 { 1.0 } else { scale };
    let y = y.iter().map(|y| y / scale).collect::<Vec<_>>();
    let average = mean(y.iter().copied(), y.len());
    let loss = mean(y.iter().map(|y| (y - average).powi(2)), y.len());
    let variance = if loss == 0.0 { 1.0 } else { loss };
    let baseline = loss / variance;
    let mut rows = Rows::default();
    let mut seen = HashSet::new();
    if options.deduplicate {
        seen.insert((false, rows.affine(c, [c.one()], &c.zero())?));
    }
    let frequency = c.dummy(None, &[(Fact::Real, true)], None)?;
    let mut state = Search {
        c,
        variables,
        x,
        options,
        frequency: frequency.clone(),
        scale,
        variance,
        ones: vec![1.0; y.len()],
        y,
        rank: (baseline.max(1e-24), 0),
        result: SearchResult {
            expression: c.float(average * scale),
            nmse: baseline,
            candidates: 1,
            skips: 0,
            attempts: 1,
            fitted: 1,
            elapsed: 0.0,
            reason: "grammar_exhausted",
        },
        rows,
        seen,
        beams: vec![vec![]; options.terms],
        columns: HashMap::new(),
    };
    atoms::visit::<H::Error>(
        c,
        variables,
        &frequency,
        options.atom_size,
        &options.unary,
        |atom| {
            // Snapshot the beams before the singleton proposal can modify them.
            let parents: Vec<_> = state.beams[..options.terms - 1]
                .iter()
                .flatten()
                .map(|(_, model)| model.clone())
                .collect();
            if !state.visit(vec![atom.clone()], host)? {
                return Ok(false);
            }
            for mut model in parents {
                if atom.nonlinear && model.iter().any(|a| a.nonlinear) {
                    continue;
                }
                model.push(atom.clone());
                if !state.visit(model, host)? {
                    return Ok(false);
                }
            }
            Ok(true)
        },
    )?;
    state.result.elapsed = host.clock()? - options.start;
    Ok(state.result)
}
