//! Tarjan communication classes and the source's breadth-first period pass.
use super::{matrix, state};
use crate::expr::Expr;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};
use std::collections::BTreeSet;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovGraphContext {
    fn markov_communication_classes(&self, p: &Expr) -> Result<Vec<(Vec<Expr>, bool, usize)>>;
}

impl MarkovGraphContext for crate::Context {
    fn markov_communication_classes(&self, p: &Expr) -> Result<Vec<(Vec<Expr>, bool, usize)>> {
        self.markov_class_indices(p)?
            .into_iter()
            .map(|(indices, recurrent, period)| {
                let states = indices
                    .into_iter()
                    .map(|i| state(self, p, i))
                    .collect::<Result<_>>()?;
                Ok((states, recurrent, period))
            })
            .collect()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MarkovGraphContextInternal {
    fn markov_class_indices(&self, p: &Expr) -> Result<Vec<(Vec<usize>, bool, usize)>>;
}

impl MarkovGraphContextInternal for crate::Context {
    fn markov_class_indices(&self, p: &Expr) -> Result<Vec<(Vec<usize>, bool, usize)>> {
        let t = matrix(p)?;
        let vertices: Vec<_> = (0..t.rows).map(|i| self.int(i as i64)).collect();
        let mut edges = vec![];
        for i in 0..t.rows {
            for j in 0..t.cols {
                if t.get(i, j) != &self.zero() {
                    edges.push((vertices[i].clone(), vertices[j].clone()));
                }
            }
        }
        let classes = crate::build::graph::strongly_connected_components(&vertices, &edges);
        let mut result = vec![];
        for class in classes {
            let class = class
                .iter()
                .map(|v| self.int_of(v).map(|i| i as usize))
                .collect::<Result<Vec<_>>>()?;
            let mut recurrent = true;
            for &i in &class {
                let sum = self.op_sum(class.iter().map(|j| t.get(i, *j).clone()));
                if self.op_sub(&sum, &self.one()) != self.zero() {
                    recurrent = false;
                    break;
                }
            }
            let mut non_tree = BTreeSet::new();
            let mut visited = BTreeSet::from([class[0]]);
            let mut newly = visited.clone();
            let mut levels = vec![0_i64; t.rows];
            let mut current_level = 0;
            let mut traversals = BTreeSet::new();
            loop {
                // With unchanged visited/frontier sets, future discovery
                // repeats forever (levels only change on new tree edges).
                if !traversals.insert((visited.clone(), newly.clone())) {
                    return Err(Error::NotImplemented(
                        "Markov communication-period traversal did not progress".into(),
                    ));
                }
                let done = visited.len() == class.len();
                current_level += 1;
                let frontier = newly.clone();
                for i in frontier {
                    newly = class
                        .iter()
                        .copied()
                        .filter(|j| t.get(i, *j) != &self.zero())
                        .collect();
                    let new_tree: BTreeSet<_> = newly.difference(&visited).copied().collect();
                    for &j in &new_tree {
                        levels[j] = current_level;
                    }
                    for &j in newly.intersection(&visited) {
                        non_tree.insert(levels[i] - levels[j] + 1);
                    }
                    visited.extend(new_tree);
                }
                if done {
                    break;
                }
            }
            let values: Vec<_> = non_tree
                .into_iter()
                .filter(|v| *v > 0)
                .map(|v| v as usize)
                .collect();
            let period = values
                .into_iter()
                .reduce(|mut a, mut b| {
                    while b != 0 {
                        let r = a % b;
                        a = b;
                        b = r;
                    }
                    a
                })
                .unwrap_or(class.len());
            result.push((class, recurrent, period));
        }
        Ok(result)
    }
}
