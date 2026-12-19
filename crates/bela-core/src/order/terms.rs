//! The terms of a sum: `Expr.as_terms` and the printing order of the
//! terms (`as_ordered_terms`), by monomial order.

use std::cmp::Ordering;

use super::{Key, SortKeys, sympy_args};
use crate::build::memo::{self, Memo};
use crate::build::num::Coeff;
use crate::expr::{Expr, Node, Special};
use crate::number::{Integer, Number};

/// `exprtools.decompose_power`: `factor` as `base**e` with integer `e`.
fn decompose_power(factor: &Expr) -> (Expr, Integer) {
    let c = factor.context();
    let (base, exp) = c.as_base_exp(factor);
    if let Some(n) = Coeff::of(&exp).filter(Coeff::is_number_class) {
        return match n {
            Coeff::Num(Number::Integer(i)) => (base, i),
            Coeff::Num(Number::Rational(r)) => {
                let root = c.pow_(
                    &base,
                    &c.number(Number::rational(Integer::ONE, r.denom().clone()).unwrap()),
                );
                (root, r.numer().clone())
            }
            _ => (factor.clone(), Integer::ONE),
        };
    }
    let (co, tail) = c.as_coeff_mul_rational(&exp);
    match co.as_fraction() {
        Some((p, q)) if p == Integer::Small(-1) && q.is_one() => {
            (c.pow_(&base, &tail), Integer::Small(-1))
        }
        Some((p, q)) if !(p.is_one() && q.is_one()) => {
            let inv = c.number(Number::rational(Integer::ONE, q).unwrap());
            let tail = c.keep_coeff(&inv, &tail);
            (c.pow_(&base, &tail), p)
        }
        _ => (factor.clone(), Integer::ONE),
    }
}

thread_local! {
    static RADICAL_COMPLEX: Memo<usize, Option<num_complex::Complex64>> = Default::default();
}

pub(crate) fn clear_memo() {
    memo::clear(&RADICAL_COMPLEX);
}

/// `complex(e)` for a number, as Python computes it through `evalf`:
/// infinities give `inf` and `zoo`/`nan` give `nan+nanj`.
#[doc(hidden)]
pub fn python_complex(e: &Expr) -> Option<num_complex::Complex64> {
    // Term order repeatedly converts the same exact radicals (notably in
    // algebraic coefficients). Admit only rational arithmetic, not roots
    // with mutable isolating intervals, user hooks or inexact operands.
    if matches!(e.node(), Node::Pow(_))
        && !crate::traverse::any_post_order(std::slice::from_ref(e), |term| {
            !matches!(
                term.node(),
                Node::Number(Number::Integer(_) | Number::Rational(_))
                    | Node::Add(_)
                    | Node::Mul(_)
                    | Node::Pow(_)
            )
        })
    {
        return memo::memoized_if(
            &RADICAL_COMPLEX,
            256,
            &e.context(),
            e,
            e.id(),
            || python_complex_checked(e),
            |value| value.is_some_and(|z| z.re.is_finite() && z.im.is_finite()),
        );
    }
    python_complex_checked(e)
}

fn python_complex_checked(e: &Expr) -> Option<num_complex::Complex64> {
    if crate::build::deferred_error_pending() || crate::build::func::eval_error_pending() {
        return None;
    }
    // Expr.as_terms catches TypeError and ValueError from complex(factor).
    // A failed numerical conversion is not a NaN coefficient, and its
    // deferred error must not leak out of the intentionally caught attempt.
    let previous = crate::build::take_deferred_error();
    let previous_eval = crate::build::func::take_eval_error();
    let value = python_complex_uncaught(e);
    let failure = crate::build::take_deferred_error();
    let eval_failure = crate::build::func::take_eval_error();
    let failure = failure.or(eval_failure);
    let failed = failure.is_some();
    if let Some(error) = previous {
        crate::build::defer_error(error);
    }
    if let Some(error) = previous_eval {
        crate::build::func::raise_eval(error);
    }
    if let Some(error) = failure {
        if !matches!(
            error,
            crate::Error::Type(_)
                | crate::Error::RelationalTruth(_)
                | crate::Error::InvalidArgument(_)
        ) {
            crate::build::defer_error(error);
        }
    }
    if failed { None } else { value }
}

