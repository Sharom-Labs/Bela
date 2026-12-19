//! Diagrams: premises (morphisms with their properties, closed under
//! composition), conclusions, and the objects of the premises.
//!
//! The closure adds, with each new premise, the identities of its ends,
//! its composites with the premises already there (the properties of a
//! composite are those its parts share) and its components. As in SymPy,
//! the composites are taken with the premises present at that point, so the
//! order of the premises matters: `premises` keeps it, as SymPy's dicts do.

use super::{Cat, OrdMap, Role};
use crate::{Compound, Error, Expr, Node, Result};

/// Morphisms given to `Diagram`: a list (no properties), or morphisms
/// with their properties.
#[derive(Clone, Debug)]
pub enum Morphisms {
    List(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
}

/// A diagram, as the arguments of SymPy's `Diagram`.
#[derive(Clone, Debug)]
pub struct Diagram {
    pub premises: OrdMap<Expr, Expr>,
    pub conclusions: OrdMap<Expr, Expr>,
    /// The `FiniteSet` of the objects.
    pub objects: Expr,
}

impl Cat<'_> {
    /// `Diagram(premises, conclusions)`. Conclusions with an end outside
    /// the objects of the premises are dropped.
    pub fn diagram(
        &self,
        premises: Option<&Morphisms>,
        conclusions: Option<&Morphisms>,
    ) -> Result<Diagram> {
        let mut d = Diagram {
            premises: OrdMap::new(),
            conclusions: OrdMap::new(),
            objects: self.ctx.empty_set(),
        };
        let empty = self.ctx.empty_set();
        match premises {
            Some(Morphisms::List(ms)) => {
                for m in ms {
                    d.objects = self.add_objects(&d.objects, m)?;
                    self.add_closure(&mut d.premises, m, &empty, true, true)?;
                }
            }
            Some(Morphisms::Dict(items)) => {
                for (m, props) in items {
                    d.objects = self.add_objects(&d.objects, m)?;
                    let props = self.props_set(props)?;
                    self.add_closure(&mut d.premises, m, &props, true, true)?;
                }
            }
            None => {}
        }
        match conclusions {
            Some(Morphisms::List(ms)) => {
                for m in ms {
                    if self.contains_true(&d.objects, &self.domain(m)?)?
                        && self.contains_true(&d.objects, &self.codomain(m)?)?
                    {
                        self.add_closure(&mut d.conclusions, m, &empty, false, false)?;
                    }
                }
            }
            Some(Morphisms::Dict(items)) => {
                for (m, props) in items {
                    if self.ctx.set_in(&d.objects, &self.domain(m)?)?
                        && self.ctx.set_in(&d.objects, &self.codomain(m)?)?
                    {
                        let props = self.props_set(props)?;
                        self.add_closure(&mut d.conclusions, m, &props, false, false)?;
                    }
                }
            }
            None => {}
        }
        Ok(d)
    }

    fn add_objects(&self, objects: &Expr, m: &Expr) -> Result<Expr> {
        let ends = self
            .ctx
            .finite_set(vec![self.domain(m)?, self.codomain(m)?], true)?;
        self.ctx.set_union(vec![objects.clone(), ends], true)
    }

    /// `objects.contains(x) is S.true`.
    fn contains_true(&self, objects: &Expr, x: &Expr) -> Result<bool> {
        Ok(matches!(
            self.ctx.set_contains(objects, x)?.node(),
            Node::Special(crate::Special::True)
        ))
    }

    /// The properties as a set: `FiniteSet(*props)` of an iterable,
    /// `FiniteSet(props)` of anything else.
    pub fn props_set(&self, props: &Expr) -> Result<Expr> {
        match props.node() {
            Node::Compound(Compound::FiniteSet | Compound::EmptySet, _) => Ok(props.clone()),
            Node::Compound(Compound::Tuple, a) => self.ctx.finite_set(a.to_vec(), true),
            _ if crate::set_node::is_set(props) => {
                let elements = self.ctx.set_elements(props)?;
                self.ctx.finite_set(elements, true)
            }
            _ => self.ctx.finite_set(vec![props.clone()], true),
        }
    }

    /// `d[key] = d[key] | value`, or `d[key] = value` for a new key; whether
    /// the key was there.
    fn union_into(&self, d: &mut OrdMap<Expr, Expr>, key: Expr, value: &Expr) -> Result<bool> {
        match d.get_mut(&key) {
            Some(old) => {
                *old = self.ctx.set_union(vec![old.clone(), value.clone()], true)?;
                Ok(true)
            }
            None => {
                d.insert(key, value.clone());
                Ok(false)
            }
        }
    }

