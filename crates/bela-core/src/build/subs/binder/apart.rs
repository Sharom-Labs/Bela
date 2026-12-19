//! Keeping replacements out of scopes they don't belong to. A symbol in a
//! replacement means the free symbol of that name, so before a replacement
//! goes into the scope of a variable with that name, the variable becomes
//! a dummy: `Integral(x*y, (x, 0, z))` at `y = x` is
//! `Integral(_x*x, (_x, 0, z))`.
//!
//! A binder is looked at only when it has a variable the replacement
//! mentions, so expressions without binders pay a match on the node's kind
//! and other binders a look at their variables.

use std::cell::RefCell;

use super::rename::{rebuild, rename_own, rename_own_and};
use super::{Binder, Name, Part, Place, fresh, may_bind, rename_free};
use crate::build::memo::Lru;
use crate::hash::{ExprMap, ExprSet};
use crate::recursion::nested;
use crate::traverse::{has, has_node, post_order};
use crate::{Compound, Context, Expr, Node, Result};

thread_local! {
    /// The dummies that stand for a variable of a name, by (context, name,
    /// number). Reusing them gives a substitution made twice one answer. A
    /// dummy is only used where it doesn't occur yet.
    static STAND_INS: RefCell<Lru<(usize, Expr, usize), Expr>> = RefCell::default();
}

/// Empty the memo of dummies.
pub(crate) fn clear_memo() {
    let old = STAND_INS.with(|m| std::mem::take(&mut *m.borrow_mut()));
    drop(old);
}

/// A dummy for the variable `name` that `taken` doesn't have.
fn stand_in(name: &Expr, taken: &ExprSet) -> Result<Expr> {
    let context = std::sync::Arc::as_ptr(&name.context().0) as usize;
    for number in 0.. {
        let key = (context, name.clone(), number);
        let known = STAND_INS.with(|m| m.borrow_mut().get(&key));
        let dummy = match known {
            Some(dummy) => dummy,
            None => {
                let dummy = fresh(name)?;
                let retired = STAND_INS.with(|m| {
                    let mut m = m.borrow_mut();
                    m.insert_if_absent(key, dummy.clone());
                    m.take_retired()
                });
                drop(retired);
                dummy
            }
        };
        if !taken.contains(&dummy) {
            return Ok(dummy);
        }
    }
    unreachable!("finitely many dummies are taken")
}

/// A stand-in for each variable of `binder`, none of them in `around`.
fn stand_ins<'a>(binder: &Binder, around: impl Iterator<Item = &'a Expr>) -> Result<Vec<Expr>> {
    let mut taken: ExprSet = around
        .flat_map(|e| post_order(std::slice::from_ref(e)))
        .filter(|n| matches!(n.node(), Node::Symbol(_)))
        .collect();
    let mut out = Vec::with_capacity(binder.names.len());
    for n in &binder.names {
        let dummy = stand_in(&n.symbol, &taken)?;
        taken.insert(dummy.clone());
        out.push(dummy);
    }
    Ok(out)
}

/// Whether `symbols`, the free symbols of `value`, have the variable
/// `name`, or `value` has it when it is not a symbol (`f(x)`).
fn mentions(value: &Expr, symbols: &ExprSet, name: &Expr) -> bool {
    // A random symbol is its own free symbol; the parameters of its
    // distribution are not in scope.
    fn outside_symbols(e: &Expr, symbols: &ExprSet, name: &Expr) -> bool {
        e == name
            || !symbols.contains(e)
                && (e.args().iter()).any(|a| has(a, name) && outside_symbols(a, symbols, name))
    }
    match name.node() {
        Node::Symbol(_) => symbols.contains(name),
        _ => has(value, name) && outside_symbols(value, symbols, name),
    }
}

