//! Element-wise operations over a matrix's entries on the pool (phase 1 of
//! `docs/design/parallelism.md`).
//!
//! Each entry point prepares a [`Plan`] on the calling thread: it reads
//! the operation's arguments with the host, checks that every entry's
//! computation is the engine's alone (no user class or function, no class
//! overriding the method, no branch of the operation that calls the
//! host), and returns `None` otherwise. The plan then runs one engine call
//! per distinct entry through [`bela_core::par::try_map`]. The caller
//! keeps its serial loop and looks the images up; when anything fails,
//! the loop runs as before (and raises the serial error).
use bela_core::build_simplify::SimplifyOpts;
use bela_core::hash::ExprMap;
use bela_core::{Chop, Compound, Context, EvalfOptions, Expr, Hints, Node};

use super::refs;
use bela_native_base::context::{Ctx, Items};
use bela_native_base::error::Result;
use bela_native_base::op::Op;
use bela_native_base::value::Value;

/// One engine operation per entry.
enum Plan {
    Simplify(SimplifyOpts),
    Expand(Option<Hints>),
    Xreplace(ExprMap<Expr>),
    Subs(Vec<(Expr, Expr)>, bool),
    Evalf(i64, EvalfOptions),
    Trigsimp,
}

const BATCH_MIN_ITEMS: usize = 16;
const EXPENSIVE_MIN_NODES: usize = 4_000;

impl Plan {
    /// Distinct-entry and tree-cost floors. Numeric evaluation with substitutions
    /// at high precision costs more per node than an ordinary symbolic walk.
    fn thresholds(&self) -> (usize, usize) {
        match self {
            Plan::Evalf(_, o) if o.subs.is_some() => (BATCH_MIN_ITEMS, EXPENSIVE_MIN_NODES),
            Plan::Simplify(_) | Plan::Trigsimp => (2, 0),
            _ => (2, bela_core::par::CHEAP_MIN_NODES),
        }
    }

    fn run(&self, c: &Context, e: &Expr) -> Option<Expr> {
        match self {
            Plan::Simplify(o) => c.simplify(e, *o).ok(),
            Plan::Expand(None) => c.expand(e).ok(),
            Plan::Expand(Some(h)) => c.expand_hints(e, h).ok(),
            Plan::Xreplace(map) => match map.get(e) {
                Some(v) => Some(v.clone()),
                None => bela_core::subs::xreplace_user(std::slice::from_ref(e), map)
                    .ok()
                    .and_then(|r| r.into_iter().next()),
            },
            Plan::Subs(pairs, hack2) => {
                let mut rv = e.clone();
                for (old, new) in pairs {
                    rv = if *hack2 {
                        c.subs_hack2(&rv, old, new).ok()?
                    } else {
                        c.subs(&rv, old, new).ok()?
                    };
                }
                Some(rv)
            }
            Plan::Evalf(n, o) => c.evalf(e, *n, o).ok(),
            Plan::Trigsimp => c.trigsimp(e, "matching", false).ok(),
        }
    }
}

/// The distinct values of `data`, in first-seen order.
fn distinct(data: &[Expr]) -> Vec<Expr> {
    let mut seen = bela_core::hash::ExprSet::default();
    data.iter()
        .filter(|e| seen.insert((*e).clone()))
        .cloned()
        .collect()
}

/// Run `plan` over the distinct entries of `data` on the pool, when every
/// entry passes `eligible` (asked on the calling thread) and there is
/// enough work; the images by entry, or None for the serial loop.
fn run(
    ctx: &Ctx<'_>,
    data: &[Expr],
    plan: Plan,
    eligible: impl Fn(&Expr) -> bool,
) -> Result<Option<ExprMap<Expr>>> {
    let (min_items, min_nodes) = plan.thresholds();
    run_sized(
        ctx,
        data,
        min_items,
        min_nodes,
        matches!(plan, Plan::Expand(_) | Plan::Evalf(..)),
        |c, e| plan.run(c, e),
        eligible,
    )
}

/// prep-N12: generic scheduling/host-safety; the owner supplies the typed job.
pub fn run_with(
    ctx: &Ctx<'_>,
    data: &[Expr],
    heavy: bool,
    job: impl Fn(&Context, &Expr) -> Option<Expr> + Sync,
    eligible: impl Fn(&Expr) -> bool,
) -> Result<Option<ExprMap<Expr>>> {
    run_sized(
        ctx,
        data,
        2,
        if heavy {
            0
        } else {
            bela_core::par::CHEAP_MIN_NODES
        },
        false,
        job,
        eligible,
    )
}

