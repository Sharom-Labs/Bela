//! SymPy's two orderings of expressions.
//!
//! - [`compare`] is `Basic.compare`, which sorts the arguments of `Add` and
//!   `Mul`. [`sympy_args`] returns arguments in that order. bela stores
//!   them in its own (hash-based) order, so this is computed on demand.
//! - [`sort_key`] is `Expr.sort_key`, used by the printer and by
//!   `could_extract_minus_sign`. [`ordered_terms`] is `as_ordered_terms`.
//!
//! Ported from SymPy 1.14 (`sympy/core/basic.py`, `sympy/core/expr.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.

mod basic;
pub use basic::compare;
#[cfg(test)]
use basic::{class_rank, listed_rank};
mod arguments;
pub(crate) use arguments::is_leading_factor;
pub use arguments::{args_cnc, sympy_args, sympy_args_iter};
mod limited;
pub(crate) use limited::in_standard_order;
mod key_builders;
pub use key_builders::{atom_str, iterable_key};
use key_builders::{class_key, number_key, one_key};
mod sequence;
pub use sequence::{NodeCounts, node_count, ordered, sort_by_key, sort_factors, sort_key};

pub(crate) mod key_cache;
pub mod py_sort;
pub mod python_complex;
pub mod type_repr;

use std::cmp::Ordering;
use std::sync::Arc;

use num_bigint::BigInt;

use crate::build::num::Coeff;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::{Integer, Number};

// ---------------------------------------------------------------------------
// Basic.compare

/// `basic.ordering_of_classes`.
/// [`listed_rank`] is this list as a `match`; the list stays as the
/// reference its tests check it against.
#[cfg_attr(not(test), allow(dead_code))]
const ORDERING_OF_CLASSES: &[&str] = &[
    "Zero",
    "One",
    "Half",
    "Infinity",
    "NaN",
    "NegativeOne",
    "NegativeInfinity",
    "Integer",
    "Rational",
    "Float",
    "Exp1",
    "Pi",
    "ImaginaryUnit",
    "Symbol",
    "Wild",
    "Pow",
    "Mul",
    "Add",
    "Derivative",
    "Integral",
    "Abs",
    "Sign",
    "Sqrt",
    "Floor",
    "Ceiling",
    "Re",
    "Im",
    "Arg",
    "Conjugate",
    "Exp",
    "Log",
    "Sin",
    "Cos",
    "Tan",
    "Cot",
    "ASin",
    "ACos",
    "ATan",
    "ACot",
    "Sinh",
    "Cosh",
    "Tanh",
    "Coth",
    "ASinh",
    "ACosh",
    "ATanh",
    "ACoth",
    "RisingFactorial",
    "FallingFactorial",
    "factorial",
    "binomial",
    "Gamma",
    "LowerGamma",
    "UpperGamma",
    "PolyGamma",
    "Erf",
    "Chebyshev",
    "Chebyshev2",
    "Function",
    "WildFunction",
    "Lambda",
    "Order",
    "Equality",
    "Unequality",
    "StrictGreaterThan",
    "StrictLessThan",
    "GreaterThan",
    "LessThan",
];

/// The name of the SymPy class that `e` would be an instance of.
pub fn class_name(e: &Expr) -> &str {
    match e.node() {
        Node::Number(Number::Integer(i)) => match i.to_i64() {
            Some(0) => "Zero",
            Some(1) => "One",
            Some(-1) => "NegativeOne",
            _ => "Integer",
        },
        Node::Number(Number::Rational(r)) => {
            if r.numer().is_one() && r.denom() == &Integer::Small(2) {
                "Half"
            } else {
                "Rational"
            }
        }
        Node::Number(Number::Float(_)) => "Float",
        Node::Special(s) => s.class_name(),
        Node::Symbol(s) if s.dummy_index().is_some() => "Dummy",
        Node::Symbol(s) if s.is_wild() => "Wild",
        Node::Symbol(s) if s.is_wild_function() => "WildFunction",
        Node::Symbol(s) => s.subclass().map_or("Symbol", |c| c.name()),
        Node::Add(_) => "Add",
        Node::Mul(_) => "Mul",
        Node::Pow(_) => "Pow",
        Node::Func(f, _) => f.name(),
        // A user function's class is named after it, as in SymPy.
        Node::Apply(h, _) => h.name(),
        Node::Compound(k, a) => crate::predicate::class_name(*k, a),
        Node::Opaque(c, _) => c.name(),
        Node::Str(_) => "Str",
    }
}