fn python_complex_uncaught(e: &Expr) -> Option<num_complex::Complex64> {
    use num_complex::Complex64;
    match e.node() {
        Node::Special(Special::Infinity) => return Some(Complex64::new(f64::INFINITY, 0.0)),
        Node::Special(Special::NegativeInfinity) => {
            return Some(Complex64::new(f64::NEG_INFINITY, 0.0));
        }
        Node::Special(Special::ComplexInfinity | Special::NaN) => {
            return Some(Complex64::new(f64::NAN, f64::NAN));
        }
        _ => {}
    }
    // `Expr.__complex__`: `evalf()` (15 digits), then each part as a float.
    let c = e.context();
    let nodes = crate::traverse::post_order(std::slice::from_ref(e));
    if nodes
        .iter()
        .any(|n| matches!(n.node(), Node::Compound(k, _) if k.has_limits()))
    {
        // A Sum evaluates through evalf_sum (or fails, as SymPy raises
        // for a divergent sum).
        let r = c.evalf(e, 15, &crate::EvalfOptions::default()).ok()?;
        return match r.node() {
            Node::Number(n) => Some(Complex64::new(py_float(n), 0.0)),
            _ => None,
        };
    }
    // (A number evalf can't take is no coefficient: `complex()` raises.)
    let r = match c.evalf(e, 15, &crate::EvalfOptions::default()) {
        Ok(r) => r,
        // `Expr.as_terms` catches only TypeError and ValueError.
        Err(crate::EvalfError::PrecisionExhausted(m)) => {
            crate::build::defer_error(crate::Error::PrecisionExhausted(m));
            return None;
        }
        Err(_) => return None,
    };
    // `oo.as_real_imag()` is `(oo, 0)`, of `zoo` and `nan` `(nan, nan)`.
    match r.node() {
        Node::Special(Special::Infinity) => return Some(Complex64::new(f64::INFINITY, 0.0)),
        Node::Special(Special::NegativeInfinity) => {
            return Some(Complex64::new(f64::NEG_INFINITY, 0.0));
        }
        Node::Special(Special::ComplexInfinity | Special::NaN) => {
            return Some(Complex64::new(f64::NAN, f64::NAN));
        }
        _ => {}
    }
    let part = |x: &Expr| -> Option<f64> {
        match x.node() {
            Node::Number(n) => Some(py_float(n)),
            Node::Special(Special::Infinity) => Some(f64::INFINITY),
            Node::Special(Special::NegativeInfinity) => Some(f64::NEG_INFINITY),
            Node::Special(Special::NaN) => Some(f64::NAN),
            _ => None,
        }
    };
    let imag = |x: &Expr| -> Option<f64> {
        match x.node() {
            Node::Special(Special::ImaginaryUnit) => Some(1.0),
            Node::Mul(a)
                if a.len() == 2 && matches!(a[1].node(), Node::Special(Special::ImaginaryUnit)) =>
            {
                part(&a[0])
            }
            Node::Mul(a)
                if a.len() == 2 && matches!(a[0].node(), Node::Special(Special::ImaginaryUnit)) =>
            {
                part(&a[1])
            }
            _ => None,
        }
    };
    let simple = match r.node() {
        Node::Number(n) => Some(Complex64::new(py_float(n), 0.0)),
        Node::Add(a) if a.len() == 2 => {
            let (x, y) = (&a[0], &a[1]);
            match (part(x), imag(y), part(y), imag(x)) {
                (Some(re), Some(im), _, _) | (_, _, Some(re), Some(im)) => {
                    Some(Complex64::new(re, im))
                }
                _ => None,
            }
        }
        _ => imag(&r).map(|im| Complex64::new(0.0, im)),
    };
    if simple.is_some() {
        return simple;
    }
    // complex(evalf(e)) converts both real/imaginary parts, not an
    // approximate interpreter of the unevaluated expression. In particular,
    // a numeric function left unevaluated can still have (nan, nan) parts.
    let (re, im) = match c.as_real_imag_pub(&r) {
        Ok(parts) => parts,
        Err(error) => {
            crate::build::defer_error(error);
            return None;
        }
    };
    let float_part = |e: &Expr| match c.evalf(e, 15, &crate::EvalfOptions::default()) {
        Ok(v) => part(&v),
        Err(crate::EvalfError::PrecisionExhausted(m)) => {
            crate::build::defer_error(crate::Error::PrecisionExhausted(m));
            None
        }
        Err(_) => None,
    };
    Some(Complex64::new(float_part(&re)?, float_part(&im)?))
}

/// `float(n)` in Python: correctly rounded to 53 bits.
fn py_float(n: &Number) -> f64 {
    match n {
        Number::Float(f) => f.value(),
        _ => match crate::number::Float::from_mpf(n.to_mpf(53), 53) {
            Some(f) => f.value(),
            None => 0.0,
        },
    }
}

