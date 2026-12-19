//! Native expansion: run the selected kernel hints, not the compatibility
//! hint bundle. Extra admission checks keep principal branches and poles.
use crate::{Context, Error, Expr, Func, Hints, Node, Number, Result, Special, assume::facts};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Products,
    Log,
    Trig,
    Powers,
    Complex,
    Special,
    /// Unfold the uncommon trigonometric functions (haversine, versine,
    /// inverse_haversine, gudermannian) into their elementary definitions.
    UncommonTrig,
}

impl Kind {
    pub const ALL: [Self; 7] = [
        Self::Products,
        Self::Log,
        Self::Trig,
        Self::Powers,
        Self::Complex,
        Self::Special,
        Self::UncommonTrig,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Products => "products",
            Self::Log => "log",
            Self::Trig => "trig",
            Self::Powers => "powers",
            Self::Complex => "complex",
            Self::Special => "special",
            Self::UncommonTrig => "uncommon_trig",
        }
    }

    pub const fn methods(self) -> &'static [&'static str] {
        match self {
            Self::Products => &["expand_mul", "expand_multinomial"],
            Self::Log => &["expand_log"],
            Self::Trig => &["expand_trig"],
            Self::Powers => &["expand_power_base", "expand_power_exp"],
            Self::Complex => &["expand_complex"],
            Self::Special => &["expand_func", "hyperexpand"],
            Self::UncommonTrig => &["unfold"],
        }
    }
}

const SHALLOW: Hints = Hints {
    deep: false,
    power_base: false,
    power_exp: false,
    mul: false,
    log: false,
    multinomial: false,
    basic: false,
    complex: false,
    trig: false,
    force: false,
    factor: false,
};

fn positive(e: &Expr) -> bool {
    facts(e).positive() == Some(true) && facts(e).finite() == Some(true)
}

fn positive_integer(e: &Expr) -> Option<u32> {
    let n = e.as_number()?.as_integer()?.to_i64()?;
    (n > 0).then_some(())?;
    u32::try_from(n).ok()
}

// Keep every possibly partial opaque operand. Distributivity may otherwise
// cancel the last 1/x, for example when expanding x*(1 + 1/x).
fn collect_partial(e: &Expr, partial: &mut HashSet<Expr>, seen: &mut HashSet<Expr>) {
    if !seen.insert(e.clone()) {
        return;
    }
    match e.node() {
        Node::Number(_)
        | Node::Symbol(_)
        | Node::Special(Special::Pi | Special::E | Special::ImaginaryUnit) => {}
        Node::Add(a) | Node::Mul(a) => a.iter().for_each(|x| collect_partial(x, partial, seen)),
        Node::Pow([b, p]) if positive_integer(p).is_some() => collect_partial(b, partial, seen),
        _ if facts(e).finite() == Some(true) => {}
        _ => {
            partial.insert(e.clone());
        }
    }
}

fn preserve_partial(e: &Expr, r: &Expr) -> bool {
    let (mut before, mut after) = (HashSet::new(), HashSet::new());
    collect_partial(e, &mut before, &mut HashSet::new());
    collect_partial(r, &mut after, &mut HashSet::new());
    before == after
}

const TERM_LIMIT: usize = 32_768;
const TERM_LIMIT_MESSAGE: &str = "native product expansion exceeds its term budget";

fn guard_product_size(e: &Expr) -> Result<()> {
    let terms = |e: &Expr| {
        if matches!(e.node(), Node::Add(_)) {
            e.args().len()
        } else {
            1
        }
    };
    let size = match e.node() {
        Node::Mul(a) => a.iter().fold(1usize, |s, x| s.saturating_mul(terms(x))),
        Node::Pow([b, p]) => {
            // Number of distinct multinomial terms, not the larger
            // number of raw products before gathering like monomials.
            let n = positive_integer(p).unwrap_or(0) as usize;
            let mut count = 1usize;
            for i in 1..terms(b) {
                count = count.saturating_mul(n.saturating_add(i)) / i;
                if count > TERM_LIMIT {
                    break;
                }
            }
            count
        }
        _ => 1,
    };
    if size > TERM_LIMIT {
        return Err(Error::Unsupported(TERM_LIMIT_MESSAGE.into()));
    }
    Ok(())
}

