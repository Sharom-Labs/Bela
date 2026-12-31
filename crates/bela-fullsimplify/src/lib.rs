//! Native finite-real equality saturation. No dialect or adapter dependencies.
pub mod effort;
pub mod packs;
mod rules;
mod transcendental;
mod verify;

use bela_core::{Compound, Expr, Func, Node};
use egg::{CostFunction, EGraph, Extractor, Id, Language, SymbolLang};
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub nodes: usize,
    /// Emergency watchdog, distinct from the deterministic search bounds.
    pub timeout: Duration,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            nodes: 20_000,
            timeout: Duration::from_secs(30),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stop {
    Saturated,
    Budget,
    Timeout,
    Counterexample,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Evidence {
    Unchanged,
    CertifiedAtPoints(u8),
    NumericInconclusive,
}
#[derive(Debug)]
pub struct Outcome {
    pub value: Expr,
    pub stop: Stop,
    pub evidence: Evidence,
    /// Replay-admitted rule IDs, not a serialized selected proof.
    pub admitted_rules: Vec<&'static str>,
}

/// Count work even when the same node is visited on many different edges or
/// a large opaque leaf is profiled without adding nodes to the graph.
struct Work(usize);

impl Work {
    fn charge(&mut self, units: usize) -> Option<()> {
        let remaining = self.0.checked_sub(units);
        self.0 = remaining.unwrap_or(0);
        remaining.map(|_| ())
    }
}

struct Graph {
    graph: EGraph<SymbolLang, ()>,
    ids: HashMap<Expr, Id>,
    reverse: HashMap<egg::Symbol, Expr>,
    parents: HashMap<Expr, Vec<Expr>>,
    leaf_sizes: HashMap<egg::Symbol, usize>,
}

fn structural(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Add(_)
            | Node::Mul(_)
            | Node::Pow(_)
            | Node::Func(
                Func::Piecewise
                    | Func::Min
                    | Func::Max
                    | Func::Abs
                    | Func::Sin
                    | Func::Cos
                    | Func::Exp
                    | Func::Log
                    | Func::Sinh
                    | Func::Cosh
                    | Func::Tanh,
                _
            )
            | Node::Compound(
                Compound::ExprCondPair
                    | Compound::StrictLessThan
                    | Compound::LessThan
                    | Compound::StrictGreaterThan
                    | Compound::GreaterThan,
                _
            )
    )
}

impl Graph {
    fn insert(&mut self, e: &Expr, depth: usize, limit: usize, work: &mut Work) -> Option<Id> {
        work.charge(1)?;
        if let Some(id) = self.ids.get(e) {
            return Some(*id);
        }
        if depth >= 48 || self.graph.total_size() >= limit || self.ids.len() >= limit {
            return None;
        }
        // Head tokens are keyed by variants, never by expression strings or user names.
        let (key, children) = if structural(e) {
            let key = match e.node() {
                Node::Add(_) => "add".into(),
                Node::Mul(_) => "mul".into(),
                Node::Pow(_)
                    if bela_assumptions_checked::rewrite_guards::rational(&e.args()[1])
                        == Some((1, 2)) =>
                {
                    "sqrt".into()
                }
                Node::Pow(_)
                    if bela_assumptions_checked::rewrite_guards::rational(&e.args()[1])
                        .is_some_and(|(n, _)| n < 0) =>
                {
                    "division".into()
                }
                Node::Pow(_) => "pow".into(),
                Node::Func(f, _) => f.name().to_owned(),
                Node::Compound(k, _) => k.name().to_owned(),
                _ => unreachable!(),
            };
            work.charge(e.args().len())?;
            let children = e
                .args()
                .iter()
                .map(|a| self.insert(a, depth + 1, limit, work))
                .collect::<Option<Vec<_>>>()?;
            (key, children)
        } else {
            (format!("atom{}", self.ids.len()), Vec::new())
        };
        if self.graph.total_size() >= limit {
            return None;
        }
        let op = egg::Symbol::from(key);
        if children.is_empty() && !self.leaf_sizes.contains_key(&op) {
            self.leaf_sizes.insert(op, tree_profile(e, work)?.0);
        }
        self.reverse.entry(op).or_insert_with(|| e.clone());
        let id = self.graph.add(SymbolLang::new(op, children));
        self.ids.insert(e.clone(), id);
        if structural(e) {
            for child in e.args() {
                self.parents
                    .entry(child.clone())
                    .or_default()
                    .push(e.clone());
            }
        }
        Some(id)
    }
}

