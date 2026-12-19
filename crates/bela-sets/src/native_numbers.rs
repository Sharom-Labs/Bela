//! Native-only number sets. An undecided membership is never a rejection.

use crate::assume::{facts, fuzzy_and};
use crate::build::logic::is_expr;
use crate::display::{StrPrinter, rules};
use crate::ext::{ExtFamily, ExtHead, families::NATIVE_NUMBER_SETS, flags};
use crate::{Compound, Context, Error, Expr, Func, Integer, Node, Number, Result, Special};

#[derive(Clone, Copy)]
#[repr(u16)]
enum NumberSet {
    GaussianIntegers,
    Algebraics,
    Irrationals,
    ExtendedReals,
    Composites,
    Transcendentals,
    RiemannSphere,
}

const SETS: [(&str, NumberSet); 7] = [
    ("GaussianIntegers", NumberSet::GaussianIntegers),
    ("Algebraics", NumberSet::Algebraics),
    ("Irrationals", NumberSet::Irrationals),
    ("ExtendedReals", NumberSet::ExtendedReals),
    ("Composites", NumberSet::Composites),
    ("Transcendentals", NumberSet::Transcendentals),
    ("RiemannSphere", NumberSet::RiemannSphere),
];

pub fn named(cx: &Context, name: &str) -> Result<Option<Expr>> {
    let half_line = match name {
        "PositiveReals" => Some((true, true)),
        "NonNegativeReals" => Some((true, false)),
        "NegativeReals" => Some((false, true)),
        "NonPositiveReals" => Some((false, false)),
        _ => None,
    };
    let integer_ray = match name {
        "PositiveIntegers" => Some((1i64, true)),
        "NonNegativeIntegers" => Some((0, true)),
        "NegativeIntegers" => Some((-1, false)),
        "NonPositiveIntegers" => Some((0, false)),
        _ => None,
    };
    if let Some((edge, up)) = integer_ray {
        use crate::range::RangeContext;
        crate::install();
        // Equal to `Integers & PositiveReals` and its siblings, which
        // evaluate to these ranges; printed by name.
        return if up {
            cx.range_new(&[cx.integer(edge), cx.oo(), cx.one()])
        } else {
            cx.range_new(&[cx.neg_oo(), cx.integer(edge + 1), cx.one()])
        }
        .map(Some);
    }
    if let Some((positive, open)) = half_line {
        crate::install();
        return if positive {
            cx.interval(&cx.zero(), &cx.oo(), open, true)
        } else {
            cx.interval(&cx.neg_oo(), &cx.zero(), true, open)
        }
        .map(Some);
    }
    Ok(SETS.iter().find(|(n, _)| *n == name).map(|(_, k)| {
        crate::install();
        cx.set_raw(
            Compound::Ext(ExtHead::new(
                NATIVE_NUMBER_SETS,
                *k as u16,
                flags::SET | flags::BASIC | flags::NOT_A_NUMBER,
            )),
            vec![],
        )
    }))
}

pub(crate) fn half_line_name(s: &Expr) -> Option<&'static str> {
    use crate::set_node::{is_neg_oo, is_oo};
    let iv = s.context().iv(s)?;
    if iv.start.is_zero() && is_oo(&iv.end) && iv.ro {
        Some(if iv.lo {
            "PositiveReals"
        } else {
            "NonNegativeReals"
        })
    } else if iv.end.is_zero() && is_neg_oo(&iv.start) && iv.lo {
        Some(if iv.ro {
            "NegativeReals"
        } else {
            "NonPositiveReals"
        })
    } else {
        None
    }
}

pub(crate) fn membership(cx: &Context, head: ExtHead, e: &Expr) -> Result<Option<Expr>> {
    decidable(cx, SETS[usize::from(head.index)].1, e).map(|r| r.map(|b| cx.boolean(b)))
}

fn decidable(cx: &Context, set: NumberSet, e: &Expr) -> Result<Option<bool>> {
    let f = facts(e);
    if !is_expr(e) || matches!(e.node(), Node::Special(Special::NaN)) {
        return Ok(Some(false));
    }
    let result = match set {
        NumberSet::RiemannSphere => match e.node() {
            Node::Special(Special::ComplexInfinity) => Some(true),
            Node::Special(Special::Infinity | Special::NegativeInfinity) => Some(false),
            _ => f.complex(),
        },
        NumberSet::ExtendedReals => f.extended_real(),
        _ if f.finite() == Some(false) => Some(false),
        NumberSet::GaussianIntegers => {
            if f.complex() == Some(false) {
                Some(false)
            } else if f.real() == Some(true) {
                f.integer()
            } else {
                let (re, im) = cx.as_real_imag_pub(e)?;
                fuzzy_and([facts(&re).integer(), facts(&im).integer()])
            }
        }
        NumberSet::Composites => composite(e),
        NumberSet::Irrationals => {
            if f.real() == Some(false) || e.as_number().is_some() || f.rational() == Some(true) {
                Some(false)
            } else if irrational_radical(e)
                || (f.real() == Some(true) && transcendental(e).is_some())
            {
                Some(true)
            } else {
                f.irrational()
            }
        }
        NumberSet::Algebraics | NumberSet::Transcendentals => {
            let is_algebraics = matches!(set, NumberSet::Algebraics);
            if f.complex() == Some(false) {
                Some(false)
            } else if algebraic(e, &mut 64)
                || (matches!(e.node(), Node::Symbol(_)) && f.algebraic() == Some(true))
            {
                Some(is_algebraics)
            } else if transcendental(e).is_some() {
                Some(!is_algebraics)
            } else {
                None
            }
        }
    };
    Ok(result)
}