fn run_sized(
    ctx: &Ctx<'_>,
    data: &[Expr],
    min_items: usize,
    min_nodes: usize,
    wide_cost: bool,
    job: impl Fn(&Context, &Expr) -> Option<Expr> + Sync,
    eligible: impl Fn(&Expr) -> bool,
) -> Result<Option<ExprMap<Expr>>> {
    // In particular, do not allocate the deduplication set at one thread.
    if data.len() < min_items || !bela_core::par::may_run(data.len()) {
        return Ok(None);
    }
    let items = distinct(data);
    if items.len() < min_items || !bela_core::par::may_run(items.len()) {
        return Ok(None);
    }
    // Wide batches amortize setup; retain the existing floor for narrow work.
    let min_nodes = if wide_cost && items.len() >= BATCH_MIN_ITEMS {
        min_nodes.min(EXPENSIVE_MIN_NODES)
    } else {
        min_nodes
    };
    if min_nodes > 0 && !bela_core::par::size_at_least(&items, min_nodes) {
        return Ok(None);
    }
    if !items.iter().all(|e| !e.needs_host() && eligible(e)) {
        return Ok(None);
    }
    bela_native_base::par::prepare_workers();
    let c = ctx.core;
    let images = bela_core::par::try_map(&items, || false, |e| job(c, e))?;
    Ok(images.map(|images| items.into_iter().zip(images).collect()))
}

/// Whether `e` is a matrix, array, tuple or host object (an entry whose
/// method SymPy dispatches elsewhere).
pub fn container(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Opaque(..)
            | Node::Compound(
                Compound::Tuple
                    | Compound::Ext(bela_core::ext::ExtHead {
                        family: bela_core::ext::families::CONTROL,
                        ..
                    }),
                _
            )
    ) || bela_matrices::is_matrix(e)
        || bela_matrices::expressions::is_explicit(e)
}

/// Whether `e`'s class keeps the operation `name` (no host override).
fn keeps(ctx: &Ctx<'_>, e: &Expr, name: &str) -> bool {
    !ctx.host.overrides(&Value::Expr(e.clone()), name)
}

/// A plain boolean option value.
fn boolean(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        _ => None,
    }
}

/// `MatrixBase.<method>` as `self.applyfunc(lambda x: x.<op>(*args,
/// **kwargs))`: the images of the entries of `data`, computed on the pool,
/// for `simplify`, `expand`, `diff` by scalars, `xreplace` and `evalf`.
pub fn each_images(
    ctx: &Ctx<'_>,
    data: &[Expr],
    op: &'static Op,
    args: &[Value],
    kwargs: &[(&str, Value)],
) -> Result<Option<ExprMap<Expr>>> {
    if !bela_core::par::may_run(data.len()) {
        return Ok(None);
    }
    let name = op.short_name();
    if std::ptr::eq(op, original("Basic.simplify")) {
        let Some(opts) = simplify_kwargs(ctx, data, kwargs)? else {
            return Ok(None);
        };
        // A Symbol's `simplify` is `Boolean.simplify`, which is
        // `simplify(self, **kwargs)`: the operation itself (a user
        // subclass needs the host and stays serial).
        return run(ctx, data, Plan::Simplify(opts), |e| {
            matches!(e.node(), Node::Symbol(_)) || keeps(ctx, e, name)
        });
    }
    if std::ptr::eq(op, original("Expr.expand")) {
        let Some(plan) = expand_plan(args, kwargs) else {
            return Ok(None);
        };
        return run(ctx, data, plan, |e| !container(e) && keeps(ctx, e, name));
    }
    // prep-N12: operation-owned planning, indexed by the real descriptor.
    if let Some(planner) = bela_native_base::registry::entry_planner(op) {
        return (planner.run)(ctx, data, args, kwargs);
    }
    if std::ptr::eq(op, original("Basic.xreplace")) {
        let [rule] = args else { return Ok(None) };
        let Some(Items::Mapping(kv)) = ctx.items(rule)? else {
            return Ok(None);
        };
        let mut map = ExprMap::default();
        for (k, v) in kv {
            let (Value::Expr(k), Value::Expr(v)) = (k, v) else {
                return Ok(None);
            };
            if k.needs_host() || v.needs_host() {
                return Ok(None);
            }
            map.insert(k, v);
        }
        if map.is_empty() {
            return Ok(None);
        }
        return run(ctx, data, Plan::Xreplace(map), |e| keeps(ctx, e, name));
    }
    if std::ptr::eq(op, original("EvalfMixin.evalf")) {
        if data.len() < BATCH_MIN_ITEMS && kwargs.iter().any(|(k, v)| *k == "subs" && !v.is_none())
        {
            return Ok(None);
        }
        let Some(plan) = evalf_plan(ctx, args, kwargs) else {
            return Ok(None);
        };
        return run(ctx, data, plan, |e| !container(e) && keeps(ctx, e, name));
    }
    Ok(None)
}