    fn add_closure(
        &self,
        d: &mut OrdMap<Expr, Expr>,
        m: &Expr,
        props: &Expr,
        add_identities: bool,
        recurse_composites: bool,
    ) -> Result<()> {
        if self.union_into(d, m.clone(), props)? {
            return Ok(());
        }
        let role = self.role(m);
        if role == Some(Role::Identity) {
            if !is_empty_set(props) {
                return Err(Error::InvalidArgument(
                    "Instances of IdentityMorphism cannot have properties.".into(),
                ));
            }
            return Ok(());
        }
        let empty = self.ctx.empty_set();
        let (dom, cod) = (self.domain(m)?, self.codomain(m)?);
        if add_identities {
            self.union_into(d, self.identity(None, &dom)?, &empty)?;
            self.union_into(d, self.identity(None, &cod)?, &empty)?;
        }
        let existing: Vec<(Expr, Expr)> = d.items().to_vec();
        for (e, e_props) in &existing {
            let shared = self
                .ctx
                .set_intersection(vec![e_props.clone(), props.clone()], true)?;
            if dom == self.codomain(e)? {
                self.union_into(d, self.compose(m, e)?, &shared)?;
            }
            if cod == self.domain(e)? {
                self.union_into(d, self.compose(e, m)?, &shared)?;
            }
        }
        if role == Some(Role::Composite) && recurse_composites {
            for c in self.components(m).to_vec() {
                self.add_closure(d, &c, &empty, add_identities, true)?;
            }
        }
        Ok(())
    }

    /// `d.hom(A, B)`: the premises and the conclusions from `a` to `b`, as
    /// two sets.
    pub fn hom(&self, d: &Diagram, a: &Expr, b: &Expr) -> Result<(Expr, Expr)> {
        let pick = |m: &OrdMap<Expr, Expr>| -> Result<Expr> {
            let mut v = vec![];
            for k in m.keys() {
                if self.domain(k)? == *a && self.codomain(k)? == *b {
                    v.push(k.clone());
                }
            }
            self.ctx.finite_set(v, true)
        };
        Ok((pick(&d.premises)?, pick(&d.conclusions)?))
    }

    /// `d.is_subdiagram(other)`: every premise and conclusion of `other` is
    /// one of `d`, with the same properties.
    pub fn is_subdiagram(&self, d: &Diagram, other: &Diagram) -> bool {
        let within = |small: &OrdMap<Expr, Expr>, big: &OrdMap<Expr, Expr>| {
            small.iter().all(|(m, p)| big.get(m) == Some(p))
        };
        within(&other.premises, &d.premises) && within(&other.conclusions, &d.conclusions)
    }

    /// `d.subdiagram_from_objects(objects)`: the premises and conclusions
    /// between `objects`, which must be a subset of the objects of `d`.
    pub fn subdiagram_from_objects(&self, d: &Diagram, objects: &Expr) -> Result<Diagram> {
        if self.ctx.set_is_subset(objects, &d.objects)? != Some(true) {
            return Err(Error::InvalidArgument(
                "Supplied objects should all belong to the diagram.".into(),
            ));
        }
        let pick = |m: &OrdMap<Expr, Expr>| -> Result<Vec<(Expr, Expr)>> {
            let mut v = vec![];
            for (k, p) in m.iter() {
                if self.contains_true(objects, &self.domain(k)?)?
                    && self.contains_true(objects, &self.codomain(k)?)?
                {
                    v.push((k.clone(), p.clone()));
                }
            }
            Ok(v)
        };
        let premises = Morphisms::Dict(pick(&d.premises)?);
        let conclusions = Morphisms::Dict(pick(&d.conclusions)?);
        self.diagram(Some(&premises), Some(&conclusions))
    }

    /// `default_sort_key(d)`. A `Dict` keys its items sorted by their own
    /// keys (its `_sorted_args`), not in the order of its arguments, so the
    /// key is that of a stand-in `Diagram` node over such `Dict`s.
    pub fn diagram_sort_key(&self, d: &Diagram) -> Result<crate::order::Key> {
        let dict = |items: &OrdMap<Expr, Expr>| -> Result<Expr> {
            let mut args = vec![];
            for (k, v) in items.iter() {
                args.push(self.ctx.tuple(&[k.clone(), v.clone()])?);
            }
            args.sort_by_cached_key(crate::order::sort_key);
            self.ctx.opaque(&self.cls.dict, &args)
        };
        let args = [dict(&d.premises)?, dict(&d.conclusions)?, d.objects.clone()];
        Ok(crate::order::sort_key(
            &self.ctx.opaque(&self.cls.diagram, &args)?,
        ))
    }
}

pub(crate) fn is_empty_set(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::EmptySet, _))
}