// The trig kernel expands an n-way sum into products of sines and cosines,
// and integer multiples into Chebyshev polynomials. Check the size before
// the kernel allocates its polynomial or descends through the sum.
fn guard_trig_size(c: &Context, argument: &Expr) -> Result<()> {
    fn terms(c: &Context, e: &Expr) -> Result<usize> {
        crate::interrupt::check()?;
        let size = match e.node() {
            Node::Add(args) => {
                let mut size = 1usize;
                for a in args {
                    size = size.saturating_mul(2 * terms(c, a)?);
                    if size / 2 > TERM_LIMIT {
                        break;
                    }
                }
                size / 2
            }
            Node::Mul(_) => {
                let (n, _) = c.as_coeff_mul_rational(e);
                match n {
                    crate::build::num::Coeff::Num(Number::Integer(n)) => {
                        n.to_i64().map_or(usize::MAX, |n| {
                            let degree = usize::try_from(n.unsigned_abs()).unwrap_or(usize::MAX);
                            // High-degree coefficients have O(degree) bits.
                            // Budget their machine words as well as terms.
                            (degree / 2 + 1).saturating_mul(degree.div_ceil(64).max(1))
                        })
                    }
                    _ => 1,
                }
            }
            _ => 1,
        };
        if size > TERM_LIMIT {
            Err(Error::Unsupported(TERM_LIMIT_MESSAGE.into()))
        } else {
            Ok(size)
        }
    }
    terms(c, argument).map(|_| ())
}

fn log_base(e: &Expr) -> bool {
    match e.node() {
        Node::Number(n) => n.is_exact() && !n.is_zero(),
        Node::Mul(a) => a.iter().all(positive),
        Node::Pow([b, p]) => positive(b) && facts(p).real() == Some(true),
        Node::Func(Func::Exp, a) => matches!(&**a, [x] if facts(x).real() == Some(true)),
        _ => false,
    }
}

fn power_base(e: &Expr, p: &Expr) -> bool {
    match e.node() {
        Node::Mul(a) => {
            positive_integer(p).is_some()
                || (facts(p).finite() == Some(true) && a.iter().all(positive))
        }
        _ => false,
    }
}

fn expand_special(c: &Context, e: &Expr, method: Option<&str>) -> Result<Expr> {
    if let Node::Func(Func::Hyper, a) = e.node() {
        let [upper, lower, z] = &**a else {
            return Ok(e.clone());
        };
        // 0F0 is entire; admit other forms only on the original power
        // series chart, with positive lower parameters ruling out poles.
        let on_chart = z
            .as_number()
            .and_then(Number::to_big_rational)
            .is_some_and(|q| q.numer() < q.denom() && -q.numer() < *q.denom());
        if method != Some("expand_func")
            && (upper.args().is_empty() && lower.args().is_empty()
                || on_chart
                    && upper.args().len() <= lower.args().len() + 1
                    && lower.args().iter().all(positive))
        {
            return c.hyperexpand(e);
        }
        return Ok(e.clone());
    }
    if method == Some("hyperexpand") {
        return Ok(e.clone());
    }
    match e.node() {
        Node::Special(Special::GoldenRatio | Special::TribonacciConstant) => {
            c.expand_func(e, false)
        }
        Node::Func(Func::Gamma | Func::LogGamma | Func::Polygamma | Func::Beta | Func::Zeta, a)
            if a.iter().all(positive) =>
        {
            c.expand_func(e, false)
        }
        _ => Ok(e.clone()),
    }
}

