//! Native lazy SAT model state shared by typed and expression API adapters.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use bela_assumptions::cnf::Encoded;
use bela_assumptions::prelude::CnfContext;
#[allow(unused_imports)]
use bela_assumptions::prelude::*;
use bela_logic::lra::LraError;
use bela_logic::prelude::*;
use bela_logic::sat::dpll2::SatSolver;

pub type Model = Vec<(Expr, bool)>;
pub struct Models {
    solver: Option<SatSolver>,
    symbols: Vec<Expr>,
    yielded: bool,
    done: bool,
}
impl std::fmt::Debug for Models {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SatModels")
            .field("symbols", &self.symbols.len())
            .field("done", &self.done)
            .finish_non_exhaustive()
    }
}
impl Models {
    pub fn new(c: &Context, expr: &Expr, lra: bool) -> Result<Self> {
        Self::from_encoded(c, Encoded::from_cnf(&c.assume_cnf(expr)?), lra)
    }
    pub(crate) fn legacy(c: &Context, expr: &Expr, lra: bool, all: bool) -> Result<Self> {
        Self::build(c, Encoded::from_cnf(&c.assume_cnf(expr)?), lra, lra && all)
    }
    pub fn from_encoded(c: &Context, enc: Encoded, lra: bool) -> Result<Self> {
        Self::build(c, enc, lra, false)
    }
    fn build(c: &Context, enc: Encoded, lra: bool, legacy_all: bool) -> Result<Self> {
        if enc.symbols.iter().any(|symbol| !c.owns(symbol)) {
            return Err(Error::ContextMismatch);
        }
        if enc
            .data
            .iter()
            .flatten()
            .any(|lit| lit.unsigned_abs() > enc.symbols.len() as u64)
        {
            return Err(Error::InvalidArgument(
                "SAT literal is outside the encoded symbol range".into(),
            ));
        }
        // Master's CNF normalization can represent True with no clauses or
        // symbols. Preserve its public {True: True} model, not an empty dict,
        // and do not ask the LRA converter to interpret a Boolean constant.
        if enc.symbols.is_empty() && bela_logic::cnf::trivial_value(&enc.data) == Some(true) {
            return Ok(Self {
                solver: Some(SatSolver::new(vec![vec![1]], 1, None)),
                symbols: vec![c.boolean(true)],
                yielded: false,
                done: false,
            });
        }
        let unsat = enc
            .data
            .iter()
            .any(|clause| clause.iter().all(|&lit| lit == 0));
        // Explicit False precedes LRA construction.
        if unsat {
            return Ok(Self {
                solver: None,
                symbols: vec![],
                yielded: false,
                done: false,
            });
        }
        if legacy_all {
            return Err(Error::Unsupported(
                "all the models with the LRA theory".into(),
            ));
        }
        let mut theory = None;
        let mut conflicts = Vec::new();
        if lra {
            let items = enc
                .symbols
                .iter()
                .enumerate()
                .map(|(i, s)| (s.clone(), i as i64 + 1))
                .collect::<Vec<_>>();
            let pre = c.lra_from_encoded(&items).map_err(|e| match e {
                LraError::Unhandled(m) => Error::LraUnhandled(m),
                LraError::Other(e) => e,
            })?;
            conflicts = pre.conflicts;
            theory = Some(
                Box::new(pre.solver) as Box<dyn bela_logic::sat::dpll2::Theory + Send + Sync>
            );
        }
        let clauses = enc
            .data
            .iter()
            .chain(&conflicts)
            .map(|clause| clause.iter().copied().filter(|&v| v != 0).collect())
            .collect();
        Ok(Self {
            solver: Some(SatSolver::new(clauses, enc.symbols.len(), theory)),
            symbols: enc.symbols,
            yielded: false,
            done: false,
        })
    }
    /// Some(None) is the single False yielded for UNSAT; None is exhaustion.
    pub fn next_model(&mut self) -> Option<Option<Model>> {
        if self.done {
            return None;
        }
        if let Some(lits) = self.solver.as_mut().and_then(SatSolver::next_model) {
            self.yielded = true;
            return Some(Some(
                lits.into_iter()
                    .map(|lit| {
                        (
                            self.symbols[lit.unsigned_abs() as usize - 1].clone(),
                            lit > 0,
                        )
                    })
                    .collect(),
            ));
        }
        self.done = true;
        self.solver = None;
        self.symbols.clear();
        if self.yielded { None } else { Some(None) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lazy_models_and_terminal_false_are_distinct() {
        let c = Context::new();
        let symbols = (0..32)
            .map(|i| c.symbol(&format!("sat_{i}")))
            .collect::<Vec<_>>();
        let formula = crate::call(&c, "Or", &symbols, &[]).unwrap().unwrap();
        let mut models = Models::new(&c, &formula, false).unwrap();
        assert!(!models.yielded);
        assert_eq!(models.next_model().unwrap().unwrap().len(), 32);
        assert_eq!(models.next_model().unwrap().unwrap().len(), 32);
        let mut models = Models::new(&c, &c.boolean(false), false).unwrap();
        assert_eq!(models.next_model(), Some(None));
        assert_eq!(models.next_model(), None);
        assert!(models.solver.is_none() && models.symbols.is_empty());
    }
    #[test]
    fn normalized_true_retains_the_boolean_model_before_lra_dispatch() {
        let c = Context::new();
        for lra in [false, true] {
            for all in [false, true] {
                let mut models = Models::legacy(&c, &c.boolean(true), lra, all).unwrap();
                assert_eq!(
                    models.next_model(),
                    Some(Some(vec![(c.boolean(true), true)]))
                );
                assert_eq!(models.next_model(), None);
                assert!(models.solver.is_none() && models.symbols.is_empty());
            }
            let mut models = Models::new(&c, &c.boolean(true), lra).unwrap();
            assert_eq!(
                models.next_model(),
                Some(Some(vec![(c.boolean(true), true)]))
            );
            assert_eq!(models.next_model(), None);
        }
    }

    #[test]
    fn raw_encoded_tautologies_retain_their_declared_variables() {
        let c = Context::new();
        let p = c.symbol("p");
        for data in [vec![], vec![vec![1, -1]]] {
            let encoded = Encoded {
                symbols: vec![p.clone()],
                index: Default::default(),
                data,
            };
            let mut models = Models::from_encoded(&c, encoded, false).unwrap();
            let mut values = vec![];
            while let Some(model) = models.next_model() {
                values.push(model.unwrap());
            }
            assert_eq!(values.len(), 2);
            assert!(values.contains(&vec![(p.clone(), false)]));
            assert!(values.contains(&vec![(p.clone(), true)]));
        }
    }

    #[test]
    fn encoded_models_validate_contexts_and_literal_ranges() {
        let c = Context::new();
        let foreign = Context::new();
        let encoded = Encoded {
            symbols: vec![foreign.symbol("A")],
            index: Default::default(),
            data: vec![vec![1]],
        };
        assert!(matches!(
            Models::from_encoded(&c, encoded, false),
            Err(Error::ContextMismatch)
        ));
        let encoded = Encoded {
            symbols: vec![c.symbol("A")],
            index: Default::default(),
            data: vec![vec![2]],
        };
        assert!(matches!(
            Models::from_encoded(&c, encoded, false),
            Err(Error::InvalidArgument(_))
        ));
    }
}