/// `simplify(entry, **kwargs)` options, when they are plain values.
fn simplify_kwargs(
    ctx: &Ctx<'_>,
    data: &[Expr],
    kwargs: &[(&str, Value)],
) -> Result<Option<SimplifyOpts>> {
    let mut ratio = Value::Float(1.7);
    let mut rational = Value::Bool(false);
    let mut inverse = Value::Bool(false);
    let mut doit = Value::Bool(true);
    for (k, v) in kwargs {
        match *k {
            "ratio" => ratio = v.clone(),
            "rational" => rational = v.clone(),
            "inverse" => inverse = v.clone(),
            "doit" => doit = v.clone(),
            _ => return Ok(None),
        }
    }
    super::simplify_plan(ctx, data, &ratio, &rational, &inverse, &doit)
}

/// `expand(entry, deep, modulus, power_base, ..., **hints)` with plain
/// flags, no modulus and only the engine's optional hints.
fn expand_plan(args: &[Value], kwargs: &[(&str, Value)]) -> Option<Plan> {
    let [deep, modulus, flags @ ..] = args else {
        return None;
    };
    if !modulus.is_none() || flags.len() != 6 {
        return None;
    }
    let deep = boolean(deep)?;
    let f: Vec<bool> = flags.iter().map(boolean).collect::<Option<_>>()?;
    let mut h = Hints {
        deep,
        power_base: f[0],
        power_exp: f[1],
        mul: f[2],
        log: f[3],
        multinomial: f[4],
        basic: f[5],
        complex: false,
        trig: false,
        force: false,
        factor: false,
    };
    for (k, v) in kwargs {
        let b = boolean(v)?;
        match *k {
            "complex" => h.complex = b,
            "trig" => h.trig = b,
            "force" => h.force = b,
            "factor" => h.factor = b,
            _ => return None,
        }
    }
    let standard = h.deep && h.power_base && h.power_exp && h.mul && h.log && h.multinomial;
    if standard && h.basic && !h.complex && !h.trig && !h.force && !h.factor {
        Some(Plan::Expand(None))
    } else {
        Some(Plan::Expand(Some(h)))
    }
}

/// `evalf(entry, n, subs=None, maxn, chop, strict, quad=None, verbose)`
/// with plain values (`n == 1` rounds through the host: serial).
fn evalf_plan(ctx: &Ctx<'_>, args: &[Value], kwargs: &[(&str, Value)]) -> Option<Plan> {
    let [n] = args else { return None };
    let n = match n {
        Value::Int(i) => i.to_i64()?,
        Value::None => 15,
        _ => return None,
    };
    if n == 1 {
        return None;
    }
    let mut o = EvalfOptions::default();
    for (k, v) in kwargs {
        match (*k, v) {
            ("subs" | "quad", Value::None) => {}
            ("subs", v) => {
                // Never probe arbitrary mappings or consume iterators. Type identity,
                // not the name "dict", excludes subclasses with observable hooks.
                if !matches!(v, Value::Dict(_))
                    && !ctx.host.builtin_type_is(v, "dict", true).ok()?
                {
                    return None;
                }
                let Some(Items::Mapping(kv)) = ctx.items(v).ok()? else {
                    return None;
                };
                let native = |v: &Value| {
                    // Other primitives (including float/bool) pass through the
                    // host's sympify converter registry in the serial operation.
                    // Do not hoist those potentially observable conversions.
                    if !matches!(v, Value::Expr(_) | Value::Int(_)) {
                        return None;
                    }
                    let e = ctx.convert(v).ok()?;
                    (!e.needs_host()).then_some(e)
                };
                o.subs = Some(
                    kv.iter()
                        .map(|(k, v)| Some((native(k)?, native(v)?)))
                        .collect::<Option<Vec<_>>>()?,
                );
            }
            ("maxn", Value::Int(i)) => o.maxn = i.to_i64()?,
            ("chop", Value::Bool(b)) => o.chop = if *b { Chop::On } else { Chop::Off },
            ("chop", Value::None) => o.chop = Chop::Off,
            ("strict", Value::Bool(b)) => o.strict = *b,
            ("verbose", Value::Bool(_)) => {}
            _ => return None,
        }
    }
    Some(Plan::Evalf(n, o))
}