/// `Float._hashable_content()`: `(_mpf_, _prec)`.
fn mpf_tuple(f: &crate::Float) -> (u8, &BigInt, bela_mp::exponent::Exponent, i64, i64) {
    let m = f.mpf();
    (m.sign, &m.man, m.exp.clone(), m.bc, f.prec())
}
// ---------------------------------------------------------------------------
// sort_key

/// A value inside a sort key; compares like the Python objects it stands for.
#[derive(Clone, Debug)]
pub enum Key {
    Int(i64),
    Bool(bool),
    Float(f64),
    Num(Coeff),
    Str(Arc<str>),
    Tuple(Items),
}

/// The items of a tuple in a sort key. The key of a nested expression is as
/// deeply nested, so it is dropped without recursion.
#[derive(Clone, Debug)]
pub struct Items(Arc<[Key]>);

impl From<Vec<Key>> for Items {
    fn from(items: Vec<Key>) -> Self {
        Items(items.into())
    }
}

impl std::ops::Deref for Items {
    type Target = [Key];

    fn deref(&self) -> &[Key] {
        &self.0
    }
}

impl Items {
    /// The address of the items, the same for every clone.
    pub fn id(&self) -> usize {
        Arc::as_ptr(&self.0).cast::<Key>() as usize
    }

    /// Move the tuples that only this one holds to `pending`.
    fn release(&mut self, pending: &mut Vec<Items>) {
        for key in Arc::get_mut(&mut self.0).into_iter().flatten() {
            if matches!(key, Key::Tuple(items) if Arc::strong_count(&items.0) == 1)
                && let Key::Tuple(items) = std::mem::replace(key, Key::Bool(false))
            {
                pending.push(items);
            }
        }
    }
}

impl Drop for Items {
    fn drop(&mut self) {
        let mut pending = Vec::new();
        self.release(&mut pending);
        while let Some(mut items) = pending.pop() {
            items.release(&mut pending);
        }
    }
}

impl Key {
    fn tuple(items: Vec<Key>) -> Key {
        Key::Tuple(items.into())
    }

    fn str(s: &str) -> Key {
        Key::Str(s.into())
    }

    fn is_nan(&self) -> bool {
        matches!(self, Key::Float(v) if v.is_nan())
    }

    fn rank(&self) -> u8 {
        match self {
            Key::Int(_) | Key::Bool(_) | Key::Float(_) | Key::Num(_) => 0,
            Key::Str(_) => 1,
            Key::Tuple(_) => 2,
        }
    }
}

fn num_cmp(a: &Coeff, b: &Coeff) -> Ordering {
    use Coeff::*;
    // Python tuple comparison skips equal singleton NaNs, but comparing one
    // to a different SymPy Number calls NaN.__lt__ and raises TypeError.
    // This is distinct from an ordinary Python float('nan') key, which is
    // unordered without raising (handled by Key::py_cmp).
    if (matches!(a, NaN) || matches!(b, NaN)) && a != b {
        crate::build::defer_error(crate::Error::Type("Invalid NaN comparison".into()));
        // Last, as a sort that has begun still needs an order.
        return matches!(a, NaN).cmp(&matches!(b, NaN));
    }
    match (a, b) {
        (Num(x), Num(y)) => x.cmp_value(y),
        (Inf, Inf) | (NegInf, NegInf) | (NaN, NaN) | (Zoo, Zoo) => Ordering::Equal,
        (NegInf, _) | (_, Inf) => Ordering::Less,
        (Inf, _) | (_, NegInf) => Ordering::Greater,
        (NaN, _) | (Zoo, _) => Ordering::Greater,
        (_, NaN) | (_, Zoo) => Ordering::Less,
        // (`foreign_num_cmp` compares these.)
        (Foreign(_), _) | (_, Foreign(_)) => Ordering::Equal,
    }
}

/// A SymPy `Float` against another number of the same value but a different
/// type or precision: `==` and `<` are both false, so a tuple holding them
/// compares as unordered, as with NaN.
fn float_unordered(x: &Key, y: &Key) -> bool {
    match (x, y) {
        (Key::Num(Coeff::Num(a)), Key::Num(Coeff::Num(b))) => {
            (matches!(a, Number::Float(_)) || matches!(b, Number::Float(_)))
                && a != b
                && a.cmp_value(b) == Ordering::Equal
        }
        _ => false,
    }
}

