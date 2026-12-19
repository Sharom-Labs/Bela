//! Cached Prufer state, independent of any object runtime.
use crate::{Result, prufer as pr};
use num_bigint::BigInt;

/// A node value and whether it originated as a symbolic Integer.
pub type Tagged = (i64, bool);

#[derive(Clone, Debug)]
pub struct State {
    prufer: Option<Vec<i64>>,
    tree: Option<Vec<Vec<Tagged>>>,
    pub nodes: i64,
    pub tree_given: bool,
    rank: Option<BigInt>,
}

impl State {
    pub fn from_tree(tree: Vec<Vec<i64>>) -> Result<Self> {
        let nodes = pr::tree_nodes(&tree)?;
        Ok(Self {
            prufer: None,
            tree: Some(
                tree.into_iter()
                    .map(|e| e.into_iter().map(|v| (v, true)).collect())
                    .collect(),
            ),
            nodes,
            tree_given: true,
            rank: None,
        })
    }
    pub fn from_sequence(seq: Vec<i64>) -> Self {
        Self {
            nodes: seq.len() as i64 + 2,
            prufer: Some(seq),
            tree: None,
            tree_given: false,
            rank: None,
        }
    }
    pub fn prufer(&mut self) -> Vec<i64> {
        if self.prufer.is_none() {
            let tree: Vec<[i64; 2]> = self
                .tree
                .as_ref()
                .unwrap()
                .iter()
                .map(|e| [e.first().map_or(0, |v| v.0), e.get(1).map_or(0, |v| v.0)])
                .collect();
            self.prufer = Some(pr::to_prufer(&tree, self.nodes));
        }
        self.prufer.clone().unwrap()
    }
    pub fn tree(&mut self) -> Vec<Vec<Tagged>> {
        if self.tree.is_none() {
            self.tree = Some(
                pr::to_tree(self.prufer.as_ref().unwrap())
                    .into_iter()
                    .map(|e| {
                        e.into_iter()
                            .map(|n| match n {
                                pr::Node::Seq(v) => (v, true),
                                pr::Node::Count(v) => (v, false),
                            })
                            .collect()
                    })
                    .collect(),
            );
        }
        self.tree.clone().unwrap()
    }
    pub fn rank(&mut self) -> BigInt {
        if self.rank.is_none() {
            let seq = self.prufer();
            self.rank = Some(pr::rank(&seq, self.nodes));
        }
        self.rank.clone().unwrap()
    }
    pub fn size(&self) -> BigInt {
        BigInt::from(self.nodes).pow((self.nodes - 2).max(0) as u32)
    }
}

#[cfg(test)]
#[path = "slim_cb1_prufer/tests.rs"]
mod tests;