fn at_node(c: &Context, e: &Expr, kind: Kind, method: Option<&str>) -> Result<Option<Expr>> {
    let mut hints = SHALLOW;
    match kind {
        Kind::Products => {
            match e.node() {
                Node::Mul(_) => hints.mul = method != Some("expand_multinomial"),
                Node::Pow([b, p])
                    if matches!(b.node(), Node::Add(_)) && positive_integer(p).is_some() =>
                {
                    hints.multinomial = method != Some("expand_mul");
                }
                _ => return Ok(None),
            }
            if hints.mul || hints.multinomial {
                guard_product_size(e)?;
            }
        }
        Kind::Log => {
            hints.log =
                matches!(e.node(), Node::Func(Func::Log, a) if matches!(&**a, [b] if log_base(b)));
        }
        Kind::Trig => {
            // Tan and cot addition can introduce poles where their original
            // argument was regular. Sine and cosine are entire.
            if let Node::Func(Func::Sin | Func::Cos, args) = e.node()
                && let [x] = &**args
                && matches!(x.node(), Node::Add(_) | Node::Mul(_))
            {
                guard_trig_size(c, x)?;
                hints.trig = true;
            }
        }
        Kind::Powers => match e.node() {
            Node::Pow([b, p]) => {
                hints.power_base = method != Some("expand_power_exp") && power_base(b, p);
                hints.power_exp = method != Some("expand_power_base")
                    && facts(b).zero() == Some(false)
                    && matches!(p.node(), Node::Add(_));
            }
            Node::Func(Func::Exp, a) if matches!(&**a, [p] if matches!(p.node(), Node::Add(_))) => {
                hints.power_exp = method != Some("expand_power_base");
            }
            _ => return Ok(None),
        },
        Kind::Complex => unreachable!("complex uses a whole expression decomposition"),
        Kind::Special => return expand_special(c, e, method).map(|r| (r != *e).then_some(r)),
        Kind::UncommonTrig => {
            return match e.node() {
                Node::Apply(h, args) => match h.defined_function() {
                    Some(d) if d.family() == Some(bela_core::defined_function::UNCOMMON_TRIG) => {
                        d.unfold(c, args).map(Some)
                    }
                    _ => Ok(None),
                },
                _ => Ok(None),
            };
        }
    }
    let result = c.expand_hints(e, &hints)?;
    if hints.trig {
        crate::interrupt::check()?;
    }
    Ok(
        (result != *e && (kind != Kind::Products || preserve_partial(e, &result)))
            .then_some(result),
    )
}

/// Run all selected expansion hints together until they are stable. An
/// exhausted guard reports failure rather than returning a partial expansion.
pub fn expand(e: &Expr, kinds: &[(Kind, Option<&str>)]) -> Result<Expr> {
    expansion_loop(e, kinds.iter().copied(), |c, e, kind, method| {
        if kind == Kind::Complex {
            complex(c, e)
        } else {
            c.replace_bottom_up_pure(e, &mut |e| at_node(c, e, kind, method))
        }
    })
}

// A Cartesian component only has to be real where it is defined. Absolute
// value, a squared real projection and their positive sums/products can
// vanish, so taking their logarithm or reciprocal may not have is_real=True.
// Those poles do not require another complex decomposition of the component.
fn component(e: &Expr, nonnegative: bool, fuel: &mut usize) -> bool {
    let Some(next) = fuel.checked_sub(1) else {
        return false;
    };
    *fuel = next;
    let fact = if nonnegative {
        facts(e).extended_nonnegative()
    } else {
        facts(e).extended_real()
    };
    if fact == Some(true) {
        return true;
    }
    match e.node() {
        Node::Add(a) | Node::Mul(a) => a.iter().all(|e| component(e, nonnegative, fuel)),
        Node::Func(Func::Abs, _) => true,
        Node::Func(Func::Arg | Func::Re | Func::Im, _) => !nonnegative,
        Node::Func(Func::Log, a) if !nonnegative && a.len() == 1 => component(&a[0], true, fuel),
        Node::Func(Func::Atan2 | Func::Sin | Func::Cos, a) if !nonnegative => {
            a.iter().all(|e| component(e, false, fuel))
        }
        Node::Pow([base, p]) => match p.as_number() {
            Some(Number::Integer(n)) if !nonnegative || n.is_even() => component(base, false, fuel),
            Some(Number::Integer(_) | Number::Rational(_)) => component(base, true, fuel),
            _ => false,
        },
        _ => false,
    }
}

fn cartesian(c: &Context, e: &Expr) -> bool {
    let is_i = |e: &Expr| matches!(e.node(), Node::Special(Special::ImaginaryUnit));
    let mut fuel = 256;
    c.make_add_args(e).iter().all(|t| {
        if component(t, false, &mut fuel) || is_i(t) {
            return true;
        }
        matches!(t.node(), Node::Mul(args) if args.iter().any(is_i)
            && args.iter().filter(|e| !is_i(e)).all(|e| component(e, false, &mut fuel)))
    })
}

