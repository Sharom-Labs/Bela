//! Immutable parent-plus-delta snapshots. No reads from ambient global state.

use super::facts::{Literal, Universe};
use super::language::{DomainContext, Formula, StructuredFact, SyntaxError};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(crate) const THEORY_VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Revisions {
    pub(crate) theory: u32,
    pub(crate) registry: u64,
    pub(crate) evaluation: u64,
    pub(crate) global: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SnapshotId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Origin {
    Symbol,
    Global,
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Fact {
    pub(crate) literal: Literal,
    pub(crate) origin: Origin,
}

#[derive(Debug)]
struct Node {
    id: SnapshotId,
    depth: usize,
    revisions: Revisions,
    universe: Arc<Universe>,
    parent: Option<Arc<Node>>,
    delta: BTreeSet<Fact>,
    domains: DomainContext,
    structured: BTreeSet<StructuredFact>,
}

#[derive(Clone, Debug)]
pub(crate) struct Snapshot(Arc<Node>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ContextError {
    ForeignSubject,
    ResourceLimit,
    Syntax(SyntaxError),
}

impl Snapshot {
    pub(crate) fn root(
        universe: Arc<Universe>,
        revisions: Revisions,
        symbol: impl IntoIterator<Item = Literal>,
        global: impl IntoIterator<Item = Literal>,
    ) -> Result<Self, ContextError> {
        Self::root_with_context(
            universe,
            revisions,
            symbol,
            global,
            DomainContext::default(),
            [],
        )
    }
    pub(crate) fn root_with_context(
        universe: Arc<Universe>,
        revisions: Revisions,
        symbol: impl IntoIterator<Item = Literal>,
        global: impl IntoIterator<Item = Literal>,
        domains: DomainContext,
        structured: impl IntoIterator<Item = StructuredFact>,
    ) -> Result<Self, ContextError> {
        let delta: BTreeSet<_> = symbol
            .into_iter()
            .map(|literal| Fact {
                literal,
                origin: Origin::Symbol,
            })
            .chain(global.into_iter().map(|literal| Fact {
                literal,
                origin: Origin::Global,
            }))
            .collect();
        Self::node(
            universe,
            revisions,
            None,
            delta,
            domains,
            structured.into_iter().collect(),
        )
    }
    fn node(
        universe: Arc<Universe>,
        revisions: Revisions,
        parent: Option<Arc<Node>>,
        delta: BTreeSet<Fact>,
        domains: DomainContext,
        structured: BTreeSet<StructuredFact>,
    ) -> Result<Self, ContextError> {
        if structured.len() > 4096 {
            return Err(ContextError::ResourceLimit);
        }
        for fact in &structured {
            fact.formula
                .validate(&universe)
                .map_err(ContextError::Syntax)?;
        }
        if delta
            .iter()
            .any(|fact| !universe.owns(fact.literal.atom.subject))
        {
            return Err(ContextError::ForeignSubject);
        }
        // Keep both collection and Arc-chain destruction bounded in this prototype.
        let depth = parent.as_ref().map_or(1, |node| node.depth + 1);
        if depth > 256 {
            return Err(ContextError::ResourceLimit);
        }
        Ok(Self(Arc::new(Node {
            id: SnapshotId(super::fresh_id()),
            depth,
            revisions,
            universe,
            parent,
            delta,
            domains,
            structured,
        })))
    }
    pub(crate) fn push(
        &self,
        local: impl IntoIterator<Item = Literal>,
    ) -> Result<Self, ContextError> {
        self.push_context(local, [], None)
    }
    pub(crate) fn push_context(
        &self,
        local: impl IntoIterator<Item = Literal>,
        structured: impl IntoIterator<Item = Formula>,
        domains: Option<DomainContext>,
    ) -> Result<Self, ContextError> {
        Self::node(
            self.0.universe.clone(),
            self.revisions(),
            Some(self.0.clone()),
            local
                .into_iter()
                .map(|literal| Fact {
                    literal,
                    origin: Origin::Local,
                })
                .collect(),
            domains.unwrap_or(self.0.domains),
            structured
                .into_iter()
                .map(|formula| StructuredFact {
                    formula,
                    origin: Origin::Local,
                })
                .collect(),
        )
    }
    pub(crate) fn domains(&self) -> DomainContext {
        self.0.domains
    }
    pub(crate) fn structured_facts(
        &self,
        max_depth: usize,
        max_facts: usize,
    ) -> Result<BTreeSet<StructuredFact>, ContextError> {
        let mut facts = BTreeSet::new();
        let mut next = Some(&*self.0);
        let mut depth = 0;
        while let Some(node) = next {
            depth += 1;
            if depth > max_depth {
                return Err(ContextError::ResourceLimit);
            }
            for fact in &node.structured {
                facts.insert(fact.clone());
                if facts.len() > max_facts {
                    return Err(ContextError::ResourceLimit);
                }
            }
            next = node.parent.as_deref();
        }
        Ok(facts)
    }
    pub(crate) fn id(&self) -> SnapshotId {
        self.0.id
    }
    pub(crate) fn revisions(&self) -> Revisions {
        self.0.revisions
    }
    pub(crate) fn universe(&self) -> &Universe {
        &self.0.universe
    }
    /// Bounds refer to nodes and distinct tagged premises, not elapsed time.
    pub(crate) fn facts(
        &self,
        max_depth: usize,
        max_facts: usize,
    ) -> Result<BTreeSet<Fact>, ContextError> {
        let mut facts = BTreeSet::new();
        let mut next = Some(&*self.0);
        let mut depth = 0;
        while let Some(node) = next {
            depth += 1;
            if depth > max_depth {
                return Err(ContextError::ResourceLimit);
            }
            for fact in &node.delta {
                facts.insert(*fact);
                if facts.len() > max_facts {
                    return Err(ContextError::ResourceLimit);
                }
            }
            next = node.parent.as_deref();
        }
        Ok(facts)
    }
}