impl Key {
    /// Python's comparison: `Some(Equal)` for `==`, `None` for values that
    /// are unequal yet neither smaller nor larger (NaN; a `Float` against
    /// an equal number of another type). A tuple compares at its first
    /// element that isn't `==`, so `None` propagates outward.
    fn py_cmp(&self, o: &Self) -> Option<Ordering> {
        let as_num = |k: &Key| -> Option<Coeff> {
            match k {
                Key::Int(v) => Some(Coeff::Num(Number::int(*v))),
                Key::Bool(b) => Some(Coeff::Num(Number::int(*b as i64))),
                Key::Num(c) => Some(c.clone()),
                _ => None,
            }
        };
        if self.is_nan() || o.is_nan() || float_unordered(self, o) {
            return None;
        }
        Some(match (self, o) {
            (Key::Str(a), Key::Str(b)) => a.cmp(b),
            (Key::Tuple(a), Key::Tuple(b)) => {
                if Arc::ptr_eq(&a.0, &b.0) {
                    return Some(Ordering::Equal);
                }
                for (x, y) in a.iter().zip(b.iter()) {
                    let order = if matches!(x, Key::Tuple(_)) {
                        crate::recursion::with_stack(|| x.py_cmp(y))
                    } else {
                        x.py_cmp(y)
                    };
                    match order {
                        Some(Ordering::Equal) => {}
                        r => return r,
                    }
                }
                a.len().cmp(&b.len())
            }
            // Python float comparison: -0.0 == 0.0.
            (Key::Float(a), Key::Float(b)) => a.partial_cmp(b)?,
            (Key::Float(a), _) if self.rank() == o.rank() => {
                let b = as_num(o).map_or(0.0, |c| c.to_f64());
                a.partial_cmp(&b)?
            }
            (_, Key::Float(_)) if self.rank() == o.rank() => o.py_cmp(self)?.reverse(),
            _ if self.rank() == 0 && o.rank() == 0 => {
                let (a, b) = (as_num(self).unwrap(), as_num(o).unwrap());
                if let Some(r) = foreign_num_cmp(&a, &b) {
                    return r;
                }
                num_cmp(&a, &b)
            }
            _ => self.rank().cmp(&o.rank()),
        })
    }
}

/// The order of two keys that aren't tuples and that Python leaves
/// unordered: NaN last, then exact numbers before a `Float` of the same
/// value, by precision, and the numbers of user classes by their text.
fn unordered(a: &Key, b: &Key) -> Ordering {
    let precision = |k: &Key| match k {
        Key::Num(Coeff::Num(Number::Float(f))) => Some(f.prec()),
        _ => None,
    };
    let text = |k: &Key| match k {
        Key::Num(Coeff::Foreign(e)) => Some(e.to_string()),
        _ => None,
    };
    a.is_nan()
        .cmp(&b.is_nan())
        .then_with(|| precision(a).cmp(&precision(b)))
        .then_with(|| text(a).cmp(&text(b)))
}

impl Ord for Key {
    /// Python's order, and a total one also where Python has none (see
    /// [`unordered`]): "equal" for `1` and `1.0` would put `(1, 5)` and
    /// `(1, 4)` both level with `(1.0, 3)`, and such an order can't be
    /// sorted by.
    fn cmp(&self, o: &Self) -> Ordering {
        let (Key::Tuple(a), Key::Tuple(b)) = (self, o) else {
            return self.py_cmp(o).unwrap_or_else(|| unordered(self, o));
        };
        if Arc::ptr_eq(&a.0, &b.0) {
            return Ordering::Equal;
        }
        for (x, y) in a.iter().zip(b.iter()) {
            let order = if matches!(x, Key::Tuple(_)) {
                crate::recursion::with_stack(|| x.cmp(y))
            } else {
                x.cmp(y)
            };
            if order.is_ne() {
                return order;
            }
        }
        a.len().cmp(&b.len())
    }
}

