//! The set of primes, and bounded intersections with unit-step ranges.

use crate::display::{StrPrinter, rules};
use crate::ext::{ExtFamily, ExtHead, families::PRIME_SETS, flags};
use crate::{Compound, Context, Error, Expr, Integer, Node, Result};

const FLAGS: u32 = flags::SET | flags::BASIC | flags::NOT_A_NUMBER;
pub const PRIMES: Compound = Compound::Ext(ExtHead::new(PRIME_SETS, 0, FLAGS));
pub const PRIME_SEQUENCE: Compound = Compound::Ext(ExtHead::new(PRIME_SETS, 1, FLAGS));

pub fn all(cx: &Context) -> Expr {
    crate::install();
    cx.set_raw(PRIMES, vec![])
}

pub fn bounded(cx: &Context, lower: Integer, upper: Integer) -> Expr {
    crate::install();
    let lower = lower.max(Integer::from(2));
    cx.set_raw(
        PRIME_SEQUENCE,
        vec![cx.big(lower.to_big()), cx.big(upper.to_big())],
    )
}

pub fn bounds(expr: &Expr) -> Option<(&Integer, &Integer)> {
    match expr.node() {
        Node::Compound(k, a) if *k == PRIME_SEQUENCE => {
            let [lo, hi] = a.as_ref() else { return None };
            Some((lo.as_number()?.as_integer()?, hi.as_number()?.as_integer()?))
        }
        _ => None,
    }
}

pub fn is_prime_set(expr: &Expr) -> bool {
    matches!(expr.node(), Node::Compound(Compound::Ext(h), _) if h.family == PRIME_SETS)
}

pub(crate) fn membership(cx: &Context, set: &Expr, value: &Expr) -> Result<Expr> {
    let facts = crate::assume::facts(value);
    if facts.integer() == Some(false) || facts.prime() == Some(false) {
        return Ok(cx.boolean(false));
    }
    let prime = if facts.prime() == Some(true) {
        cx.boolean(true)
    } else {
        // Use the same logical proposition as the assumptions engine. An
        // undecidable test remains symbolic, rather than becoming false.
        cx.q(crate::predicate::Pred::Prime, std::slice::from_ref(value))
    };
    let Some((lo, hi)) = bounds(set) else {
        return Ok(prime);
    };
    if lo >= hi {
        return Ok(cx.boolean(false));
    }
    let lower = cx.relational(Compound::LessThan, &cx.big(lo.to_big()), value)?;
    let upper = cx.relational(Compound::StrictLessThan, value, &cx.big(hi.to_big()))?;
    cx.and_or(true, vec![lower, prime, upper])
}

struct PrimeSets;

impl ExtFamily for PrimeSets {
    fn name(&self, h: ExtHead) -> &'static str {
        if h.index == 0 {
            "PrimesType"
        } else {
            "PrimeSequence"
        }
    }
    fn module(&self, _: ExtHead) -> Option<&'static str> {
        Some("sympy_bela._prime_sets")
    }
    fn rebuild(&self, cx: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        if h.index == 0 && args.is_empty() {
            return Ok(all(cx));
        }
        if h.index == 1
            && let [a, b] = args.as_slice()
            && let Some(lo) = a.as_number().and_then(|n| n.as_integer())
            && let Some(hi) = b.as_number().and_then(|n| n.as_integer())
        {
            return Ok(bounded(cx, lo.clone(), hi.clone()));
        }
        Err(Error::Type("prime sequence bounds must be integers".into()))
    }
    fn intersection_sets(&self, cx: &Context, a: &Expr, b: &Expr) -> Option<Result<Option<Expr>>> {
        let Node::Compound(Compound::Range, args) = b.node() else {
            return None;
        };
        let [start, stop, step] = args.as_ref() else {
            return None;
        };
        if !step.is_one() {
            return None;
        }
        let lo = start.as_number()?.as_integer()?;
        let hi = stop.as_number()?.as_integer()?;
        let (lo, hi) = bounds(a).map_or((lo, hi), |(l, h)| (l.max(lo), h.min(hi)));
        Some(Ok(Some(bounded(cx, lo.clone(), hi.clone()))))
    }
}

impl rules::DisplayRules for PrimeSets {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        Some(if bounds(e).is_some() {
            format!("primes({})", p.stringify(e.args(), ", ", 0))
        } else {
            "Primes".into()
        })
    }
}

pub(super) fn install() {
    crate::ext::register(PRIME_SETS, &PrimeSets);
    rules::register_family(PRIME_SETS, &PrimeSets);
}
