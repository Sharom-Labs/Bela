//! `evaluate_deltas` and `substitute_dummies`: the canonical renaming of
//! the dummy indices of each term (`_get_ordered_dummies`).
#[allow(unused_imports)]
use crate::prelude::*;
use std::cell::Cell;
use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::{SqClass, fact, sq_class};
use crate::display::settings::StrSettings;
use crate::display::str::StrPrinter;
use crate::expr::Func;
use crate::order::sympy_args;
use crate::{Expr, Node, Result};

thread_local! {
    /// `_symbol_factory`'s counter.
    static COUNTER: Cell<u64> = const { Cell::new(0) };
}

/// Whether no `_symbol_factory` scope is open (see `crate::par`).
pub(crate) fn at_default() -> bool {
    COUNTER.get() == 0
}

/// The pretty letters of `substitute_dummies(new_indices=True)`.
#[derive(Clone, Debug, Default)]
pub struct PrettyIndices {
    pub above: String,
    pub below: String,
    pub general: String,
}

fn is_dummy(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(s) if s.dummy_index().is_some())
}

/// `expr.atoms(Dummy)`, in traversal order.
fn dummies_of(e: &Expr) -> Vec<Expr> {
    crate::traverse::post_order(std::slice::from_ref(e))
        .into_iter()
        .filter(is_dummy)
        .collect()
}

/// `KeyPrinter().doprint(e)`: `str` with each dummy as
/// `(name_dummyindex)`.
fn kprint(e: &Expr) -> String {
    let mut p = StrPrinter::new(StrSettings::default());
    p.set_hook(Box::new(|x: &Expr, _| match x.node() {
        Node::Symbol(s) => s
            .dummy_index()
            .map(|i| format!("({}_{})", s.name(), i.to_big())),
        _ => None,
    }));
    p.print_at(e, 0, false)
}

/// A position in a dummy's key: `'u'`/`'l'` or a string offset.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Pos {
    Str(&'static str),
    Int(usize),
}

impl Ord for Pos {
    fn cmp(&self, o: &Self) -> Ordering {
        match (self, o) {
            (Pos::Str(a), Pos::Str(b)) => a.cmp(b),
            (Pos::Int(a), Pos::Int(b)) => a.cmp(b),
            (Pos::Int(_), Pos::Str(_)) => Ordering::Less,
            (Pos::Str(_), Pos::Int(_)) => Ordering::Greater,
        }
    }
}
impl PartialOrd for Pos {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// The key of a dummy in `_get_ordered_dummies`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct DumKey {
    mask: char,
    masked: Vec<String>,
    pos: Option<(Pos, Pos)>,
}

fn has_dups<T: PartialEq>(v: &[T]) -> bool {
    v.iter().enumerate().any(|(i, a)| v[..i].contains(a))
}

