//! MarkovProcess._extract_information/_preprocess and state-name mapping.
use super::state;
use crate::expr::{Compound, Expr, Node};
use crate::matrix_node as immutable;
use crate::metadata::StatsClass as C;
use crate::metadata::class_of;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::random_symbols;
use crate::rv_pspace;
use crate::{Error, Result};
use bela_matrices::expressions as me;
#[allow(unused_imports)]
use bela_sets::prelude::*;

pub(super) struct Information {
    pub matrix: Expr,
    pub states: Expr,
    pub given: Option<Expr>,
    pub insufficient: bool,
}

pub(super) fn relational(e: &Expr) -> bool {
    matches!(e.node(),Node::Compound(k,_) if matches!(k,Compound::Equality|Compound::Unequality|Compound::LessThan|Compound::StrictLessThan|Compound::GreaterThan|Compound::StrictGreaterThan))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovPreprocessContext {
    fn markov_index_of(&self, p: &Expr) -> Result<Vec<(Expr, usize)>>;
}

impl MarkovPreprocessContext for crate::Context {
    fn markov_index_of(&self, p: &Expr) -> Result<Vec<(Expr, usize)>> {
        let n = me::shape(&p.args()[2])?.0;
        if !matches!(n.node(), Node::Number(crate::Number::Integer(_))) {
            return Ok(vec![]);
        }
        let count = self.int_of(&n)? as usize;
        let mut names = (0..count)
            .map(|i| state(self, p, i))
            .collect::<Result<Vec<_>>>()?;
        if self.markov_is_continuous(p) {
            names = self.set_elements(&self.finite_set(names, true)?)?;
        }
        let mut pairs: Vec<(Expr, usize)> = vec![];
        for (i, name) in names.into_iter().enumerate() {
            if let Some((_, index)) = pairs.iter_mut().find(|(s, _)| s == &name) {
                *index = i;
            } else {
                pairs.push((name, i));
            }
        }
        Ok(pairs)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovPreprocessContextInternal {
    fn markov_state_count(&self, s: &Expr) -> Result<Expr>;
    fn markov_replace_with_index(&self, p: &Expr, condition: &Expr) -> Result<Expr>;
}

impl MarkovPreprocessContextInternal for crate::Context {
    fn markov_state_count(&self, s: &Expr) -> Result<Expr> {
        match s.node() {
            Node::Compound(Compound::Range, _) => self.range_size(s),
            Node::Compound(Compound::Tuple | Compound::FiniteSet | Compound::EmptySet, _) => {
                Ok(self.int(s.args().len() as i64))
            }
            _ => Err(Error::Type(format!(
                "object of type '{}' has no len()",
                crate::order::class_name(s)
            ))),
        }
    }
    fn markov_replace_with_index(&self, p: &Expr, condition: &Expr) -> Result<Expr> {
        if !relational(condition) {
            return Ok(condition.clone());
        }
        let names = self.markov_index_of(p)?;
        let a = condition.args();
        let (lhs, rhs) = if class_of(&a[0]) == Some(C::RandomIndexedSymbol) {
            (&a[0], &a[1])
        } else {
            (&a[1], &a[0])
        };
        let index = |x: &Expr| {
            names
                .iter()
                .find(|(s, _)| s == x)
                .map(|(_, i)| self.int(*i as i64))
                .unwrap_or_else(|| x.clone())
        };
        let Node::Compound(k, _) = condition.node() else {
            unreachable!()
        };
        self.relational(*k, &index(lhs), &index(rhs))
    }
}

/// Helpers whose argument or result types are internal to this implementation.
pub(super) trait MarkovPreprocessLocalContextInternal {
    fn markov_preprocess(
        &self,
        p: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Information>;
}

impl MarkovPreprocessLocalContextInternal for crate::Context {
    fn markov_preprocess(
        &self,
        p: &Expr,
        given: Option<&Expr>,
        evaluate: bool,
    ) -> Result<Information> {
        let mut info = Information {
            matrix: p.args()[2].clone(),
            states: p.args()[1].clone(),
            given: given.cloned(),
            insufficient: false,
        };
        if !evaluate {
            info.insufficient = true;
            info.given = None;
            return Ok(info);
        }
        if let Some(g) = given {
            if let Node::Compound(Compound::And, clauses) = g.node() {
                let mut relations = vec![];
                for clause in clauses {
                    match class_of(clause) {
                        Some(C::TransitionMatrixOf | C::GeneratorMatrixOf) => {
                            info.matrix = clause.args()[1].clone()
                        }
                        Some(C::StochasticStateSpaceOf) => info.states = clause.args()[1].clone(),
                        _ => {}
                    }
                    if relational(clause) {
                        relations.push(clause.clone());
                    }
                }
                info.given = Some(self.and_or(true, relations)?);
            } else {
                match class_of(g) {
                    Some(C::TransitionMatrixOf | C::GeneratorMatrixOf) => {
                        info.matrix = g.args()[1].clone();
                        info.given = Some(self.boolean(true));
                    }
                    Some(C::StochasticStateSpaceOf) => {
                        info.states = g.args()[1].clone();
                        info.given = Some(self.boolean(true));
                    }
                    _ => {}
                }
            }
        }
        if info.given.is_none() {
            info.insufficient = true;
            return Ok(info);
        }
        if !me::is(&info.matrix, me::MatClass::MatrixSymbol) {
            let m = immutable::to_matrix(&info.matrix)?;
            let row_sum = if self.markov_is_continuous(p) {
                self.zero()
            } else {
                self.one()
            };
            for i in 0..m.rows {
                let sum = self.op_sum(m.row(i).iter().cloned());
                if self.op_sub(&sum, &row_sum) != self.zero() {
                    return Err(Error::InvalidArgument(format!(
                        "Values in a row must sum to {row_sum}. If you are using Float or floats then please use Rational."
                    )));
                }
            }
        }
        let given = info.given.as_ref().unwrap();
        let ordinary: Vec<_> = random_symbols(given)
            .into_iter()
            .filter(|r| class_of(r) != Some(C::RandomIndexedSymbol))
            .collect();
        if ordinary.len() == 1 {
            info.states = self.pspace_set(rv_pspace(&ordinary[0]))?;
        }
        let original_n = me::shape(&p.args()[2])?.0;
        let n = me::shape(&info.matrix)?.0;
        if matches!(original_n.node(), Node::Number(crate::Number::Integer(_)))
            && self.markov_state_count(&info.states)? != n
        {
            return Err(Error::InvalidArgument(
                "state space is not compatible with the transition probabilities.".into(),
            ));
        }
        if !matches!(n.node(), Node::Symbol(_)) {
            let count = self.int_of(&n).map_err(|_| {
                Error::Type(format!(
                    "'{}' object cannot be interpreted as an integer",
                    crate::order::class_name(&n)
                ))
            })?;
            info.states = self.finite_set((0..count).map(|i| self.int(i)).collect(), true)?;
        }
        Ok(info)
    }
}
