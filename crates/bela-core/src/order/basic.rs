use super::limited::{Steps, Unlimited};
use super::*;

/// The class name `Basic.compare` sorts by: `adjoint` is named `Dagger`
/// once `sympy.physics.quantum.dagger` is loaded.
fn compare_name(e: &Expr) -> &str {
    match e.node() {
        Node::Func(f, _) => crate::ext::func_name(*f),
        _ => class_name(e),
    }
}

/// `e`'s class as its position in [`ORDERING_OF_CLASSES`], or its name
/// when it is not listed. The common classes skip the name lookup.
pub(super) fn class_rank(e: &Expr) -> std::result::Result<usize, &str> {
    // A pure function of the node, kept on it after the first comparison.
    use std::sync::atomic::Ordering::Relaxed;
    const UNKNOWN: u8 = u8::MAX;
    const UNLISTED: u8 = u8::MAX - 1;
    let cell = e.class_rank_cell();
    match cell.load(Relaxed) {
        UNKNOWN => {
            let rank = class_rank_uncached(e);
            cell.store(rank.map_or(UNLISTED, |i| i as u8), Relaxed);
            rank
        }
        UNLISTED => Err(compare_name(e)),
        rank => Ok(usize::from(rank)),
    }
}

/// [`class_rank`], computed. The common classes skip the name lookup.
fn class_rank_uncached(e: &Expr) -> std::result::Result<usize, &str> {
    match e.node() {
        Node::Number(Number::Integer(i)) => Ok(match i.to_i64() {
            Some(0) => 0,
            Some(1) => 1,
            Some(-1) => 5,
            _ => 7,
        }),
        Node::Number(Number::Float(_)) => Ok(9),
        Node::Symbol(s)
            if s.dummy_index().is_none()
                && !s.is_wild()
                && !s.is_wild_function()
                && s.subclass().is_none() =>
        {
            Ok(13)
        }
        Node::Pow(_) => Ok(15),
        Node::Mul(_) => Ok(16),
        Node::Add(_) => Ok(17),
        Node::Func(f, _) => func_rank(*f).ok_or(crate::ext::func_name(*f)),
        _ => {
            let n = class_name(e);
            listed_rank(n).ok_or(n)
        }
    }
}

/// The position of a class name in [`ORDERING_OF_CLASSES`], by a `match`
/// rather than a scan of the list.
pub(super) fn listed_rank(name: &str) -> Option<usize> {
    Some(match name {
        "Zero" => 0,
        "One" => 1,
        "Half" => 2,
        "Infinity" => 3,
        "NaN" => 4,
        "NegativeOne" => 5,
        "NegativeInfinity" => 6,
        "Integer" => 7,
        "Rational" => 8,
        "Float" => 9,
        "Exp1" => 10,
        "Pi" => 11,
        "ImaginaryUnit" => 12,
        "Symbol" => 13,
        "Wild" => 14,
        "Pow" => 15,
        "Mul" => 16,
        "Add" => 17,
        "Derivative" => 18,
        "Integral" => 19,
        "Abs" => 20,
        "Sign" => 21,
        "Sqrt" => 22,
        "Floor" => 23,
        "Ceiling" => 24,
        "Re" => 25,
        "Im" => 26,
        "Arg" => 27,
        "Conjugate" => 28,
        "Exp" => 29,
        "Log" => 30,
        "Sin" => 31,
        "Cos" => 32,
        "Tan" => 33,
        "Cot" => 34,
        "ASin" => 35,
        "ACos" => 36,
        "ATan" => 37,
        "ACot" => 38,
        "Sinh" => 39,
        "Cosh" => 40,
        "Tanh" => 41,
        "Coth" => 42,
        "ASinh" => 43,
        "ACosh" => 44,
        "ATanh" => 45,
        "ACoth" => 46,
        "RisingFactorial" => 47,
        "FallingFactorial" => 48,
        "factorial" => 49,
        "binomial" => 50,
        "Gamma" => 51,
        "LowerGamma" => 52,
        "UpperGamma" => 53,
        "PolyGamma" => 54,
        "Erf" => 55,
        "Chebyshev" => 56,
        "Chebyshev2" => 57,
        "Function" => 58,
        "WildFunction" => 59,
        "Lambda" => 60,
        "Order" => 61,
        "Equality" => 62,
        "Unequality" => 63,
        "StrictGreaterThan" => 64,
        "StrictLessThan" => 65,
        "GreaterThan" => 66,
        "LessThan" => 67,
        _ => return None,
    })
}

/// [`class_rank`] of a built-in function's class, looked up once per
/// function (most function classes, such as `exp`, are not listed).
fn func_rank(f: Func) -> Option<usize> {
    use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
    const UNKNOWN: u8 = u8::MAX;
    const UNLISTED: u8 = u8::MAX - 1;
    static RANKS: [AtomicU8; 256] = [const { AtomicU8::new(UNKNOWN) }; 256];
    let slot = &RANKS[f as usize];
    let rank = match slot.load(Relaxed) {
        UNKNOWN => {
            let rank = listed_rank(f.name()).map_or(UNLISTED, |i| i as u8);
            slot.store(rank, Relaxed);
            rank
        }
        rank => rank,
    };
    (rank != UNLISTED).then_some(usize::from(rank))
}

/// `basic._cmp_name` of the classes of `a` and `b`.
fn cmp_name(a: &Expr, b: &Expr) -> Ordering {
    match (class_rank(a), class_rank(b)) {
        (Ok(i1), Ok(i2)) => i1.cmp(&i2),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(n1), Err(n2)) => n1.cmp(n2),
    }
}