fn mask_of(d: &Expr) -> char {
    if fact(d, "below_fermi") {
        '0'
    } else if fact(d, "above_fermi") {
        '1'
    } else {
        '2'
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SecondquantDummiesContext {
    /// `evaluate_deltas(e)`: the Kronecker deltas of each product
    /// evaluated by substituting a summed index.
    fn sq_evaluate_deltas(&self, e: &Expr) -> Result<Expr>;
    /// `substitute_dummies(expr, new_indices, pretty_indices)`.
    fn sq_substitute_dummies(
        &self,
        expr: &Expr,
        new_indices: bool,
        pretty: &PrettyIndices,
    ) -> Result<Expr>;
    /// `_get_ordered_dummies(mul)`: the dummies of a term in the order
    /// given by the structure of the factors they appear in.
    fn sq_ordered_dummies(&self, mul: &Expr) -> Result<Vec<Expr>>;
}

impl SecondquantDummiesContext for crate::Context {
    fn sq_evaluate_deltas(&self, e: &Expr) -> Result<Expr> {
        match e.node() {
            Node::Add(_) => {
                let terms = sympy_args(e)
                    .iter()
                    .map(|t| self.sq_evaluate_deltas(t))
                    .collect::<Result<Vec<_>>>()?;
                Ok(self.add_(terms))
            }
            Node::Mul(_) => {
                let mut deltas = Vec::new();
                let mut indices: Vec<(Expr, usize)> = Vec::new();
                for i in sympy_args(e) {
                    for s in self.free_symbols(&i) {
                        match indices.iter_mut().find(|(k, _)| *k == s) {
                            Some(entry) => entry.1 += 1,
                            None => indices.push((s, 0)),
                        }
                    }
                    if matches!(i.node(), Node::Func(Func::KroneckerDelta, _)) {
                        deltas.push(i);
                    }
                }
                let count = |s: &Expr| indices.iter().find(|(k, _)| k == s).map_or(0, |(_, n)| *n);
                let mut e = e.clone();
                for d in &deltas {
                    let props =
                        bela_core::build::kronecker::kronecker_fermi(&d.args()[0], &d.args()[1]);
                    let (pref, kill) = if props[5] {
                        (&d.args()[1], &d.args()[0])
                    } else {
                        (&d.args()[0], &d.args()[1])
                    };
                    if matches!(kill.node(), Node::Symbol(_)) && count(kill) > 0 {
                        e = self.subs(&e, kill, pref)?;
                        if deltas.len() > 1 {
                            return self.sq_evaluate_deltas(&e);
                        }
                    } else if matches!(pref.node(), Node::Symbol(_)) && count(pref) > 0 && props[4]
                    {
                        e = self.subs(&e, pref, kill)?;
                        if deltas.len() > 1 {
                            return self.sq_evaluate_deltas(&e);
                        }
                    }
                }
                Ok(e)
            }
            _ => Ok(e.clone()),
        }
    }
    fn sq_substitute_dummies(
        &self,
        expr: &Expr,
        new_indices: bool,
        pretty: &PrettyIndices,
    ) -> Result<Expr> {
        let letter = |letters: &str, n: usize, prefix: &str| -> String {
            match letters.chars().nth(n) {
                Some(c) => c.to_string(),
                None => format!("{prefix}_{}", n - letters.chars().count()),
            }
        };
        let mut aboves = Vec::new();
        let mut belows = Vec::new();
        let mut generals = Vec::new();
        let mut dummies = dummies_of(expr);
        if !new_indices {
            dummies.sort_by_key(crate::order::sort_key);
        }
        let (mut a, mut i, mut p) = (0, 0, 0);
        for d in dummies {
            let (list, name) = if fact(&d, "above_fermi") {
                a += 1;
                (&mut aboves, letter(&pretty.above, a - 1, "a"))
            } else if fact(&d, "below_fermi") {
                i += 1;
                (&mut belows, letter(&pretty.below, i - 1, "i"))
            } else {
                p += 1;
                (&mut generals, letter(&pretty.general, p - 1, "p"))
            };
            if new_indices {
                let Node::Symbol(s) = d.node() else {
                    unreachable!()
                };
                let custom: Vec<(String, bool)> = s
                    .custom_assumptions()
                    .iter()
                    .map(|(k, v)| (k.to_string(), *v))
                    .collect();
                // The replacement is constructed from assumptions0, not
                // only from the keywords originally supplied to the index.
                list.push(self.symbol_custom(Some(&name), s.assumptions(), &custom, Some(None))?);
            } else {
                list.push(d);
            }
        }
        let expr = self.expand(expr)?;
        let terms = self.make_add_args(&expr);
        let mut new_terms = Vec::with_capacity(terms.len());
        for term in terms {
            let (mut bi, mut ai, mut pi) = (belows.iter(), aboves.iter(), generals.iter());
            let ordered = self.sq_ordered_dummies(&term)?;
            let mut subsdict: Vec<(Expr, Expr)> = Vec::new();
            for d in ordered {
                let next = if fact(&d, "below_fermi") {
                    bi.next()
                } else if fact(&d, "above_fermi") {
                    ai.next()
                } else {
                    pi.next()
                };
                let next =
                    next.ok_or_else(|| crate::Error::InvalidArgument("StopIteration".into()))?;
                subsdict.push((d, next.clone()));
            }
            let lookup = |k: &Expr| {
                subsdict
                    .iter()
                    .find(|(x, _)| x == k)
                    .map(|(_, v)| v.clone())
            };
            let mut subslist = Vec::new();
            let mut final_subs: Vec<(Expr, Expr)> = Vec::new();
            for (k, v) in &subsdict {
                if k == v {
                    continue;
                }
                if let Some(vv) = lookup(v) {
                    if lookup(&vv).is_some() {
                        let x = self.dummy(Some("x"), &[], None)?;
                        subslist.push((k.clone(), x.clone()));
                        final_subs.push((x, v.clone()));
                    } else {
                        final_subs.insert(0, (k.clone(), v.clone()));
                    }
                } else {
                    subslist.push((k.clone(), v.clone()));
                }
            }
            subslist.extend(final_subs);
            new_terms.push(bela_integrals::risch::basics::subs_seq(
                self, &term, &subslist,
            )?);
        }
        Ok(self.add_(new_terms))
    }
    fn sq_ordered_dummies(&self, mul: &Expr) -> Result<Vec<Expr>> {
        // the factors (a dict in SymPy: equal factors merge)
        let mut facs: Vec<Expr> = Vec::new();
        for f in self.make_mul_args(mul) {
            if !facs.contains(&f) {
                facs.push(f);
            }
        }
        let fac_dum: Vec<Vec<Expr>> = facs
            .iter()
            .map(|f| {
                let mut v = dummies_of(f);
                v.dedup();
                v
            })
            .collect();
        let fac_repr: Vec<String> = facs.iter().map(kprint).collect();
        let mut all_dums: Vec<Expr> = Vec::new();
        for ds in &fac_dum {
            for d in ds {
                if !all_dums.contains(d) {
                    all_dums.push(d.clone());
                }
            }
        }
        all_dums.sort_by_key(crate::order::sort_key);
        let dum_repr: Vec<String> = all_dums.iter().map(kprint).collect();
        let repr_of = |d: &Expr| &dum_repr[all_dums.iter().position(|x| x == d).unwrap()];
        let key = |d: &Expr| -> DumKey {
            let dumstruct: Vec<usize> = (0..facs.len())
                .filter(|&f| fac_dum[f].contains(d))
                .collect();
            let mut other: Vec<Expr> = Vec::new();
            for &f in &dumstruct {
                for x in &fac_dum[f] {
                    if x != d && !other.contains(x) {
                        other.push(x.clone());
                    }
                }
            }
            let mut masked_facs: Vec<String> =
                dumstruct.iter().map(|&f| fac_repr[f].clone()).collect();
            for d2 in &other {
                let m = mask_of(d2).to_string();
                masked_facs = masked_facs
                    .iter()
                    .map(|s| s.replace(repr_of(d2), &m))
                    .collect();
            }
            let md = mask_of(d).to_string();
            let mut all_masked: Vec<String> = masked_facs
                .iter()
                .map(|s| s.replace(repr_of(d), &md))
                .collect();
            if has_dups(&all_masked) {
                all_masked.sort();
                return DumKey {
                    mask: mask_of(d),
                    masked: all_masked,
                    pos: None,
                };
            }
            let mut order: Vec<usize> = (0..dumstruct.len()).collect();
            order.sort_by(|&x, &y| all_masked[x].cmp(&all_masked[y]));
            let mut pos_val = Vec::new();
            for &o in &order {
                let fac = &facs[dumstruct[o]];
                match sq_class(fac) {
                    Some(SqClass::AntiSymmetricTensor) => {
                        if fac.args()[1].args().contains(d) {
                            pos_val.push(Pos::Str("u"));
                        }
                        if fac.args()[2].args().contains(d) {
                            pos_val.push(Pos::Str("l"));
                        }
                    }
                    Some(k) if k.is_creator() => pos_val.push(Pos::Str("u")),
                    Some(k) if k.is_annihilator() => pos_val.push(Pos::Str("l")),
                    Some(SqClass::NO) => {
                        for op in sympy_args(&fac.args()[0]) {
                            if self.sq_has(&op, d) {
                                if sq_class(&op).is_some_and(SqClass::is_creator) {
                                    pos_val.push(Pos::Str("u"));
                                } else {
                                    pos_val.push(Pos::Str("l"));
                                }
                            }
                        }
                    }
                    _ => {
                        let s = &masked_facs[o];
                        let r = repr_of(d);
                        let mut from = 0;
                        while let Some(at) = s.get(from..).and_then(|t| t.find(r.as_str())) {
                            pos_val.push(Pos::Int(from + at));
                            from += at + 1;
                        }
                    }
                }
            }
            all_masked.sort();
            let first = pos_val.first().cloned().unwrap_or(Pos::Int(0));
            let last = pos_val.last().cloned().unwrap_or(Pos::Int(0));
            DumKey {
                mask: mask_of(d),
                masked: all_masked,
                pos: Some((first, last)),
            }
        };
        let keys: Vec<DumKey> = all_dums.iter().map(key).collect();
        let mut idx: Vec<usize> = (0..all_dums.len()).collect();
        idx.sort_by(|&x, &y| keys[x].cmp(&keys[y]));
        let mut result: Vec<Expr> = idx.iter().map(|&i| all_dums[i].clone()).collect();
        if has_dups(&keys) {
            let mut groups: BTreeMap<DumKey, Vec<Expr>> = BTreeMap::new();
            for (d, k) in all_dums.iter().zip(&keys) {
                groups.entry(k.clone()).or_default().push(d.clone());
            }
            let groups: Vec<Vec<Expr>> = groups.into_values().filter(|g| g.len() >= 2).collect();
            result = self.sq_determine_ambiguous(mul, result, groups)?;
        }
        Ok(result)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SecondquantDummiesContextInternal {
    /// `_determine_ambiguous(term, ordered, ambiguous_groups)`.
    fn sq_determine_ambiguous(
        &self,
        term: &Expr,
        ordered: Vec<Expr>,
        groups: Vec<Vec<Expr>>,
    ) -> Result<Vec<Expr>>;
}

impl SecondquantDummiesContextInternal for crate::Context {
    fn sq_determine_ambiguous(
        &self,
        term: &Expr,
        mut ordered: Vec<Expr>,
        mut groups: Vec<Vec<Expr>>,
    ) -> Result<Vec<Expr>> {
        let all_ambiguous: Vec<Expr> = groups.iter().flatten().cloned().collect();
        let mut all_ordered: Vec<Expr> = ordered
            .iter()
            .filter(|d| !all_ambiguous.contains(d))
            .cloned()
            .collect();
        if all_ordered.is_empty() {
            let d = ordered
                .iter()
                .find(|d| groups[0].contains(d))
                .cloned()
                .unwrap();
            groups[0].retain(|x| *x != d);
            all_ordered.push(d);
        }
        crate::install();
        let stored = COUNTER.get();
        let scope = crate::unwind::OnDrop(|| COUNTER.set(stored));
        let mut subslist = Vec::new();
        for d in ordered.iter().filter(|d| all_ordered.contains(d)) {
            let n = COUNTER.get();
            COUNTER.set(n + 1);
            subslist.push((d.clone(), self.symbol(&format!("_]\"]_{n}"))));
        }
        let newterm = bela_integrals::risch::basics::subs_seq(self, term, &subslist)?;
        let neworder = self.sq_ordered_dummies(&newterm);
        drop(scope);
        let neworder = neworder?;
        for group in &groups {
            let mut ordered_group: Vec<Expr> = neworder
                .iter()
                .filter(|d| group.contains(d))
                .cloned()
                .collect();
            ordered_group.reverse();
            let mut result = Vec::with_capacity(ordered.len());
            for d in &ordered {
                if group.contains(d) {
                    result.push(ordered_group.pop().unwrap_or_else(|| d.clone()));
                } else {
                    result.push(d.clone());
                }
            }
            ordered = result;
        }
        Ok(ordered)
    }
}