impl PartialOrd for Key {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl PartialEq for Key {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}

impl Eq for Key {}

/// Python's comparison of two sort-key numbers of which one is an instance
/// of a user subclass of `Number`: `==` (structural, as `Basic.__eq__`),
/// then `<` with Python's operators (the class's own `__lt__`, or the
/// native number's, which may defer to the class's `__gt__`). `None` when
/// neither is smaller.
fn foreign_num_cmp(a: &Coeff, b: &Coeff) -> Option<Option<Ordering>> {
    let ctx = match (a, b) {
        (Coeff::Foreign(x), _) | (_, Coeff::Foreign(x)) => x.context(),
        _ => return None,
    };
    let (x, y) = (a.expr(&ctx), b.expr(&ctx));
    if x == y {
        return Some(Some(Ordering::Equal));
    }
    let lt = |l: &Expr, r: &Expr| -> bool {
        let class = crate::opaque::number_class(l)
            .or_else(|| crate::opaque::number_class(r))
            .expect("a user number");
        match class.def().rich_compare(l, r, crate::opaque::RichCmp::Lt) {
            Some(Ok(Some(v))) => v,
            Some(Ok(None)) => {
                // `bool(Relational)`.
                crate::build::defer_error(crate::Error::Type(
                    "cannot determine truth value of Relational".into(),
                ));
                false
            }
            Some(Err(e)) => {
                crate::build::defer_error(e);
                false
            }
            None => false,
        }
    };
    Some(if lt(&x, &y) {
        Some(Ordering::Less)
    } else if lt(&y, &x) {
        Some(Ordering::Greater)
    } else {
        None
    })
}

static ONE_KEY: std::sync::LazyLock<Key> =
    std::sync::LazyLock::new(|| number_key(Coeff::Num(Number::one())));
/// cacheit's keys distinguish omitted, positional and keyword `order`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortKeyCall {
    Omitted,
    Positional,
    Keyword,
}

/// Sort keys, with SymPy's equality-keyed method caches.
pub struct SortKeys;

impl SortKeys {
    /// `e.sort_key()`.
    pub fn key(&mut self, e: &Expr) -> Key {
        self.key_with_call(e, SortKeyCall::Keyword)
    }

    pub fn key_with_call(&mut self, e: &Expr, call: SortKeyCall) -> Key {
        key_cache::key(e, call, || {
            crate::recursion::light_or(|| Key::Int(0), || SortKeys.compute(e))
        })
    }