/// Whether a variable of the binder `e` is in `symbols`, where that is
/// quick to tell: the variables are known to be symbols.
fn binds_one_of(e: &Expr, symbols: &ExprSet) -> Option<bool> {
    let Node::Compound(k, args) = e.node() else {
        return None;
    };
    let any = |variables: &mut dyn Iterator<Item = Option<&Expr>>| {
        let mut found = false;
        for v in variables {
            let v = v.filter(|v| matches!(v.node(), Node::Symbol(_)))?;
            found |= symbols.contains(v);
        }
        Some(found)
    };
    match k {
        Compound::Limit => any(&mut std::iter::once(args.get(1))),
        Compound::ConditionSet => any(&mut std::iter::once(args.first())),
        Compound::Lambda => any(&mut args[0].args().iter().map(Some)),
        Compound::Subs => any(&mut args[1].args().iter().map(Some)),
        _ if k.has_limits() => any(&mut args[1..].iter().map(|l| l.args().first())),
        _ => None,
    }
}

impl Binder {
    /// What variable `i` reaches: parts, and points where the node is
    /// evaluated, with the variables that reach them. The target of a limit
    /// counts, as `Limit` doesn't allow its variable there.
    fn reached<'e>(
        &'e self,
        e: &'e Expr,
        i: usize,
    ) -> impl Iterator<Item = (&'e Expr, &'e [usize])> {
        let target = |p: &Part| {
            matches!(e.node(), Node::Compound(Compound::Limit, _)) && p.place == Place::Arg(2)
        };
        let parts = self
            .parts
            .iter()
            .filter(move |p| p.scope.contains(&i) || target(p))
            .map(|p| (self.at(e.args(), p.place), p.scope.as_slice()));
        let points = self.names.iter().filter_map(move |n| {
            let reach = n.point.as_ref().filter(|reach| reach.contains(&i))?;
            Some((&n.symbol, reach.as_slice()))
        });
        parts.chain(points)
    }

    /// `part`, which the variables `scope` reach, with `dummies` for those
    /// `hidden`.
    fn masked(
        &self,
        part: &Expr,
        scope: &[usize],
        dummies: &[Expr],
        hidden: impl Fn(&Name) -> bool,
    ) -> Result<Expr> {
        let mut map = ExprMap::default();
        for &i in scope {
            if hidden(&self.names[i]) {
                map.entry(self.names[i].symbol.clone())
                    .or_insert_with(|| dummies[i].clone());
            }
        }
        rename_free(part, &map)
    }
}

/// Whether `old` is an applied undefined function: `f(x)`, replaced inside
/// the scope of `x`, means the function's values there.
fn is_function_value(old: &Expr) -> bool {
    matches!(old.node(), Node::Apply(head, _) if head.is_undefined())
}

/// One substitution `old -> new`, as binders see it.
pub(crate) struct Replaced {
    old: Expr,
    new: Expr,
    old_symbols: ExprSet,
    new_symbols: ExprSet,
}

impl Replaced {
    pub(crate) fn new(old: &Expr, new: &Expr) -> Self {
        let symbols = |e: &Expr| match e.node() {
            Node::Symbol(_) => ExprSet::from_iter([e.clone()]),
            Node::Number(_) => ExprSet::default(),
            _ => e.context().free_symbols(e),
        };
        Replaced {
            old: old.clone(),
            new: new.clone(),
            old_symbols: symbols(old),
            new_symbols: symbols(new),
        }
    }

    pub(crate) fn is(&self, old: &Expr, new: &Expr) -> bool {
        self.old == *old && self.new == *new
    }

    /// Whether `old` can't be in the scope of the variable `name`: it is
    /// the variable, or has it or is in it.
    pub(crate) fn hidden_by(&self, name: &Expr) -> bool {
        *name == self.old
            || (!matches!(name.node(), Node::Symbol(_)) && has(name, &self.old))
            || (!is_function_value(&self.old) && mentions(&self.old, &self.old_symbols, name))
    }

    /// Whether `old` is in `part`.
    fn changes(&self, part: &Expr) -> Result<bool> {
        let c = part.context();
        let symbols = c.free_symbols(part);
        if matches!(self.old.node(), Node::Symbol(_)) {
            return Ok(symbols.contains(&self.old));
        }
        Ok(self.old_symbols.is_subset(&symbols) && c.subs_(part, &self.old, &self.new)? != *part)
    }

