//! Shared construction identity, ordered maps and checked class rebuilding.

use super::*;

/// The new arguments of `node`, keeping each old argument that is equal to
/// its replacement: as SymPy's rebuilds keep an argument unless it changed
/// (`_aresame` in `Basic._subs`, the `changed` flags of `xreplace`), a
/// symbol with other given assumptions that a memo returned for an equal
/// one does not replace it. Not for a sum or product, whose new arguments
/// may come in another order (SymPy's).
/// `Basic.is_same` / `_aresame`: equality is necessary but not sufficient.
/// Equal Reals/Interval aliases and Subs with different bound variables have
/// different visible class/argument trees. Redundant given assumptions on
/// equal atomic Symbols, however, do not make their forms different.
pub(crate) fn same_form(a: &Expr, b: &Expr) -> bool {
    if a.id() == b.id() {
        return true;
    }
    if a != b {
        return false;
    }
    let mut todo = vec![(a, b)];
    let mut seen = std::collections::HashSet::new();
    while let Some((a, b)) = todo.pop() {
        if a.id() == b.id() || !seen.insert((a.id(), b.id())) {
            continue;
        }
        if a != b
            || crate::order::class_name(a) != crate::order::class_name(b)
            || a.args().len() != b.args().len()
        {
            return false;
        }
        todo.extend(crate::order::sympy_args_iter(a).zip(crate::order::sympy_args_iter(b)));
    }
    true
}

pub(super) fn keep_unchanged(node: &Node, mut args: Vec<Expr>) -> Vec<Expr> {
    if crate::expr::variants_alive() && !matches!(node, Node::Add(_) | Node::Mul(_)) {
        for (new, old) in args.iter_mut().zip(node.args()) {
            if new.id() != old.id() && same_form(new, old) {
                *new = old.clone();
            }
        }
    }
    args
}

/// A map from expressions to values that remembers insertion order, like
/// the Python dicts that the ported code relies on.
pub(crate) struct OrderedMap<V> {
    pub entries: Vec<(Expr, V)>,
    index: ExprMap<usize>,
}

impl<V> OrderedMap<V> {
    pub fn new() -> Self {
        OrderedMap {
            entries: Vec::new(),
            index: ExprMap::default(),
        }
    }

    pub fn entry(&mut self, key: &Expr, init: impl FnOnce() -> V) -> &mut V {
        let i = match self.index.get(key) {
            Some(&i) => i,
            None => {
                self.entries.push((key.clone(), init()));
                self.index.insert(key.clone(), self.entries.len() - 1);
                self.entries.len() - 1
            }
        };
        &mut self.entries[i].1
    }
}

impl Context {
    pub fn check(&self, e: &Expr) -> Result<()> {
        if self.owns(e) {
            Ok(())
        } else {
            Err(Error::ContextMismatch)
        }
    }

    pub fn check_all<'a>(&self, es: impl IntoIterator<Item = &'a Expr>) -> Result<()> {
        es.into_iter().try_for_each(|e| self.check(e))
    }

    /// `e.func(*args)` for a class body run on `e` (SymPy's unbound
    /// methods on another class's object): sums and products take any
    /// number of arguments, every other class exactly as many as `e` has
    /// (a constructor called with another count raises TypeError).
    pub fn func_call(&self, e: &Expr, args: Vec<Expr>) -> Result<Expr> {
        let n = crate::order::sympy_args(e).len();
        // A singleton's class builds it without arguments (`Half()`);
        // another atom's constructor needs its own data (a name, a value).
        if n == 0 && args.is_empty() && is_singleton(e) {
            return Ok(e.clone());
        }
        // `Rational(p, q)` of two rationals is their quotient.
        if let Node::Number(Number::Rational(_)) = e.node()
            && !is_singleton(e)
            && let [p, q] = args.as_slice()
            && [p, q].iter().all(|x| {
                matches!(
                    x.as_number(),
                    Some(Number::Integer(_) | Number::Rational(_))
                )
            })
        {
            // `Rational.__new__` with `q == 0`: nan for `0/0`, else zoo.
            if q.is_zero() {
                return Ok(self.special(if p.is_zero() {
                    Special::NaN
                } else {
                    Special::ComplexInfinity
                }));
            }
            return Ok(self.div_(p, q));
        }
        if !matches!(e.node(), Node::Add(_) | Node::Mul(_)) && (n == 0 || args.len() != n) {
            return Err(crate::Error::Type(format!(
                "{}() takes {} arguments ({} given)",
                crate::order::class_name(e),
                n,
                args.len()
            )));
        }
        self.rebuild(e.node(), args)
    }
}

/// `Mul.as_coeff_Mul`'s `self.args[0]` when it is a number: a canonical
/// product keeps its number first; one built with its arguments in a given
/// order (`AccumBounds(-1, 1)*nan`) has a coefficient only if it leads.
pub(super) fn mul_leading_number(e: &Expr, xs: &[Expr]) -> Option<Coeff> {
    if e.is_ordered() {
        return xs
            .first()
            .and_then(|x| Coeff::of(x).filter(Coeff::is_number_class));
    }
    xs.iter()
        .find_map(|x| Coeff::of(x).filter(Coeff::is_number_class))
}

/// Whether `e` is one of SymPy's singletons (`S.Half`, `S.Infinity`,
/// `S.Pi`, ...): its class called without arguments gives it back.
pub(super) fn is_singleton(e: &Expr) -> bool {
    match e.node() {
        Node::Special(_) => true,
        Node::Number(crate::number::Number::Integer(i)) => {
            i.is_zero() || i.is_one() || i.to_i64() == Some(-1)
        }
        Node::Number(crate::number::Number::Rational(r)) => {
            r.numer().is_one() && r.denom().to_i64() == Some(2)
        }
        _ => false,
    }
}