/// A monomial order of `sympy.polys.orderings`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MonomialOrder {
    Lex,
    Grlex,
    Grevlex,
    Ilex,
    Igrlex,
    Igrevlex,
}

impl MonomialOrder {
    /// The order named `name` (`monomial_key(name)`).
    pub fn from_name(name: &str) -> Option<MonomialOrder> {
        Some(match name {
            "lex" => MonomialOrder::Lex,
            "grlex" => MonomialOrder::Grlex,
            "grevlex" => MonomialOrder::Grevlex,
            "ilex" => MonomialOrder::Ilex,
            "igrlex" => MonomialOrder::Igrlex,
            "igrevlex" => MonomialOrder::Igrevlex,
            _ => return None,
        })
    }

    fn graded(self) -> bool {
        !matches!(self, Self::Lex | Self::Ilex)
    }

    /// Compare the negated SymPy monomial keys without visiting their zero
    /// coordinates. Negative exponents may order before or after an absent
    /// coordinate, depending on the order.
    fn compare(self, a: &PrintTerm, b: &PrintTerm) -> Ordering {
        let grade = a.degree.cmp(&b.degree);
        let exp = |order| match self {
            Self::Lex | Self::Grlex | Self::Igrevlex => Ordering::reverse(order),
            _ => order,
        };
        let tie = || match self {
            Self::Grevlex | Self::Igrevlex => exp(compare_powers(
                a.powers.iter().rev(),
                b.powers.iter().rev(),
                true,
            )),
            _ => exp(compare_powers(a.powers.iter(), b.powers.iter(), false)),
        };
        match self {
            Self::Grlex | Self::Grevlex => grade.reverse().then_with(tie),
            Self::Igrlex | Self::Igrevlex => grade.then_with(tie),
            _ => tie(),
        }
    }
}

struct PrintTerm {
    term: Expr,
    powers: Vec<(usize, Integer)>,
    degree: Integer,
    secondary: Key,
}

fn compare_powers<'a>(
    a: impl Iterator<Item = &'a (usize, Integer)>,
    b: impl Iterator<Item = &'a (usize, Integer)>,
    reversed_indices: bool,
) -> Ordering {
    let mut a = a.peekable();
    let mut b = b.peekable();
    loop {
        match (a.peek(), b.peek()) {
            (None, None) => return Ordering::Equal,
            (Some((_, p)), None) => return p.cmp(&Integer::ZERO),
            (None, Some((_, q))) => return Integer::ZERO.cmp(q),
            (Some((i, p)), Some((j, q))) => {
                let order = i.cmp(j);
                match if reversed_indices {
                    order.reverse()
                } else {
                    order
                } {
                    Ordering::Less => return p.cmp(&Integer::ZERO),
                    Ordering::Greater => return Integer::ZERO.cmp(q),
                    Ordering::Equal => {
                        let order = p.cmp(q);
                        if !order.is_eq() {
                            return order;
                        }
                        a.next();
                        b.next();
                    }
                }
            }
        }
    }
}

/// A term of a sum as `Expr.as_terms` describes it.
pub struct AsTerm {
    pub term: Expr,
    /// The numeric coefficient, as Python's `complex`.
    pub coeff: num_complex::Complex64,
    /// The exponents of the generators in its commutative factors.
    pub monom: Vec<Integer>,
    /// Its noncommutative factors.
    pub ncpart: Vec<Expr>,
}

/// The terms of `e` (a sum's, else `e` itself).
fn sum_terms(e: &Expr) -> Vec<Expr> {
    match e.node() {
        _ if crate::opaque::assoc_is_mul(e) == Some(false) => sympy_args(e),
        _ if crate::ext::operations::is_add(e) => e.args().to_vec(),
        _ => vec![e.clone()],
    }
}

/// `e.as_terms()`: the terms of `e`, and the generators (the bases of the
/// commutative factors, in sort-key order) their monomials refer to.
pub fn as_terms(e: &Expr) -> (Vec<AsTerm>, Vec<Expr>) {
    terms_of(&sum_terms(e))
}