    fn compute(&mut self, e: &Expr) -> Key {
        match e.node() {
            Node::Number(n) => return number_key(Coeff::Num(n.clone())),
            // Master #30344: a sort key must not compare NaN numerically.
            // This changes only the ordering key, not NaN's relational rules.
            Node::Special(Special::NaN) => return number_key(Coeff::NegInf),
            Node::Special(s) if s.is_number_class() => {
                return number_key(Coeff::of(e).expect("number class"));
            }
            // `Number.sort_key`: the number itself is the last item.
            Node::Opaque(c, _) if c.is_number_class() => {
                return number_key(Coeff::Foreign(e.clone()));
            }

            Node::Symbol(s) if s.dummy_index().is_some() => {
                // Dummy.sort_key: (2, (name, dummy_index)).
                let i = s.dummy_index().unwrap();
                return Key::tuple(vec![
                    class_key(e),
                    Key::tuple(vec![
                        Key::Int(2),
                        Key::tuple(vec![
                            Key::str(s.name()),
                            i.to_i64()
                                .map(Key::Int)
                                .unwrap_or_else(|| Key::Num(Coeff::Num(Number::Integer(i)))),
                        ]),
                    ]),
                    one_key(),
                    Key::Num(Coeff::Num(Number::one())),
                ]);
            }
            Node::Special(Special::True | Special::False) => {
                // Basic.sort_key: no arguments.
                return Key::tuple(vec![
                    class_key(e),
                    Key::tuple(vec![Key::Int(0), Key::tuple(vec![])]),
                    one_key(),
                    Key::Num(Coeff::Num(Number::one())),
                ]);
            }
            Node::Special(_) | Node::Symbol(_) | Node::Str(_) => {
                return Key::tuple(vec![
                    class_key(e),
                    // Symbol.sort_key uses the name; Atom.sort_key (a
                    // WildFunction's) str(self).
                    Key::tuple(vec![
                        Key::Int(1),
                        Key::tuple(vec![Key::str(&match e.node() {
                            Node::Symbol(s) if s.is_wild() => s.name().to_string(),
                            _ => atom_str(e),
                        })]),
                    ]),
                    one_key(),
                    Key::Num(Coeff::Num(Number::one())),
                ]);
            }
            _ => {}
        }
        if let Node::Opaque(cls, _) = e.node()
            && cls.is_atom()
            && !crate::build::logic::is_expr(e)
        {
            // Atom.sort_key (a Permutation's): `(1, (str(self),))`.
            return Key::tuple(vec![
                class_key(e),
                Key::tuple(vec![
                    Key::Int(1),
                    Key::tuple(vec![Key::str(&e.to_string())]),
                ]),
                one_key(),
                Key::Num(Coeff::Num(Number::one())),
            ]);
        }
        if !crate::build::logic::is_expr(e) {
            // Basic's inner_key calls arg.sort_key(order) positionally.
            let args: Vec<_> = sympy_args(e)
                .iter()
                .map(|arg| self.key_with_call(arg, SortKeyCall::Positional))
                .collect();
            return Key::tuple(vec![
                class_key(e),
                Key::tuple(vec![Key::Int(args.len() as i64), Key::tuple(args)]),
                one_key(),
                Key::Num(Coeff::Num(Number::one())),
            ]);
        }
        // Expr.sort_key
        let c = e.context();
        let (coeff, mut expr) = c.as_coeff_mul(e);
        let exp = if let Node::Pow(_) = expr.node() {
            let (base, exp) = c.as_base_exp(&expr);
            if matches!(base.node(), Node::Special(Special::E)) {
                // `Function("exp")(expr.exp)`: an undefined function named
                // `exp`, which doesn't evaluate (`E**1` is not `E`); its
                // class key is the real `exp`'s.
                expr = c.intern(Node::Func(Func::Exp, vec![exp].into()));
                c.one()
            } else {
                expr = base;
                exp
            }
        } else {
            c.one()
        };
        let args: Vec<Key> = match expr.node() {
            Node::Compound(crate::Compound::Ext(h), _) if h.has(crate::ext::flags::ATOM) => {
                vec![Key::str(&expr.to_string())]
            }
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => {
                vec![Key::str(&atom_str(&expr))]
            }
            // An atom of a user class (with or without arguments):
            // `args = (str(expr),)`.
            Node::Opaque(cls, _) if cls.is_atom() => vec![Key::str(&expr.to_string())],
            // RandomSymbol.is_Atom: `args = (str(expr),)`.
            Node::Compound(crate::Compound::Ext(_), _)
                if crate::ext::operations::is_random_symbol(&expr) =>
            {
                vec![Key::str(&expr.to_string())]
            }
            // The atoms of `sympy.vector`; sums and products of vectors
            // are an `Add` and a `Mul` in SymPy.
            Node::Compound(
                crate::Compound::BaseScalar
                | crate::Compound::BaseVector
                | crate::Compound::BaseDyadic,
                _,
            ) => vec![Key::str(&expr.to_string())],
            Node::Compound(crate::Compound::VectorAdd | crate::Compound::DyadicAdd, _) => {
                crate::vector_class::print::basis_ordered_terms(&expr)
                    .iter()
                    .map(|a| self.key(a))
                    .collect()
            }
            Node::Compound(crate::Compound::VectorMul | crate::Compound::DyadicMul, _) => {
                crate::vector_class::print::basis_ordered_factors(&expr)
                    .iter()
                    .map(|a| self.key(a))
                    .collect()
            }
            Node::Add(_) => ordered_terms(&expr).iter().map(|a| self.key(a)).collect(),
            // MatAdd and MatMul are Add and Mul subclasses.
            _ if crate::ext::operations::is_add(&expr) => {
                ordered_terms(&expr).iter().map(|a| self.key(a)).collect()
            }
            Node::Compound(_, a) if crate::ext::operations::is_mul(&expr) => {
                let mut factors = a.to_vec();
                sort_factors(&mut factors);
                factors.iter().map(|a| self.key(a)).collect()
            }
            Node::Mul(_) => {
                let mut factors = sympy_args(&expr);
                // args_cnc(split_1=True): a negative coefficient other
                // than -1 splits into -1 and its absolute value.
                match factors.first().map(Expr::node) {
                    Some(Node::Number(n)) if n.is_negative() && !n.is_minus_one() => {
                        let a = c.number(n.neg());
                        factors.splice(0..1, [c.int(-1), a]);
                    }
                    Some(Node::Special(Special::NegativeInfinity)) => {
                        factors.splice(0..1, [c.int(-1), c.special(Special::Infinity)]);
                    }
                    _ => {}
                }
                sort_factors(&mut factors);
                factors.iter().map(|a| self.key(a)).collect()
            }
            _ => sympy_args(&expr).iter().map(|a| self.key(a)).collect(),
        };
        let args = Key::tuple(vec![Key::Int(args.len() as i64), Key::tuple(args)]);
        Key::tuple(vec![
            class_key(&expr),
            args,
            self.key(&exp),
            Key::Num(coeff),
        ])
    }
}
#[cfg(test)]
mod error_tests;
pub mod terms;
#[cfg(test)]
mod total_order_tests;
pub use terms::{
    AsTerm, MonomialOrder, as_terms, ordered_terms, ordered_terms_special_case, ordered_terms_with,
};

#[cfg(test)]
mod lazy_order_tests;

#[cfg(test)]
mod borrowed_args_tests;