fn complex(c: &Context, expression: &Expr) -> Result<Expr> {
    // Do not re-expand real or imaginary components introduced by a prior
    // sweep; decompose only expressions not already in Cartesian form.
    if cartesian(c, expression) {
        return Ok(expression.clone());
    }
    let (re, im) = c.as_real_imag_pub(expression)?;
    c.add([re, c.mul([c.imaginary_unit(), im])?])
}

/// The same drive loop as plain expansion, observing each pack invocation
/// only when a report was requested. `name` is its public API spelling.
pub fn expand_report(
    source: &Expr,
    methods: &[(Kind, Option<&str>, &'static str)],
) -> Result<bela_result_traces::report::Report<bela_result_traces::report::evidence::Evidence>> {
    use std::time::Instant;
    use bela_result_traces::report::{
        Decision, Recorder, Rewrite,
        traversal::{self, LocalRewrite},
    };

    let size = |e: &Expr| usize::try_from(e.context().count_ops(e).max(0)).unwrap_or(usize::MAX);
    let mut recorder = Recorder::new(source.clone(), size(source));
    let choices = methods.iter().map(|&(kind, method, _)| (kind, method));
    let mut names = methods.iter().map(|&(_, _, name)| name).cycle();
    expansion_loop(source, choices, |c, before, kind, method| {
        let name = names.next().expect("one public name per selected method");
        let rule = match kind {
            Kind::Products => "expand.products",
            Kind::Log => "expand.logs",
            Kind::Trig => "expand.trig",
            Kind::Powers => "expand.powers",
            Kind::Complex => "expand.complex",
            Kind::Special => "expand.special",
            Kind::UncommonTrig => "expand.uncommon_trig",
        };
        let start = Instant::now();
        let (after, rewrites) = if kind == Kind::Complex {
            let after = complex(c, before)?;
            let rewrites = if after == *before {
                Vec::new()
            } else {
                vec![Rewrite {
                    rule,
                    position: Box::new([]),
                    bindings: Box::new([("expression", before.clone())]),
                    before: before.clone(),
                    after: after.clone(),
                    conditions: Box::new([]),
                }]
            };
            (after, rewrites)
        } else {
            traversal::replace_bottom_up(before, |subtree| {
                Ok(
                    at_node(c, subtree, kind, method)?.map(|replacement| LocalRewrite {
                        rule,
                        replacement,
                        bindings: Box::new([("expression", subtree.clone())]),
                        conditions: Box::new([]),
                    }),
                )
            })?
        };
        let size_after = size(&after);
        let decision = if after == *before {
            Decision::Rejected { size_after }
        } else {
            Decision::Accepted {
                after: after.clone(),
                size_after,
                rewrites: rewrites.into_boxed_slice(),
                evidence: None,
            }
        };
        recorder.record(name, rule, start.elapsed(), Box::new([]), decision);
        Ok(after)
    })?;
    Ok(recorder.finish(None))
}

fn expansion_loop<'a>(
    e: &Expr,
    kinds: impl Iterator<Item = (Kind, Option<&'a str>)> + Clone,
    mut apply: impl FnMut(&Context, &Expr, Kind, Option<&str>) -> Result<Expr>,
) -> Result<Expr> {
    let c = e.context();
    if e.needs_host() {
        return Err(Error::Unsupported(
            "cannot expand a host-dependent expression in the native API".into(),
        ));
    }
    let mut current = e.clone();
    for _ in 0..64 {
        let mut next = current.clone();
        for (kind, method) in kinds.clone() {
            if let Some(method) = method
                && !kind.methods().contains(&method)
            {
                return Err(Error::InvalidArgument(format!(
                    "unknown method {method:?} for {}; valid choices: {}",
                    kind.name(),
                    kind.methods().join(", ")
                )));
            }
            next = apply(&c, &next, kind, method)?;
        }
        if next == current {
            return Ok(next);
        }
        if c.count_ops(&next) > 100_000 {
            break;
        }
        current = next;
    }
    Err(Error::Unsupported(
        "native expansion did not reach a fixed point within its work budget".into(),
    ))
}

#[cfg(test)]
mod tests;