/// `sorted(gens, key=default_sort_key)` of `as_terms`' set of generators,
/// given in the order they were added. When two keys are unordered
/// (`x` and `x**1.0`: `Integer(1)` and `Float(1.0)` are neither `<` nor
/// `==`), the result depends on the set's iteration order, which
/// [`structural_hash`](crate::python_hash) replays.
fn sorted_gens(gen_keys: Vec<(Key, Expr)>) -> Vec<(Key, Expr)> {
    let lt = |a: &(Key, Expr), b: &(Key, Expr)| a.0.py_cmp(&b.0) == Some(std::cmp::Ordering::Less);
    let mut sorted = gen_keys.clone();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    if sorted.windows(2).all(|w| lt(&w[0], &w[1])) {
        return sorted;
    }
    let hashed = gen_keys
        .iter()
        .enumerate()
        .map(|(i, g)| crate::python_hash::structural_hash(&g.1).map(|h| (i, h)))
        .collect::<Option<Vec<_>>>();
    let Some(hashed) = hashed else {
        return sorted;
    };
    let mut in_set_order: Vec<(Key, Expr)> =
        crate::python_hash::py_set_order_by(hashed, |(_, h)| *h)
            .into_iter()
            .map(|(i, _)| gen_keys[i].clone())
            .collect();
    super::py_sort::py_sort_by(&mut in_set_order, false, lt);
    in_set_order
}

struct Term {
    term: Expr,
    coeff: num_complex::Complex64,
    cpart: Vec<(Expr, Integer)>,
    ncpart: Vec<Expr>,
}

/// Collect generator order and sparse term data once. Only the public
/// `as_terms` inspection API needs the dense exponent vectors.
fn collect_terms(args: &[Expr]) -> (Vec<Term>, Vec<Expr>) {
    let Some(first) = args.first() else {
        return (vec![], vec![]);
    };
    let c = first.context();
    let mut terms = Vec::with_capacity(args.len());
    let mut gens: Vec<Expr> = Vec::new();
    let mut seen = crate::hash::ExprSet::default();
    for term in args {
        let (coeff, rest) = c.as_coeff_mul(term);
        let mut z = if matches!(coeff, Coeff::NaN | Coeff::Zoo) {
            // SymPy's complex(nan/zoo) has two NaN components. Giving it
            // a zero imaginary component also changes term-order keys.
            num_complex::Complex64::new(f64::NAN, f64::NAN)
        } else {
            match coeff.as_number() {
                Some(n) => num_complex::Complex64::new(py_float(n), 0.0),
                None => num_complex::Complex64::new(coeff.to_f64(), 0.0),
            }
        };
        let mut cpart: Vec<(Expr, Integer)> = Vec::new();
        let mut ncpart: Vec<Expr> = Vec::new();
        if !rest.is_one() {
            // `Mul.make_args` of a `MatMul` are its arguments.
            let factors = if crate::ext::operations::is_mul(&rest) {
                rest.args().to_vec()
            } else {
                c.make_mul_args(&rest)
            };
            for factor in factors {
                if crate::assume::is_number(&factor) {
                    if let Some(v) = python_complex(&factor) {
                        z = super::python_complex::multiply(z, v);
                        continue;
                    }
                }
                // as_terms requires an affirmative commutativity fact.
                // A Boolean-valued Piecewise can have unknown commutativity
                // even though its expression flags contain no NC symbol.
                if crate::assume::ask(&factor, crate::assume::Fact::Commutative) != Some(true) {
                    ncpart.push(factor);
                    continue;
                }
                let (base, exp) = decompose_power(&factor);
                if let Some(slot) = cpart.iter_mut().find(|(b, _)| *b == base) {
                    slot.1 = exp;
                } else {
                    cpart.push((base.clone(), exp));
                }
                if seen.insert(base.clone()) {
                    gens.push(base);
                }
            }
        }
        terms.push(Term {
            term: term.clone(),
            coeff: z,
            cpart,
            ncpart,
        });
    }
    let mut keys = SortKeys;
    let gens = sorted_gens(gens.into_iter().map(|g| (keys.key(&g), g)).collect());
    (terms, gens.into_iter().map(|(_, g)| g).collect())
}

fn generator_indices(gens: &[Expr]) -> crate::hash::ExprMap<usize> {
    gens.iter().cloned().zip(0..).collect()
}

fn terms_of(args: &[Expr]) -> (Vec<AsTerm>, Vec<Expr>) {
    let (terms, gens) = collect_terms(args);
    let index = generator_indices(&gens);
    let terms = terms
        .into_iter()
        .map(|t| {
            let mut monom = vec![Integer::ZERO; gens.len()];
            for (b, e) in t.cpart {
                monom[index[&b]] = e;
            }
            AsTerm {
                term: t.term,
                coeff: t.coeff,
                monom,
                ncpart: t.ncpart,
            }
        })
        .collect();
    (terms, gens)
}

