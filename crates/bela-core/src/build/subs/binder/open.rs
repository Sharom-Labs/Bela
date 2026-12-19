//! A binder opened for a traversal that works on what is inside it.

use super::rename::{put, rebuild};
use super::{Binder, Name, Part, Place, fresh, rename_free, replace};
use crate::hash::ExprMap;
use crate::{Compound, Expr, Node, Result};

/// A binder whose variables are dummies, ready to be worked on.
#[derive(Debug)]
pub struct Opened {
    node: Expr,
    binder: Binder,
    dummies: Vec<Expr>,
    parts: Vec<Expr>,
}

impl Binder {
    /// Whether the variable is free as the point of evaluation, and no
    /// further variable of its name reaches that: not in
    /// `Integral(x, x, (x, 0, 1))`.
    fn leaves_free(&self, name: &Name) -> bool {
        (name.point.as_ref())
            .is_some_and(|reach| reach.iter().all(|&i| self.names[i].symbol != name.symbol))
    }
}

impl Opened {
    /// `e` opened, or None when its node binds nothing.
    pub fn open(e: &Expr) -> Result<Option<Self>> {
        match Binder::of(e)? {
            Some(binder) => Self::with(e, binder, |_, _| true).map(Some),
            None => Ok(None),
        }
    }

    /// `e` opened with dummies only for the variables that are not free in
    /// it, or None when there are none: the `x` of `Derivative(f(x), x)` is
    /// the point of evaluation too, and what is known of it holds inside.
    pub fn open_hidden(e: &Expr) -> Result<Option<Self>> {
        match Binder::of(e)? {
            Some(binder) if !binder.names.iter().all(|n| binder.leaves_free(n)) => {
                Self::with(e, binder, |binder, n| !binder.leaves_free(n)).map(Some)
            }
            _ => Ok(None),
        }
    }

    fn with(e: &Expr, binder: Binder, renamed: impl Fn(&Binder, &Name) -> bool) -> Result<Self> {
        let dummies = (binder.names.iter())
            .map(|n| {
                if renamed(&binder, n) {
                    fresh(&n.symbol)
                } else {
                    Ok(n.symbol.clone())
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let mut parts = Vec::with_capacity(binder.parts.len());
        for part in &binder.parts {
            let mut map = ExprMap::default();
            for &i in &part.scope {
                map.entry(binder.names[i].symbol.clone())
                    .or_insert_with(|| dummies[i].clone());
            }
            parts.push(rename_free(binder.at(e.args(), part.place), &map)?);
        }
        Ok(Opened {
            node: e.clone(),
            binder,
            dummies,
            parts,
        })
    }

    /// The variables, each with the dummy that stands for it.
    pub fn variables(&self) -> impl Iterator<Item = (&Expr, &Expr)> {
        self.binder
            .names
            .iter()
            .map(|n| &n.symbol)
            .zip(&self.dummies)
    }

    /// The parts of the binder that are expressions, its variables being
    /// dummies there, each with whether it is a variable: only the expressions
    /// inside it can be replaced, not the part itself.
    pub fn places(&self) -> impl DoubleEndedIterator<Item = (Expr, bool)> {
        let variable = |p: &Part| matches!(p.place, Place::Within(_));
        (self.binder.parts.iter().map(variable))
            .collect::<Vec<_>>()
            .into_iter()
            .zip(self.parts.clone())
            .map(|(v, e)| (e, v))
    }

    /// Whether variable `i` cannot have its name back: a part it reaches
    /// contains that name free, or a variable of an outer binder that will
    /// get the same name.
    fn clashes(&self, i: usize, name: &Expr, parts: &[Expr], outer: &ExprMap<Expr>) -> bool {
        let c = name.context();
        self.binder
            .parts
            .iter()
            .zip(parts)
            .filter(|(p, _)| p.scope.contains(&i))
            .any(|(_, part)| {
                if !matches!(name.node(), Node::Symbol(_)) && crate::traverse::has(part, name) {
                    return true;
                }
                c.free_symbols(part).iter().any(|s| {
                    match self.dummies.iter().position(|d| d == s) {
                        Some(j) => j > i && self.binder.names[j].symbol == *name,
                        None => s == name || outer.get(s) == Some(name),
                    }
                })
            })
    }

    /// The binder with its parts replaced and its variables named again.
    /// `outer` has the names of the dummies of binders around it.
    pub fn close(self, parts: Vec<Expr>, outer: &ExprMap<Expr>) -> Result<Expr> {
        if parts == self.parts {
            return Ok(self.node);
        }
        let c = self.node.context();
        let names = &self.binder.names;
        let derivative = matches!(self.node.node(), Node::Compound(Compound::Derivative, _));
        let mut variables: Vec<Expr> = names.iter().map(|n| n.symbol.clone()).collect();
        for (part, value) in self.binder.parts.iter().zip(&parts) {
            if let Place::Within(i) = part.place {
                variables[i] = value.clone();
            }
        }
        let mut kept = Vec::with_capacity(names.len());
        for (i, variable) in variables.iter().enumerate() {
            kept.push(
                self.clashes(i, variable, &parts, outer)
                    || (*variable != names[i].symbol && !c.diff_wrt(variable)?),
            );
        }
        let mut back = ExprMap::default();
        for (i, variable) in variables.iter().enumerate() {
            if !kept[i] {
                back.insert(self.dummies[i].clone(), variable.clone());
            }
        }
        let mut changes = Vec::new();
        for (part, value) in self.binder.parts.iter().zip(&parts) {
            changes.push((part.place, replace(value, &back)?));
        }
        for (place, held) in &self.binder.slots {
            let renamed = held
                .iter()
                .map(|&i| {
                    let new = if kept[i] {
                        &self.dummies[i]
                    } else {
                        &variables[i]
                    };
                    (names[i].symbol.clone(), new.clone())
                })
                .filter(|(old, new)| old != new)
                .collect();
            let slot = self.binder.at(self.node.args(), *place);
            changes.push((*place, replace(slot, &renamed)?));
        }
        let mut args = put(self.node.args(), changes.into_iter())?;
        // A renamed variable that also named the point of evaluation: say
        // where the node is evaluated.
        let (mut moved, mut points) = (Vec::new(), Vec::new());
        for (i, name) in names.iter().enumerate() {
            if !(kept[i] && name.is_point()) {
                continue;
            }
            if derivative {
                moved.push(self.dummies[i].clone());
                points.push(variables[i].clone());
            } else {
                args[i + 1] = c.tuple(&[self.dummies[i].clone(), variables[i].clone()])?;
            }
        }
        let node = rebuild(&self.node, args)?;
        if moved.is_empty() {
            Ok(node)
        } else {
            c.subs_node(&node, &moved, &points)
        }
    }
}