    /// `e` with the variables of its own node renamed that `new` would be
    /// captured by, and their new names, which `around` doesn't have; None
    /// when there are none. A derivative states where it is evaluated
    /// instead (`Derivative._eval_subs`).
    pub(crate) fn apart(&self, e: &Expr, around: &[Expr]) -> Result<Option<(Expr, Vec<Expr>)>> {
        if matches!(e.node(), Node::Compound(Compound::Derivative, _))
            || binds_one_of(e, &self.new_symbols) == Some(false)
        {
            return Ok(None);
        }
        let Some(binder) = Binder::of(e)? else {
            return Ok(None);
        };
        let function = is_function_value(&self.old);
        // `f(x) -> x**2`: this `x` is the variable.
        let meant = |n: &Name| function && mentions(&self.old, &self.old_symbols, &n.symbol);
        let captures = |n: &Name| {
            !meant(n)
                && (mentions(&self.new, &self.new_symbols, &n.symbol)
                    // `x` in the scope of `f(x)`
                    || (!n.is_point()
                        && !matches!(n.symbol.node(), Node::Symbol(_))
                        && n.symbol != self.old
                        && has(&n.symbol, &self.old)))
        };
        if !binder.names.iter().any(captures) {
            return Ok(None);
        }
        let dummies = stand_ins(&binder, [e, &self.old, &self.new].into_iter().chain(around))?;
        let mut to = Vec::new();
        for (i, name) in binder.names.iter().enumerate() {
            if !captures(name) {
                continue;
            }
            for (part, scope) in binder.reached(e, i) {
                let masked = binder.masked(part, scope, &dummies, |n| !meant(n))?;
                if self.changes(&masked)? {
                    to.push((i, dummies[i].clone()));
                    break;
                }
            }
        }
        if to.is_empty() {
            return Ok(None);
        }
        let renamed = rename_own(e, &binder, &to)?;
        Ok(Some((renamed, to.into_iter().map(|(_, d)| d).collect())))
    }
}

/// Symbols replaced all at once wherever they are free.
#[derive(Default)]
pub(crate) struct Replacements {
    map: ExprMap<Expr>,
    /// For each key, the symbols of its value that are free where it
    /// stands, and those that are the variables around it.
    symbols: ExprMap<(ExprSet, ExprSet)>,
    /// All the first of these.
    free: ExprSet,
}

impl Replacements {
    /// Replace `key` by `value`.
    pub(crate) fn insert(&mut self, key: Expr, value: Expr) {
        self.insert_for(key, value, None);
    }

    /// Replace `key`, which a substitution put in the place of `old`, by
    /// `value`: where `old` is `f(x)`, `x` in the value is the one there.
    pub(crate) fn insert_for(&mut self, key: Expr, value: Expr, old: Option<&Expr>) {
        let c = value.context();
        let mut free = c.free_symbols(&value);
        let mut meant = ExprSet::default();
        if let Some(old) = old.filter(|old| is_function_value(old)) {
            for s in c.free_symbols(old) {
                free.remove(&s);
                meant.insert(s);
            }
        }
        self.free.extend(free.iter().cloned());
        self.symbols.insert(key.clone(), (free, meant));
        self.map.insert(key, value);
    }

    pub(crate) fn get(&self, e: &Expr) -> Option<&Expr> {
        self.map.get(e)
    }

    /// `e` with one variable of its own node renamed that is a key, or that
    /// a value would be captured by; None when there is none.
    pub(crate) fn apart(&mut self, e: &Expr) -> Result<Option<Expr>> {
        if !may_bind(e) {
            return Ok(None);
        }
        let Some(binder) = Binder::of(e)? else {
            return Ok(None);
        };
        // Where the point of evaluation is replaced by something that can't
        // be a variable there, the variable and the point come apart.
        let is_key = |n: &Name| {
            self.map.get(&n.symbol).is_some_and(|value| {
                !n.is_point() || has(e, value) || !e.context().diff_wrt(value).unwrap_or(false)
            })
        };
        let captured = |(k, (free, _)): (&Expr, &(ExprSet, ExprSet)), n: &Name| {
            mentions(&self.map[k], free, &n.symbol)
        };
        let captures = |n: &Name| match n.symbol.node() {
            Node::Symbol(_) => self.free.contains(&n.symbol),
            _ => self.symbols.iter().any(|k| captured(k, n)),
        };
        if !binder.names.iter().any(|n| is_key(n) || captures(n)) {
            return Ok(None);
        }
        let around = std::iter::once(e)
            .chain(self.map.keys())
            .chain(self.map.values());
        let dummies = stand_ins(&binder, around)?;
        for (i, name) in binder.names.iter().enumerate() {
            let mut hit = is_key(name);
            if !hit && captures(name) {
                for (part, scope) in binder.reached(e, i) {
                    let masked = binder.masked(part, scope, &dummies, |_| true)?;
                    let there = e.context().free_symbols(&masked);
                    // A vector or an applied function can be a key too.
                    let within = |key: &Expr| match key.node() {
                        Node::Symbol(_) => there.contains(key),
                        _ => has(&masked, key),
                    };
                    if (self.symbols.iter()).any(|k| captured(k, name) && within(k.0)) {
                        hit = true;
                        break;
                    }
                }
            }
            if hit {
                let with = self.follow(&name.symbol, &dummies[i])?;
                return rename_own_and(e, &binder, &[(i, dummies[i].clone())], &with).map(Some);
            }
        }
        Ok(None)
    }