/// The special case of `as_ordered_terms()` (with no order):
/// Add(Number, Mul(Number, expr)), with the first number positive and the
/// second negative, stays in that order (`1 - x`).
pub fn ordered_terms_special_case(e: &Expr) -> Option<Vec<Expr>> {
    if crate::opaque::assoc_is_mul(e) != Some(false) {
        return None;
    }
    let args = sum_terms(e);
    let is_num = |x: &Expr| {
        x.is_number()
        // Number or NumberSymbol
        || matches!(x.node(), Node::Special(s) if s.is_number_class()
            || matches!(s, Special::Pi | Special::E | Special::EulerGamma
            | Special::Catalan | Special::GoldenRatio | Special::TribonacciConstant))
    };
    let mut add_args = args.clone();
    add_args.sort_by_key(|x| !is_num(x));
    if add_args.len() == 2 && is_num(&add_args[0]) && matches!(add_args[1].node(), Node::Mul(_)) {
        let mut mul_args = sympy_args(&add_args[1]);
        mul_args.sort_by_key(|x| !is_num(x));
        let num = |x: &Expr| matches!(Coeff::of(x), Some(n) if n.is_number_class());
        if mul_args.len() == 2
            && num(&mul_args[0])
            && crate::assume::facts(&add_args[0]).positive() == Some(true)
            && crate::assume::facts(&mul_args[0]).negative() == Some(true)
        {
            return Some(add_args);
        }
    }
    None
}

/// `Add.as_ordered_terms()`: the terms of a sum in printing order.
pub fn ordered_terms(e: &Expr) -> Vec<Expr> {
    ordered_terms_with(e, None)
}

/// `e.as_ordered_terms(order)`, with `order` a monomial order and whether
/// it is reversed (`'rev-lex'`). None is the default order: `lex`, after
/// the special case for `1 - x`.
pub fn ordered_terms_with(e: &Expr, order: Option<(MonomialOrder, bool)>) -> Vec<Expr> {
    let args = sum_terms(e);
    let (morder, reverse) = order.unwrap_or((MonomialOrder::Lex, false));
    if order.is_none()
        && let Some(special) = ordered_terms_special_case(e)
    {
        return special;
    }
    let mut keys = SortKeys;
    let (terms, gens) = collect_terms(&args);
    let index = generator_indices(&gens);
    let mut keyed: Vec<PrintTerm> = terms
        .into_iter()
        .map(|t| {
            let mut powers: Vec<_> = t
                .cpart
                .into_iter()
                .filter(|(_, power)| !power.is_zero())
                .map(|(base, power)| (index[&base], power))
                .collect();
            powers.sort_unstable_by_key(|(i, _)| *i);
            let degree = if morder.graded() {
                powers.iter().fold(Integer::ZERO, |d, (_, p)| d.add(p))
            } else {
                Integer::ZERO
            };
            let (re, im) = (t.coeff.re, t.coeff.im);
            let coeff = Key::tuple(vec![
                Key::tuple(vec![Key::Bool(im != 0.0), Key::Float(im)]),
                Key::tuple(vec![Key::Float(re), Key::Float(im)]),
            ]);
            let nc = t.ncpart.iter().map(|f| keys.key(f)).collect();
            PrintTerm {
                term: t.term,
                powers,
                degree,
                secondary: Key::tuple(vec![Key::tuple(nc), coeff]),
            }
        })
        .collect();
    let is_order =
        |t: &PrintTerm| matches!(t.term.node(), Node::Compound(crate::Compound::Order, _));
    // The secondary keys can hold NaN, so keep CPython's comparison schedule.
    let lt = |a: &PrintTerm, b: &PrintTerm| match morder.compare(a, b) {
        Ordering::Equal => a.secondary.py_cmp(&b.secondary) == Some(Ordering::Less),
        order => order.is_lt(),
    };
    if !keyed.iter().any(is_order) {
        super::py_sort::py_sort_by(&mut keyed, reverse, lt);
        return keyed.into_iter().map(|t| t.term).collect();
    }
    // With an Order term: both parts in reverse order (Python's stable
    // `reverse=True`), the Order terms last.
    let (mut orders, mut rest): (Vec<_>, Vec<_>) = keyed.into_iter().partition(is_order);
    super::py_sort::py_sort_by(&mut rest, true, lt);
    super::py_sort::py_sort_by(&mut orders, true, lt);
    rest.into_iter().chain(orders).map(|t| t.term).collect()
}

#[cfg(test)]
#[path = "terms/tests.rs"]
mod tests;
