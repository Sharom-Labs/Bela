//! Expressions as polynomials: SymPy's `polyutils` (`_dict_from_expr`,
//! `_sort_gens`), `constructor.construct_domain`, `Poly` conversion, and the
//! `polytools` entry points `factor`, `factor_list`, `sqf`, `sqf_list`,
//! `gcd`, `lcm`, `cancel` and `rationaltools.together`, over the dense
//! algorithms of `bela-polys`.
//!
//! SymPy's defaults apply: no generators given, `expand=True` and
//! `greedy` unset, so only numbers and `I` are coefficients and every
//! other factor becomes a generator. Coefficients must be integers or
//! rationals (`ZZ` and `QQ`); `I` (`ZZ_I`, `QQ_I`), floats (`RR`, `CC`) and
//! symbolic coefficients (`EX`, polynomial rings) are not supported yet.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::hash::ExprMap;

use num_bigint::BigInt;
use num_traits::Zero as _;
use bela_polys::densebasic::{Dmp, dmp_from_dict, dmp_to_dict};
use bela_polys::domain::{Coef, Dom, PolyError};
use bela_polys::rings::{PolyRing, SPoly};
use bela_polys::{euclidtools as eu, sqfreetools as sq};

use crate::Result;
use crate::display::to_str;
use crate::error::Error;
use crate::expr::{Context, Expr, Node, Special};
use crate::number::{Integer, Number};
use crate::options::PolyOpts;

pub mod basic;
pub mod cancel_monomial;
pub mod cancel_sparse;
pub mod cancellation;
pub mod coefficients;

mod coef;
pub mod conversion;
pub mod domains;
mod errors;
pub mod ex;
pub mod factorization;
pub mod gcd;
pub mod hidden_zeros;
pub mod holes;

pub mod numeric_factors;
pub mod rational;

pub use coef::{
    coef_to_expr, dom_coef_to_expr, expr_gen, expr_to_coef, float_from_sympy, gen_expr, number_mpf,
    polynomial_from_terms,
};

pub use errors::{PolificationFailed, is_polynomial_error, poly_err};
pub(crate) use ex::{ex_elem, ex_expr};

/// A polynomial in the expression generators `gens` over `ZZ` or `QQ`
/// (SymPy's `Poly`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Poly {
    pub rep: Dmp,
    pub gens: Vec<Expr>,
    pub dom: Dom,
}

/// A term's coefficient factors and its `{generator: exponent}` elements.
type RawTerm = (Vec<Expr>, Vec<(Expr, Integer)>);

/// `_gens_order` from `polyutils.py`.
pub(crate) fn gens_order(name: &str) -> Option<i64> {
    let c = name.chars().next()?;
    if name.chars().count() != 1 || !c.is_ascii_lowercase() {
        return None;
    }
    let i = c as i64 - 'a' as i64;
    Some(match c {
        'a'..='o' => 301 + i,
        'p'..='w' => 216 + (c as i64 - 'p' as i64),
        _ => 124 + (c as i64 - 'x' as i64),
    })
}

/// A generator's `(rank, name, index)` sort key.
type GenKey = (i64, String, BigInt);

thread_local! {
    /// [`gen_key`] of compound generators: the solvers build polynomials
    /// in the same large generators again and again, and the key prints
    /// the generator.
    static GEN_KEYS: crate::build::memo::Memo<usize, GenKey> = Default::default();
}

thread_local! {
    /// `cancel(e)` with the default options, by the integer digit limit.
    static CANCELED: crate::build::memo::Memo<usize, Result<Expr>> = Default::default();
}

/// Empty the generator-key and `cancel` memos.
pub(crate) fn clear_memo() {
    crate::build::memo::clear(&GEN_KEYS);
    crate::build::memo::clear(&CANCELED);
}

/// `_sort_gens`' `order_key`: `(rank, name, index)` from `^(.*?)(\d*)$`.
fn gen_key(e: &Expr) -> GenKey {
    if matches!(e.node(), Node::Symbol(_)) {
        return gen_key_uncached(e);
    }
    crate::build::memo::memoized(
        &GEN_KEYS,
        4096,
        &e.context(),
        e,
        crate::display::digits::current_limit(),
        || gen_key_uncached(e),
    )
}