/// `MatrixBase.subs(*args, **kwargs)`: each entry's `subs`, for pairs of
/// engine expressions applied in turn (not `simultaneous`).
pub fn subs_images(
    ctx: &Ctx<'_>,
    data: &[Expr],
    args: &[Value],
    kwargs: &[(&str, Value)],
) -> Result<Option<ExprMap<Expr>>> {
    if !bela_core::par::may_run(data.len()) {
        return Ok(None);
    }
    // A host object is read only when it is a plain `dict` (reading an
    // iterator would consume what the serial loop then reads).
    if args
        .iter()
        .any(|v| matches!(v, Value::Foreign(_)) && ctx.host.type_name(v) != "dict")
    {
        return Ok(None);
    }
    let Some((pairs, hack2)) = (kernel_helpers().subs_pairs)(ctx, args, kwargs)? else {
        return Ok(None);
    };
    if pairs.is_empty() || pairs.iter().any(|(o, n)| o.needs_host() || n.needs_host()) {
        return Ok(None);
    }
    run(ctx, data, Plan::Subs(pairs, hack2), |_| true)
}

/// `M.applyfunc` worker plans for `simplify`, `expand` and `trigsimp`.
/// The caller resolves the callable and handles domain-specific worker jobs.
pub fn applyfunc_images(ctx: &Ctx<'_>, data: &[Expr], op: &Op) -> Result<Option<ExprMap<Expr>>> {
    // prep-N14: compare the resolved owner descriptor, not the reference wrapper.
    if std::ptr::eq(op, &*refs::SIMPLIFY) {
        return match simplify_kwargs(ctx, data, &[])? {
            Some(o) => run(ctx, data, Plan::Simplify(o), |_| true),
            None => Ok(None),
        };
    }
    if std::ptr::eq(op, original("expand")) {
        let t = Value::Bool(true);
        let args = [
            t.clone(),
            Value::None,
            t.clone(),
            t.clone(),
            t.clone(),
            t.clone(),
            t.clone(),
            t,
        ];
        let plan = expand_plan(&args, &[]).expect("default hints");
        return run(ctx, data, plan, |e| !container(e));
    }
    if std::ptr::eq(op, &*refs::TRIGSIMP) {
        return run(ctx, data, Plan::Trigsimp, |e| {
            !container(e)
                && !matches!(
                    bela_core::order::class_name(e),
                    "Equality"
                        | "Unequality"
                        | "GreaterThan"
                        | "LessThan"
                        | "StrictGreaterThan"
                        | "StrictLessThan"
                )
                && !ctx.host.has_attr(&Value::Expr(e.clone()), "_eval_trigsimp")
        });
    }
    Ok(None)
}

// These are the pre-existing kernel descriptor references, not a by-name
// operation dispatcher. Cache the immutable metadata once, as RegisteredOp did.
fn original(name: &str) -> &'static Op {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<&'static str, &'static Op>> =
        std::sync::OnceLock::new();
    INDEX
        .get_or_init(|| {
            kernel_helpers()
                .operation_refs
                .iter()
                .copied()
                .map(|op| (op.name, op))
                .collect()
        })
        .get(name)
        .copied()
        .expect("original kernel descriptor reference")
}

fn kernel_helpers() -> &'static bela_native_base::kernel::Helpers {
    static HELPERS: std::sync::OnceLock<&'static bela_native_base::kernel::Helpers> =
        std::sync::OnceLock::new();
    HELPERS.get_or_init(|| {
        bela_native_base::registry::service(bela_native_base::kernel::HELPERS_KEY)
            .expect("kernel helper service is registered")
    })
}