// The public cost ceiling is tree occurrences, including opaque arguments.
// Memoization keeps DAGs cheap while the addition counts repeated occurrences.
// Keep the dialect's logarithm evaluation count as a second ceiling: a
// smaller tree can still be a worse form if it duplicates positive-base logs.
fn tree_profile(root: &Expr, work: &mut Work) -> Option<(usize, usize)> {
    let mut sizes = HashMap::<Expr, (usize, usize)>::new();
    let mut pending = vec![(root.clone(), false)];
    let mut remaining = 20_000usize;
    while let Some((e, ready)) = pending.pop() {
        remaining = remaining.checked_sub(1)?;
        work.charge(1)?;
        if sizes.contains_key(&e) {
            continue;
        }
        if e.args().len() > remaining {
            return None;
        }
        work.charge(e.args().len())?;
        if ready {
            let logs = usize::from(matches!(e.node(), Node::Func(Func::Log, _)));
            let counts = e.args().iter().fold((1usize, logs), |(n, l), a| {
                let (child_size, child_logs) = sizes[a];
                (n.saturating_add(child_size), l.saturating_add(child_logs))
            });
            sizes.insert(e, counts);
        } else {
            pending.push((e.clone(), true));
            pending.extend(e.args().iter().cloned().map(|a| (a, false)));
        }
    }
    Some(sizes[root])
}

struct Cost<'a>(&'a HashMap<egg::Symbol, usize>);
impl CostFunction<SymbolLang> for Cost<'_> {
    type Cost = (usize, usize, usize);
    fn cost<C: FnMut(Id) -> Self::Cost>(&mut self, n: &SymbolLang, mut child: C) -> Self::Cost {
        let leaf = if n.children.is_empty() {
            self.0[&n.op]
        } else {
            1
        };
        let (mut weight, mut size, mut roots) = (leaf, leaf, 0usize);
        n.for_each(|id| {
            let (w, s, r) = child(id);
            weight = weight.saturating_add(w);
            size = size.saturating_add(s);
            roots += usize::from(r > 0);
        });
        if n.op.as_str() == "sqrt" {
            weight = weight.saturating_add(3 * usize::from(roots > 0));
            roots = 1;
        }
        if n.op.as_str() == "Piecewise" {
            weight = weight.saturating_add(4 * n.children.len().saturating_sub(1));
        }
        if n.op.as_str() == "division" {
            weight = weight.saturating_add(2);
        }
        if matches!(n.op.as_str(), "sin" | "cos") {
            weight = weight.saturating_add(2);
        }
        (weight, size, roots)
    }
}

struct Size<'a>(&'a HashMap<egg::Symbol, usize>);
impl CostFunction<SymbolLang> for Size<'_> {
    type Cost = usize;
    fn cost<C: FnMut(Id) -> usize>(&mut self, n: &SymbolLang, mut child: C) -> usize {
        if n.children.is_empty() {
            return self.0[&n.op];
        }
        n.children
            .iter()
            .fold(1usize, |size, id| size.saturating_add(child(*id)))
    }
}

pub fn full_simplify(source: &Expr, options: Options) -> Outcome {
    full_simplify_seeded(source, source, &[], options, Instant::now())
}

/// `baseline` is the existing dialect result, not an unchecked equality edge.
/// Intermediate proposals may participate in search but cannot supply a result
/// unless checked rewrites connect them to a trusted root. An expired watchdog
/// reports `Stop::Timeout`, not a successful simplification.
pub fn full_simplify_seeded(
    source: &Expr,
    baseline: &Expr,
    intermediates: &[Expr],
    options: Options,
    start: Instant,
) -> Outcome {
    let deadline = start + options.timeout.min(Duration::from_secs(120));
    search_with_packs(
        source,
        baseline,
        intermediates,
        options.nodes,
        Some(deadline),
        |_| true,
    )
}

