//! The shortest form that all simplifying functions find together.
//!
//! Every function is applied to the whole expression and to its parts, and
//! ordinary simplification to each result. The shortest forms found go
//! through the same steps again, and the equality search starts from all of
//! them. All bounds are counts of work, so the result doesn't depend on the
//! speed of the computer.
use crate::Work;
use bela_core::build::expand::Hints;
use bela_core::build::power_options::Combine;
use bela_core::hash::{ExprMap, ExprSet};
use bela_core::rewrite::Target;
use bela_core::{Compound, Context, Error, Expr, Func, Node, Result, interrupt};
use bela_result_traces::report::evidence::refutes_simplification;
use bela_simplify::prelude::*;
use bela_simplify::wider::{contained, shortest_of, with_part};

/// How many forms of the whole expression go through all steps.
const FORMS: usize = 12;
/// How many parts of each form do.
const PARTS: usize = 48;
/// Nothing is tried for a larger expression, nor kept that is this large.
const NODES: usize = 1_500;
/// Checkpoints for one step, and for everything. A step also costs one for
/// each node that it reads, and ordinary simplification this many.
const STEP: usize = 2_048;
const WORK: usize = 100_000;
const AGAIN: usize = 16;
/// The largest product of the roots in a number whose minimal polynomial is
/// computed.
const DEGREE: i64 = 24;
/// The largest exponent that a form may have if the input has no larger one.
/// The sine of `77*x` is a polynomial of degree 77 in those of `x`, and no
/// limit of work above sees how long the steps take with that.
const EXPONENT: i64 = 16;

/// `plain` (the ordinary result for `source`), or something shorter by the
/// measure in use. `again` is ordinary simplification. A `source` with sums
/// or integrals to evaluate must come evaluated, or they are a short form.
pub fn shortest(
    source: &Expr,
    plain: &Expr,
    nodes: usize,
    again: &dyn Fn(&Expr) -> Result<Expr>,
) -> Result<Expr> {
    if plain.args().is_empty() {
        return Ok(plain.clone());
    }
    if [source, plain]
        .iter()
        .any(|e| e.needs_host() || e.has_opaque() || size(e).is_none())
    {
        return Ok(plain.clone());
    }
    let mut search = Search {
        c: source.context(),
        source,
        again,
        best: plain.clone(),
        found: Vec::new(),
        seen: ExprSet::default(),
        known: ExprMap::default(),
    };
    let (result, _) = interrupt::with_work_limit(WORK, || search.run(nodes));
    match result {
        Err(error @ Error::Foreign(_)) => Err(error),
        // Out of work: what was found stays.
        _ => Ok(search.best),
    }
}

struct Form {
    value: Expr,
    measure: f64,
    done: bool,
}

struct Search<'a> {
    c: Context,
    source: &'a Expr,
    again: &'a dyn Fn(&Expr) -> Result<Expr>,
    best: Expr,
    found: Vec<Form>,
    seen: ExprSet,
    known: ExprMap<Vec<Expr>>,
}