fn gen_key_uncached(e: &Expr) -> GenKey {
    let s = to_str(e);
    // `$` with re.MULTILINE: the first line break ends the match.
    let line = s.split('\n').next().unwrap_or("");
    let digits = line.chars().rev().take_while(char::is_ascii_digit).count();
    let (name, index) = line.split_at(line.len() - digits);
    let index = if index.is_empty() {
        BigInt::zero()
    } else {
        index.parse().unwrap()
    };
    (gens_order(name).unwrap_or(1000), name.to_string(), index)
}

/// Below this many terms a linear scan finds a monomial faster than hashing.
const DICT_SCAN_LIMIT: usize = 16;

/// The largest exponent a polynomial generator takes: a dense poly of
/// degree `n` holds `n + 1` coefficients, so a larger one couldn't be
/// allocated (`x**(2**62)` overflows the capacity, `x**(2**40)` exhausts
/// memory, either a crash). `poly_power` keeps larger powers whole.
const MAX_MONOM_EXPONENT: u64 = 1 << 24;

pub use crate::build::memo::KeptPowers;

// Whether inferred generators keep exponents of any size, for an
// algorithm that never converts the terms to machine-word monomials.
use crate::build::memo::SPARSE_EXPONENTS;

/// Run `f` inferring generators with exponents of any size (see
/// [`SPARSE_EXPONENTS`]).
pub(crate) fn with_sparse_exponents<R>(f: impl FnOnce() -> R) -> R {
    let outer = SPARSE_EXPONENTS.replace(true);
    let _scope = crate::unwind::OnDrop(|| SPARSE_EXPONENTS.set(outer));
    f()
}

/// Run `f` inferring generators whose monomials take any exponents, as
/// SymPy's `sring` does (the same scope as [`with_sparse_exponents`], so the
/// memo key covers it): for a caller that checks the exponents itself.
pub(crate) fn with_whole_monomials<R>(f: impl FnOnce() -> R) -> R {
    with_sparse_exponents(f)
}

use crate::build::memo::KEPT_POWERS;

/// Run `f` with powers kept whole allowed as `mode` says (nested scopes
/// override, so an algorithm that depends on the degrees can fail again).
pub fn with_kept_powers<R>(mode: KeptPowers, f: impl FnOnce() -> R) -> R {
    let outer = KEPT_POWERS.replace(mode);
    let _scope = crate::unwind::OnDrop(|| KEPT_POWERS.set(outer));
    f()
}

/// A power kept whole gives SymPy's answer only where the current
/// [`KeptPowers`] mode allows it. Elsewhere the answer would be incomplete
/// or wrong (`solve(x**(2**40) - 1, x)` as `[1]`), so the computation fails
/// with `NotImplementedError` (SymPy's dense algorithms don't finish there
/// either).
fn check_kept_powers(kept: &[(Expr, Expr, Integer)], gens: &[Expr]) {
    let base_of = |g: &Expr| {
        kept.iter()
            .find(|(k, _, _)| k == g)
            .map_or_else(|| g.clone(), |(_, b, _)| b.clone())
    };
    let bases: Vec<Expr> = gens.iter().map(base_of).collect();
    let mode = KEPT_POWERS.get();
    for (_, b, e) in kept {
        let ok = match mode {
            KeptPowers::Fail => false,
            KeptPowers::Independent => bases.iter().filter(|x| *x == b).count() == 1,
            KeptPowers::Any => true,
        };
        if !ok {
            crate::build::defer_error(Error::NotImplemented(format!(
                "exponent {e} of {} is too large for bela's polynomials",
                to_str(b)
            )));
            return;
        }
    }
}

/// Whether `±e` is a valid exponent of a generator (see
/// [`MAX_MONOM_EXPONENT`]).
pub fn monom_exponent_fits(e: &Integer) -> bool {
    e.to_i64()
        .is_some_and(|v| v.unsigned_abs() <= MAX_MONOM_EXPONENT)
}