fn search_with_packs(
    source: &Expr,
    baseline: &Expr,
    intermediates: &[Expr],
    nodes: usize,
    deadline: Option<Instant>,
    admits: impl Fn(&str) -> bool,
) -> Outcome {
    let outcome = untimed_egg(|| search(source, baseline, intermediates, nodes, deadline, admits));
    // Some operations (including egg rebuild and extraction) are not
    // preemptible. Never publish a partially completed search as a success.
    if bela_core::interrupt::deadline_passed(deadline) {
        unchanged(baseline, Stop::Timeout)
    } else {
        outcome
    }
}

fn unchanged(baseline: &Expr, stop: Stop) -> Outcome {
    Outcome {
        value: baseline.clone(),
        stop,
        evidence: Evidence::Unchanged,
        admitted_rules: vec![],
    }
}

/// Run `f` with egg's internal timer replaced by a frozen mock clock.
///
/// egg reads `quanta::Instant` only to log how long a rebuild took. The
/// first read in a process calibrates quanta's global clock against the OS
/// clock on aarch64 and on x86_64 with an invariant TSC, spinning for up to
/// 200 ms of wall time. Avoid paying for calibration solely to log a rebuild.
fn untimed_egg<T>(f: impl FnOnce() -> T) -> T {
    thread_local! {
        static CLOCK: quanta::Clock = quanta::Clock::mock().0;
    }
    CLOCK.with(|clock| quanta::with_clock(clock, f))
}