fn composite(e: &Expr) -> Option<bool> {
    let f = facts(e);
    if let Some(i) = e.as_number().and_then(Number::as_integer) {
        if *i <= Integer::ONE {
            return Some(false);
        }
        if i.bit_length() <= 64 {
            return f.composite(); // Deterministic in this range.
        }
        let n = i.to_big();
        // A divisor proves compositeness; passing these tests proves nothing.
        return [2u32, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31]
            .iter()
            .any(|&p| (&n % p) == 0.into())
            .then_some(true);
    }
    if f.integer() == Some(false) || f.positive() == Some(false) {
        Some(false)
    } else if matches!(e.node(), Node::Symbol(_)) {
        f.composite()
    } else {
        None
    }
}

fn exact(e: &Expr) -> Option<&Number> {
    e.as_number().filter(|n| !matches!(n, Number::Float(_)))
}

fn algebraic(e: &Expr, fuel: &mut u8) -> bool {
    if *fuel == 0 {
        return false;
    }
    *fuel -= 1;
    match e.node() {
        Node::Number(_)
        | Node::Special(
            Special::ImaginaryUnit | Special::GoldenRatio | Special::TribonacciConstant,
        ) => true,
        Node::Add(_) | Node::Mul(_) => e.args().iter().all(|arg| algebraic(arg, fuel)),
        Node::Func(Func::Exp, args) => {
            matches!(args.as_ref(), [x] if exact(x).is_some_and(Number::is_zero))
        }
        Node::Pow([base, exponent]) => exact(exponent).is_some_and(|q| {
            // A negative rational power also requires a proved nonzero base.
            (q.is_positive() || facts(base).zero() == Some(false)) && algebraic(base, fuel)
        }),
        _ => false,
    }
}

fn irrational_radical(e: &Expr) -> bool {
    let Node::Pow([base, exponent]) = e.node() else {
        return false;
    };
    let Some(Number::Rational(p)) = exact(exponent) else {
        return false;
    };
    if *p.numer() != Integer::ONE || *p.denom() != Integer::from(2) {
        return false;
    }
    let Some(q) = exact(base)
        .filter(|n| n.is_positive())
        .and_then(Number::to_big_rational)
    else {
        return false;
    };
    !Integer::from_big(q.numer().clone()).nth_root(2).1
        || !Integer::from_big(q.denom().clone()).nth_root(2).1
}

/// The evidence is the matching theorem with all of its premises checked;
/// in particular, a failed algebraicity proof is not a transcendence proof.
#[derive(Clone, Copy)]
enum Transcendence {
    ProvedConstant,
    HermiteLindemann,
    GelfondSchneider,
}

fn transcendental(e: &Expr) -> Option<Transcendence> {
    match e.node() {
        Node::Special(Special::Pi | Special::E) => Some(Transcendence::ProvedConstant),
        Node::Func(Func::Exp, args) if args.len() == 1 => {
            let x = &args[0];
            (exact(x).is_some_and(|n| !n.is_zero()) || irrational_radical(x))
                .then_some(Transcendence::HermiteLindemann)
        }
        Node::Pow([base, exponent]) => (exact(base).is_some_and(|n| !n.is_zero() && !n.is_one())
            && irrational_radical(exponent))
        .then_some(Transcendence::GelfondSchneider),
        _ => None,
    }
}

struct NumberSets;

impl ExtFamily for NumberSets {
    fn name(&self, h: ExtHead) -> &'static str {
        SETS[usize::from(h.index)].0
    }

    fn rebuild(&self, cx: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        if args.is_empty() {
            return Ok(cx.set_raw(Compound::Ext(h), args));
        }
        Err(Error::Type(format!("{} takes no arguments", self.name(h))))
    }
}

impl rules::DisplayRules for NumberSets {
    fn str(&self, _: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        let Node::Compound(Compound::Ext(h), _) = e.node() else {
            return None;
        };
        Some(self.name(*h).into())
    }
}

pub(super) fn install() {
    crate::ext::register(NATIVE_NUMBER_SETS, &NumberSets);
    rules::register_family(NATIVE_NUMBER_SETS, &NumberSets);
}