impl Search<'_> {
    fn run(&mut self, nodes: usize) -> Result<()> {
        self.add(self.best.clone());
        // Where little was left of the input, its parts are of no more use.
        if size(self.source) <= size(&self.best).map(longer) {
            self.add(self.source.clone());
        }
        self.equalities(nodes)?;
        for _ in 0..FORMS {
            let Some(next) = self.next() else {
                break;
            };
            self.steps_from(&next)?;
        }
        let before = self.best.clone();
        self.equalities(nodes)?;
        if self.best != before {
            self.steps_from(&self.best.clone())?;
        }
        Ok(())
    }

    /// The shortest form not taken yet, the earliest of equal ones. The
    /// input comes right after the ordinary result: that one can have lost
    /// what a step needs.
    fn next(&mut self) -> Option<Expr> {
        let taken = self.found.iter().filter(|form| form.done).count();
        let form = if taken == 1 && !self.found.get(1)?.done {
            &mut self.found[1]
        } else {
            self.found
                .iter_mut()
                .filter(|form| !form.done)
                .min_by(|a, b| a.measure.total_cmp(&b.measure))?
        };
        form.done = true;
        Some(form.value.clone())
    }

    fn add(&mut self, value: Expr) {
        if !self.seen.insert(value.clone()) || size(&value).is_none() {
            return;
        }
        let measure = self.c.simplify_measure(&value);
        if shortest_of(&self.c, &[self.best.clone(), value.clone()]) == value {
            self.take(&value);
        }
        self.found.push(Form {
            value,
            measure,
            done: false,
        });
    }

    /// Makes it the result, unless it is no better or wrong after all.
    fn take(&mut self, value: &Expr) {
        if *value != self.best
            && !unevaluated(value, &self.best)
            && !refutes_simplification(self.source, value)
        {
            self.best = value.clone();
        }
    }

    fn steps_from(&mut self, form: &Expr) -> Result<()> {
        for part in parts(form) {
            for other in self.forms(&part)? {
                if part == *form {
                    self.add(other);
                } else if let Some(whole) = with_part(&self.c, form, &part, other)? {
                    self.add(whole);
                }
            }
        }
        Ok(())
    }

    /// What the functions, each alone and with ordinary simplification
    /// after it, make of `e`.
    fn forms(&mut self, e: &Expr) -> Result<Vec<Expr>> {
        if let Some(known) = self.known.get(e) {
            return Ok(known.clone());
        }
        let mut forms: Vec<Expr> = Vec::new();
        let Some(nodes) = size(e) else {
            return Ok(forms);
        };
        // A step may lengthen it, but not without limit. The time of the
        // polynomial steps grows fast with the number of functions.
        let functions = functions(e);
        let highest = highest_exponent(e).max(EXPONENT);
        let new = |form: &Expr, forms: &[Expr]| {
            form != e
                && !forms.contains(form)
                && size(form).is_some_and(|size| size <= longer(nodes))
                && self::functions(form) <= functions + 6
                && highest_exponent(form) <= highest
        };
        forms.extend(self.simplified(e)?.filter(|form| new(form, &[])));
        for step in steps(&self.c, e) {
            let Some(form) = limited(nodes, || step(&self.c, e))?.filter(|form| new(form, &forms))
            else {
                continue;
            };
            forms.push(form.clone());
            let after = self.simplified(&form)?;
            forms.extend(after.filter(|form| new(form, &forms)));
        }
        self.known.insert(e.clone(), forms.clone());
        Ok(forms)
    }

    fn simplified(&self, e: &Expr) -> Result<Option<Expr>> {
        // Some of its steps compare all terms of a sum with each other.
        let pairs: usize = bela_core::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .filter(|n| matches!(n.node(), Node::Add(_)))
            .map(|n| n.args().len().pow(2))
            .sum();
        limited(AGAIN * (size(e).unwrap_or(NODES) + pairs), || {
            (self.again)(e)
        })
    }

    /// The search over proved equalities, from the shortest forms so far.
    fn equalities(&mut self, nodes: usize) -> Result<()> {
        interrupt::check()?;
        let mut order: Vec<&Form> = self.found.iter().collect();
        order.sort_by(|a, b| a.measure.total_cmp(&b.measure));
        let seeds: Vec<Expr> = order.iter().take(32).map(|f| f.value.clone()).collect();
        let found =
            crate::search_with_packs(self.source, &self.best, &seeds, nodes, None, |_| true);
        // Of two that measure the same, the one with fewer cases.
        if shortest_of(&self.c, &[found.value.clone(), self.best.clone()]) == found.value
            && cases(&found.value) < cases(&self.best)
        {
            self.take(&found.value);
        }
        self.add(found.value);
        Ok(())
    }
}

/// None for an error that isn't the caller's.
fn limited(work: usize, f: impl FnOnce() -> Result<Expr>) -> Result<Option<Expr>> {
    interrupt::check()?;
    for _ in 0..work {
        interrupt::check_work()?;
    }
    let (value, _) = interrupt::with_work_limit(STEP, || contained(f));
    value
}