fn search(
    source: &Expr,
    baseline: &Expr,
    intermediates: &[Expr],
    nodes: usize,
    deadline: Option<Instant>,
    admits: impl Fn(&str) -> bool,
) -> Outcome {
    let limit = nodes.min(20_000);
    let fallback = |stop| unchanged(baseline, stop);
    if bela_core::interrupt::deadline_passed(deadline) {
        return fallback(Stop::Timeout);
    }
    let mut visits = Work(200_000);
    let mut g = Graph {
        graph: EGraph::default(),
        ids: HashMap::new(),
        reverse: HashMap::new(),
        parents: HashMap::new(),
        leaf_sizes: HashMap::new(),
    };
    let Some(root) = g.insert(source, 0, limit, &mut visits) else {
        return fallback(Stop::Budget);
    };
    let Some(base_root) = g.insert(baseline, 0, limit, &mut visits) else {
        return fallback(Stop::Budget);
    };
    let ctx = source.context();
    let mut work = Vec::new();
    for seed in intermediates.iter().take(32) {
        if bela_core::interrupt::deadline_passed(deadline) {
            return fallback(Stop::Timeout);
        }
        if g.insert(seed, 0, limit, &mut visits).is_none() {
            break;
        }
        work.push(seed.clone());
    }
    work.extend([baseline.clone(), source.clone()]);
    let mut seen = std::collections::HashSet::new();
    let mut admitted_rules = vec![];
    let mut stop = Stop::Saturated;
    'search: while let Some(e) = work.pop() {
        if bela_core::interrupt::deadline_passed(deadline) {
            return fallback(Stop::Timeout);
        }
        if visits.charge(1).is_none() || seen.len() >= 2000 || admitted_rules.len() >= 512 {
            stop = Stop::Budget;
            break;
        }
        if !seen.insert(e.clone()) {
            continue;
        }
        if structural(&e) {
            if visits.charge(e.args().len()).is_none() {
                stop = Stop::Budget;
                break;
            }
            work.extend(e.args().iter().rev().cloned());
        }
        for edge in [
            rules::candidate(&ctx, &e),
            transcendental::candidate(&ctx, &e),
        ]
        .into_iter()
        .flatten()
        {
            if !admits(edge.rule) || !edge.replay(&ctx, &e) {
                continue;
            }
            let Some(rhs) = g.insert(&edge.value, 0, limit, &mut visits) else {
                stop = Stop::Budget;
                break 'search;
            };
            g.graph.union(g.ids[&e], rhs);
            // Rescan concrete parent alternatives to expose multi-step identities,
            // not just equivalent e-nodes for extraction. Retain exact parent
            // head and port order here; its equivalence is just congruence.
            if edge.value != e {
                let parents = g.parents.get(&e).map_or(&[][..], Vec::as_slice);
                if visits.charge(parents.len()).is_none() {
                    stop = Stop::Budget;
                    break 'search;
                }
                for parent in parents.to_vec() {
                    if visits.charge(parent.args().len()).is_none() {
                        stop = Stop::Budget;
                        break 'search;
                    }
                    let args: Vec<_> = parent
                        .args()
                        .iter()
                        .map(|a| {
                            if *a == e {
                                edge.value.clone()
                            } else {
                                a.clone()
                            }
                        })
                        .collect();
                    let alternative = ctx.intern(match parent.node() {
                        Node::Add(_) => Node::Add(args.into()),
                        Node::Mul(_) => Node::Mul(args.into()),
                        Node::Pow(_) => Node::Pow([args[0].clone(), args[1].clone()]),
                        Node::Func(f, _) => Node::Func(*f, args.into()),
                        Node::Compound(k, _) => Node::Compound(*k, args.into()),
                        _ => unreachable!("only structural nodes are registered as parents"),
                    });
                    let Some(id) = g.insert(&alternative, 0, limit, &mut visits) else {
                        stop = Stop::Budget;
                        break 'search;
                    };
                    // The rewritten parent can have a different Pow cost tag.
                    // Congruence still follows from the same head/port witness.
                    g.graph.union(g.ids[&parent], id);
                    work.push(alternative);
                }
            }
            work.push(edge.value);
            admitted_rules.push(edge.rule);
        }
    }
    if admitted_rules.is_empty() {
        return fallback(stop);
    }
    g.graph.rebuild();
    if bela_core::interrupt::deadline_passed(deadline) {
        return fallback(Stop::Timeout);
    }
    let weighted = Extractor::new(&g.graph, Cost(&g.leaf_sizes));
    let sized = Extractor::new(&g.graph, Size(&g.leaf_sizes));
    let Some((base_size, base_logs)) = tree_profile(baseline, &mut Work(60_000)) else {
        return fallback(Stop::Budget);
    };
    let mut best = (base_size, baseline.clone(), Evidence::Unchanged);
    for (anchor, id) in [(baseline, base_root), (source, root)] {
        let (_, min_size) = sized.find_best(id);
        let (_, min_weight) = weighted.find_best(id);
        for term in [min_weight, min_size] {
            let mut values: Vec<Expr> = vec![];
            for n in term.as_ref() {
                if bela_core::interrupt::deadline_passed(deadline) {
                    return fallback(Stop::Timeout);
                }
                let args = n
                    .children
                    .iter()
                    .map(|id| values[usize::from(*id)].clone())
                    .collect();
                let original = &g.reverse[&n.op];
                values.push(if n.children.is_empty() {
                    original.clone()
                } else {
                    ctx.rebuild_raw(original.node(), args)
                });
            }
            let Some(value) = values.pop() else { continue };
            let Some((size, logs)) = tree_profile(&value, &mut Work(60_000)) else {
                continue;
            };
            if bela_core::interrupt::deadline_passed(deadline) {
                return fallback(Stop::Timeout);
            }
            if logs > base_logs
                || value == best.1
                || size > best.0
                || (size == best.0 && (best.1 != *source || baseline != source || value == *anchor))
            {
                continue;
            }
            let evidence = if value == *anchor {
                Evidence::Unchanged
            } else {
                match verify::check(&ctx, source, &value, deadline) {
                    Ok(evidence) => evidence,
                    Err(Stop::Timeout) => return fallback(Stop::Timeout),
                    Err(_) => continue,
                }
            };
            best = (size, value, evidence);
        }
    }
    Outcome {
        value: best.1,
        stop,
        evidence: best.2,
        admitted_rules,
    }
}

#[cfg(test)]
mod tests;