    /// New keys, for the scope of a variable renamed from `name` to
    /// `dummy`, of the values in which `name` is that variable.
    fn follow(&mut self, name: &Expr, dummy: &Expr) -> Result<ExprMap<Expr>> {
        let map: ExprMap<Expr> = [(name.clone(), dummy.clone())].into_iter().collect();
        let mut with = ExprMap::default();
        let linked: Vec<Expr> = (self.symbols.iter())
            .filter(|(_, (_, meant))| meant.contains(name))
            .map(|(k, _)| k.clone())
            .collect();
        for key in linked {
            let (free, mut meant) = self.symbols[&key].clone();
            meant.remove(name);
            meant.insert(dummy.clone());
            let value = rename_free(&self.map[&key], &map)?;
            let renamed = fresh(&key)?;
            self.map.insert(renamed.clone(), value);
            self.symbols.insert(renamed.clone(), (free, meant));
            with.insert(key, renamed);
        }
        Ok(with)
    }
}

impl Context {
    /// `e` with the free occurrences of the first of each of `pairs` (a
    /// symbol, or an expression matched literally) replaced, all at once and
    /// with no other change (an `xreplace` that respects bound variables).
    pub fn replace_free(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        self.check(e)?;
        self.check_all(pairs.iter().flat_map(|(old, new)| [old, new]))?;
        let mut replacements = Replacements::default();
        for (old, new) in pairs {
            replacements.insert(old.clone(), new.clone());
        }
        crate::subs::replace_scoped(e, replacements, false)
    }

    /// `e` with the variables renamed whose name is in `names` and whose
    /// scope has what `inside` says: what is put there next can then mention
    /// the free symbols of these names.
    pub fn scopes_apart(
        &self,
        e: &Expr,
        names: &ExprSet,
        inside: &dyn Fn(&Expr) -> bool,
    ) -> Result<Expr> {
        self.check(e)?;
        if names.is_empty() {
            return Ok(e.clone());
        }
        scopes_apart(e, names, inside, &mut ExprMap::default())
    }
}

fn scopes_apart(
    e: &Expr,
    names: &ExprSet,
    inside: &dyn Fn(&Expr) -> bool,
    memo: &mut ExprMap<Expr>,
) -> Result<Expr> {
    if let Some(known) = memo.get(e) {
        return Ok(known.clone());
    }
    if !has_node(e, inside) {
        return Ok(e.clone());
    }
    let mut out = e.clone();
    if let Some(binder) = Binder::of(e)? {
        let hit: Vec<usize> = (0..binder.names.len())
            .filter(|&i| {
                names.contains(&binder.names[i].symbol)
                    && binder.reached(e, i).any(|(part, _)| has_node(part, inside))
            })
            .collect();
        if !hit.is_empty() {
            let dummies = stand_ins(&binder, std::iter::once(e).chain(names))?;
            let to: Vec<_> = hit.into_iter().map(|i| (i, dummies[i].clone())).collect();
            out = rename_own(e, &binder, &to)?;
        }
    }
    let args = nested(|| {
        (out.args().iter())
            .map(|a| scopes_apart(a, names, inside, memo))
            .collect::<Result<Vec<_>>>()
    })??;
    out = rebuild(&out, args)?;
    memo.insert(e.clone(), out.clone());
    Ok(out)
}