/// Whether `a` has a sum, product, integral, or derivative to evaluate and
/// `b` has none of that kind.
fn unevaluated(a: &Expr, b: &Expr) -> bool {
    let kinds = |e: &Expr| {
        bela_core::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .filter_map(|n| match n.node() {
                Node::Compound(
                    kind @ (Compound::Sum
                    | Compound::Product
                    | Compound::Integral
                    | Compound::NonElementaryIntegral
                    | Compound::Derivative
                    | Compound::Subs),
                    _,
                ) => Some(kind.without_claim()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let known = kinds(b);
    kinds(a).iter().any(|kind| !known.contains(kind))
}

/// How many times cases are distinguished in it.
fn cases(e: &Expr) -> usize {
    bela_core::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .filter(|n| matches!(n.node(), Node::Func(Func::Piecewise, _)))
        .count()
}

/// How many nodes a form may have on the way to a shorter one.
fn longer(nodes: usize) -> usize {
    2 * nodes + 40
}

/// The occurrences of nodes in `e`, unless there are too many.
fn size(e: &Expr) -> Option<usize> {
    let (size, _) = crate::tree_profile(e, &mut Work(20 * NODES))?;
    (size <= NODES).then_some(size)
}

/// The largest size of a number in an exponent, rounded down.
fn highest_exponent(e: &Expr) -> i64 {
    let highest = |exponent: &Expr| {
        let (p, q) = exponent.as_number()?.as_fraction()?;
        Some(p.to_i64()?.checked_abs()? / q.to_i64()?)
    };
    bela_core::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .filter_map(|n| match n.node() {
            Node::Pow([_, exponent]) => {
                exponent.as_number()?;
                Some(highest(exponent).unwrap_or(i64::MAX))
            }
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

/// Whether it is an exponential, trigonometric, or hyperbolic function of a
/// sum or product with a number above [`EXPONENT`].
fn large_argument(e: &Expr) -> bool {
    let Node::Func(f, args) = e.node() else {
        return false;
    };
    let large = |term: &Expr| {
        let coefficient = match term.node() {
            Node::Mul(factors) => factors[0].as_number(),
            _ => term.as_number(),
        };
        coefficient
            .and_then(|n| n.as_fraction())
            .is_some_and(|(p, _)| {
                p.to_i64()
                    .is_none_or(|p| p.unsigned_abs() > EXPONENT as u64)
            })
    };
    let periodic = [
        Func::Exp,
        Func::Sin,
        Func::Cos,
        Func::Tan,
        Func::Cot,
        Func::Sec,
        Func::Csc,
        Func::Sinh,
        Func::Cosh,
        Func::Tanh,
        Func::Coth,
        Func::Sech,
        Func::Csch,
    ];
    periodic.contains(f)
        && match args[0].node() {
            Node::Add(terms) => terms.iter().any(large),
            _ => large(&args[0]),
        }
}

/// How many different functions are in it.
fn functions(e: &Expr) -> usize {
    bela_core::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .filter(|n| matches!(n.node(), Node::Func(..)))
        .count()
}

/// `e` and the scalar parts in it, outer ones first. Objects such as points
/// and transfer functions keep their own forms.
fn parts(e: &Expr) -> Vec<Expr> {
    let (mut all, mut seen) = (vec![e.clone()], ExprSet::default());
    let mut next = 0;
    while let Some(part) = all.get(next).cloned() {
        next += 1;
        if matches!(part.node(), Node::Compound(Compound::Ext(_), _)) {
            continue;
        }
        for arg in part.args() {
            if !arg.args().is_empty() && seen.insert(arg.clone()) {
                all.push(arg.clone());
            }
        }
    }
    all.retain(|part| part == e || scalar(part));
    all.truncate(PARTS);
    all
}

fn scalar(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..)
    )
}

type Apply = Box<dyn Fn(&Context, &Expr) -> Result<Expr>>;

/// The functions that can change `e`. Each holds for all values of the
/// symbols: none is used with `force`.
fn steps(c: &Context, e: &Expr) -> Vec<Apply> {
    let mut steps: Vec<Apply> = Vec::new();
    if !scalar(e) {
        return steps;
    }
    let mut step = |f: fn(&Context, &Expr) -> Result<Expr>| steps.push(Box::new(f));
    let nodes = bela_core::traverse::post_order(std::slice::from_ref(e));
    let has = |heads: &[Func]| {
        nodes
            .iter()
            .any(|n| matches!(n.node(), Node::Func(f, _) if heads.contains(f)))
    };
    step(|c, e| Ok(c.powsimp(e, true, Combine::All, false)));
    step(|c, e| c.expand(e));
    if !bela_core::assume::commutes(e) {
        step(bela_core::ext::simplify::factor_nc);
        return steps;
    }
    // `exp(100)` and `sin(100*x)` are polynomials of degree 100 for the steps
    // that write functions in terms of others.
    let small = !nodes.iter().any(large_argument);
    let exact = nodes
        .iter()
        .all(|n| n.as_number().is_none_or(|n| n.is_exact()));
    if exact {
        if small {
            step(|c, e| c.factor(e, &[]));
        }
        step(|c, e| c.cancel(e, &[]));
        step(|c, e| Ok(c.together_(e)));
        step(|c, e| c.ratsimp(e));
        step(|c, e| c.radsimp(e, true, 4));
        step(|c, e| c.sqrtdenest(e, 3));
        if e.is_constant() {
            step(quadratic);
        }
    }
    step(|c, e| c.factor_terms_pub(e));
    step(|c, e| c.separatevars(e, false));
    step(|c, e| Ok(c.expand_mul_(e)));
    step(|c, e| c.powdenest_opts(e, false, false));
    step(|c, e| {
        c.expand_hints(
            e,
            &Hints {
                mul: false,
                multinomial: false,
                log: false,
                ..Hints::default()
            },
        )
    });
    if has(&[Func::Log]) {
        step(|c, e| Ok(c.logcombine(e, false)));
        step(|c, e| c.expand_log_full(e, true, false, false));
        step(|c, e| c.expand_log_full(e, true, false, true));
    }
    let circular = small
        && has(&[
            Func::Sin,
            Func::Cos,
            Func::Tan,
            Func::Cot,
            Func::Sec,
            Func::Csc,
        ]);
    let hyperbolic = small
        && has(&[
            Func::Sinh,
            Func::Cosh,
            Func::Tanh,
            Func::Coth,
            Func::Sech,
            Func::Csch,
        ]);
    if circular || hyperbolic {
        step(|c, e| c.trigsimp(e, "matching", false));
        step(|c, e| c.trigsimp(e, "fu", false));
        step(|c, e| {
            c.expand_hints(
                e,
                &Hints {
                    trig: true,
                    ..Hints::default()
                },
            )
        });
        step(|c, e| c.rewrite(e, Target::Exp));
        step(|c, e| c.rewrite(e, Target::Tan));
    }
    if circular {
        step(|c, e| c.rewrite(e, Target::Sincos));
    }
    let exponential = small && has(&[Func::Exp]);
    if exponential || circular || hyperbolic {
        step(|c, e| c.exptrigsimp(e));
    }
    if exponential {
        step(|c, e| c.rewrite(e, Target::Cos));
    }
    let factorials = has(&[
        Func::Gamma,
        Func::Factorial,
        Func::Binomial,
        Func::RisingFactorial,
        Func::FallingFactorial,
        Func::Beta,
    ]);
    if factorials {
        step(|c, e| c.gammasimp(e));
        step(|c, e| c.combsimp(e));
    }
    if factorials || has(&[Func::Polygamma, Func::Zeta, Func::Polylog]) {
        step(|c, e| c.expand_func(e, true));
    }
    if has(&[Func::Besselj, Func::Bessely, Func::Besseli, Func::Besselk]) {
        step(|c, e| c.besselsimp(e));
    }
    if has(&[Func::Hyper, Func::Meijerg]) {
        step(|c, e| c.hyperexpand(e));
    }
    if has(&[Func::KroneckerDelta]) {
        step(|c, e| c.kroneckersimp(e));
    }
    if has(&[Func::Piecewise]) {
        step(|c, e| c.piecewise_fold(e, None));
    }
    let rational = exact && !nodes.iter().any(irrational);
    if matches!(e.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_)) {
        for x in c.free_symbols_sorted(e).into_iter().take(6) {
            let y = x.clone();
            steps.push(Box::new(move |c, e| {
                c.rcollect_vars(e, std::slice::from_ref(&y))
            }));
            if rational {
                steps.push(Box::new(move |c, e| {
                    bela_core::ext::polys::polys().apart(c, e, Some(&x), false)
                }));
            }
        }
    }
    steps
}

/// A root of a number. Coefficients that contain it need a number field.
fn irrational(e: &Expr) -> bool {
    matches!(e.node(), Node::Pow([base, _]) if base.is_constant()) && root(e) > 1
}

/// The root that a power with a rational exponent takes, or 1.
fn root(e: &Expr) -> i64 {
    match e.node() {
        Node::Pow([_, exponent]) => exponent
            .as_number()
            .and_then(|n| n.as_fraction())
            .map_or(1, |(_, q)| q.to_i64().unwrap_or(i64::MAX)),
        _ => 1,
    }
}

/// A number whose minimal polynomial has degree 1 or 2, written with at
/// most one square root. The root that it is, is proved.
fn quadratic(c: &Context, e: &Expr) -> Result<Expr> {
    // Its degree is at most this.
    let degree = bela_core::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .fold(1, |all: i64, n| all.saturating_mul(root(n)));
    if !(2..=DEGREE).contains(&degree) {
        return Ok(e.clone());
    }
    let polys = bela_core::ext::polys::polys();
    let (polynomial, x) = polys.minimal_polynomial(c, e)?;
    let coefficients = polys.all_coeffs(c, &polynomial, std::slice::from_ref(&x))?;
    let candidates = match &coefficients[..] {
        [a, b] => vec![c.neg(&c.div(b, a)?)?],
        [a, b, d] => {
            let four = c.mul([c.integer(4), a.clone(), d.clone()])?;
            let root = c.sqrt(&c.sub(&c.pow(b, &c.integer(2))?, &four)?)?;
            let below = c.mul([c.integer(2), a.clone()])?;
            let mut both = Vec::new();
            for root in [root.clone(), c.neg(&root)?] {
                both.push(c.div(&c.sub(&root, b)?, &below)?);
            }
            both
        }
        _ => Vec::new(),
    };
    let equal = candidates.into_iter().find(|value| {
        c.sub(e, value).is_ok_and(|difference| {
            bela_core::ext::certified_sign::algebraic_zero(&difference) == Ok(Some(true))
        })
    });
    Ok(equal.unwrap_or_else(|| e.clone()))
}