/// `Basic.compare(a, b)`.
pub fn compare(a: &Expr, b: &Expr) -> Ordering {
    compare_in(a, b, &mut Unlimited)
}

/// [`compare`], giving up by taking everything that is left as equal when
/// `steps` run out.
pub(super) fn compare_in<S: Steps>(a: &Expr, b: &Expr, steps: &mut S) -> Ordering {
    if a == b || !steps.take(a) {
        return Ordering::Equal;
    }
    let c = cmp_name(a, b);
    if c != Ordering::Equal {
        return c;
    }
    // Same class: compare `_hashable_content()`.
    match (a.node(), b.node()) {
        (Node::Number(x), Node::Number(y)) => match (x, y) {
            (Number::Float(p), Number::Float(q)) => mpf_tuple(p).cmp(&mpf_tuple(q)),
            _ => {
                // (p, q), compared lexicographically (not by value).
                fn fraction(n: &Number) -> (&Integer, &Integer) {
                    static ONE: Integer = Integer::ONE;
                    match n {
                        Number::Integer(i) => (i, &ONE),
                        Number::Rational(r) => (r.numer(), r.denom()),
                        Number::Float(_) => unreachable!("exact"),
                    }
                }
                let ((pa, qa), (pb, qb)) = (fraction(x), fraction(y));
                pa.cmp(pb).then(qa.cmp(qb))
            }
        },
        // (name,) + _assumptions0: shorter tuples first, then the name, then
        // the (fact name, value) pairs. `Fact` is in alphabetical order.
        (Node::Symbol(x), Node::Symbol(y))
            if !x.custom_assumptions().is_empty() || !y.custom_assumptions().is_empty() =>
        {
            // The assumptions beyond SymPy's facts (`above_fermi`) are
            // items of `assumptions0` too, sorted in among the facts.
            fn items(s: &crate::expr::Symbol) -> Vec<(&str, bool)> {
                let mut v: Vec<(&str, bool)> = s
                    .assumptions()
                    .iter()
                    .map(|(f, b)| (f.name(), *b))
                    .collect();
                v.extend(s.custom_assumptions().iter().map(|(k, b)| (&**k, *b)));
                v.sort_unstable();
                v
            }
            let (p, q) = (items(x), items(y));
            p.len()
                .cmp(&q.len())
                .then_with(|| x.name().cmp(y.name()))
                .then_with(|| p.cmp(&q))
                .then_with(|| x.dummy_index().cmp(&y.dummy_index()))
                .then_with(|| match (x.subclass_content(), y.subclass_content()) {
                    (Some(p), Some(q)) => compare_in(p, q, steps),
                    _ => Ordering::Equal,
                })
        }
        (Node::Symbol(x), Node::Symbol(y)) => x
            .assumptions()
            .len()
            .cmp(&y.assumptions().len())
            .then_with(|| x.name().cmp(y.name()))
            .then_with(|| x.assumptions().cmp(y.assumptions()))
            // Dummy._hashable_content appends the dummy index.
            .then_with(|| x.dummy_index().cmp(&y.dummy_index()))
            // What a subclass's own `_hashable_content` appends.
            .then_with(|| match (x.subclass_content(), y.subclass_content()) {
                (Some(p), Some(q)) => compare_in(p, q, steps),
                _ => Ordering::Equal,
            }),
        (Node::Special(_), Node::Special(_)) => Ordering::Equal,
        // Subs compares its variable-independent hashable content, not
        // the public (expression, variables, points) argument tuple.
        (Node::Compound(crate::Compound::Subs, x), Node::Compound(crate::Compound::Subs, y)) => {
            let named = a.context().subs_order_key(x);
            let other = b.context().subs_order_key(y);
            if named == other {
                // Names that agree by chance: the points decide.
                let last = |c: &crate::Context, s: &[Expr]| c.subs_eq_key(s).args().last().cloned();
                return match (last(&a.context(), x), last(&b.context(), y)) {
                    (Some(p), Some(q)) if p != q => compare_in(&p, &q, steps),
                    _ => Ordering::Equal,
                };
            }
            let (x, y) = (named.args(), other.args());
            let order = x
                .len()
                .cmp(&y.len())
                .then_with(|| compare_in(&x[0], &y[0], steps));
            if order != Ordering::Equal {
                return order;
            }
            if x[1..] != y[1..] {
                // The unused (variable, point) entries are Python tuples,
                // not Basic Tuples. Their rich comparisons return symbolic
                // Booleans, whose subtraction in Basic.compare raises.
                crate::build::defer_error(crate::Error::Type(
                    "BooleanAtom not allowed in this context.".into(),
                ));
            }
            Ordering::Equal
        }
        // Str._hashable_content: (name,)
        (Node::Str(x), Node::Str(y)) => x.cmp(y),
        // String._hashable_content: (text,)
        (Node::Compound(crate::Compound::Ext(h), x), Node::Compound(_, y))
            if crate::ext::family(h.family).hides_sympy_args(*h) =>
        {
            compare_in(&x[0], &y[0], steps)
        }
        _ => {
            let (xa, ya) = (sympy_args_iter(a), sympy_args_iter(b));
            xa.len().cmp(&ya.len()).then_with(|| {
                crate::recursion::with_stack(|| {
                    xa.zip(ya)
                        .map(|(l, r)| compare_in(l, r, steps))
                        .find(|c| *c != Ordering::Equal)
                        .unwrap_or(Ordering::Equal)
                })
            })
        }
    }
}