pub fn monom_usize(m: &[Integer]) -> Vec<usize> {
    m.iter()
        .map(|e| e.to_i64().expect("exponent fits") as usize)
        .collect()
}

/// `polyutils._not_a_coeff` for symbolic nonfinite atoms.
pub(super) fn nonfinite_coefficient(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(
            Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity | Special::NaN
        )
    )
}

/// What `_construct_simple` found: a domain, a composite domain to
/// construct (`None`), or `EX` (`False`).
pub(crate) enum Simple {
    Domain(Dom, Vec<Coef>),
    Composite,
    Expression,
}

/// `_sort_gens(gens, wrt=wrt, sort=sort)`: stable, by `(rank, name, index)`.
pub(crate) fn sort_gens_by(mut gens: Vec<Expr>, wrt: &[String], sort: &[String]) -> Vec<Expr> {
    // _sort_gens explicitly str()s every generator, including inside Rust
    // operations that never enter a Python-facing printer.
    let _digits = crate::display::digits::DecimalDigitsGuard::for_host();
    // Python's sorted evaluates its key even for a single generator;
    // Rust's sort_by_cached_key skips it. str() may raise in that case too.
    if gens.len() == 1 {
        if wrt.is_empty() && sort.is_empty() {
            gen_key(&gens[0]);
        } else {
            crate::options::gen_order_key(&to_str(&gens[0]), wrt, sort);
        }
    } else if wrt.is_empty() && sort.is_empty() {
        gens.sort_by_cached_key(gen_key);
    } else {
        gens.sort_by_cached_key(|g| crate::options::gen_order_key(&to_str(g), wrt, sort));
    }
    gens
}

/// [`sort_gens_by`] with each power kept whole in its base's place, where
/// SymPy has that base as the generator: the terms then compare in the
/// same (lex) order, a kept power taking only the exponents 0 and 1.
fn sort_gens_with_kept(
    gens: Vec<Expr>,
    kept: &[(Expr, Expr, Integer)],
    wrt: &[String],
    sort: &[String],
) -> Vec<Expr> {
    if kept.is_empty() {
        return sort_gens_by(gens, wrt, sort);
    }
    let stand_in = |g: &Expr| {
        kept.iter()
            .find(|(k, _, _)| k == g)
            .map_or_else(|| g.clone(), |(_, b, _)| b.clone())
    };
    let ins: Vec<Expr> = gens.iter().map(stand_in).collect();
    let sorted = sort_gens_by(ins.clone(), wrt, sort);
    let mut gens: Vec<Option<Expr>> = gens.into_iter().map(Some).collect();
    sorted
        .iter()
        .map(|s| {
            let i = ins
                .iter()
                .zip(&gens)
                .position(|(x, g)| x == s && g.is_some())
                .expect("a generator per stand-in");
            gens[i].take().expect("unused")
        })
        .collect()
}

pub use crate::ext::polys::not_an_expr;

/// A multiplicity in a factor list: a Python `int` (from `Poly.factor_list`)
/// or a SymPy expression, which SymPy keeps apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mult {
    Py(i64),
    Ex(Expr),
}

impl Mult {
    pub fn expr(&self, c: &Context) -> Expr {
        match self {
            Mult::Py(k) => c.int(*k),
            Mult::Ex(e) => e.clone(),
        }
    }

    /// Python `==` (`2 == Integer(2)`).
    pub(crate) fn same(&self, o: &Mult, c: &Context) -> bool {
        match (self, o) {
            (Mult::Py(a), Mult::Py(b)) => a == b,
            _ => self.expr(c) == o.expr(c),
        }
    }

    /// Python `+`: `int + int` stays an `int`.
    pub(crate) fn add(&self, o: &Mult, c: &Context) -> Mult {
        match (self, o) {
            (Mult::Py(a), Mult::Py(b)) => Mult::Py(a + b),
            _ => Mult::Ex(c.add_(vec![self.expr(c), o.expr(c)])),
        }
    }
}

#[cfg(test)]
mod monomial_slot_tests;

#[cfg(test)]
mod nonfinite_domain_adoption_tests;
