//! The worker pool's controls (`docs/design/parallelism.md`, experimental):
//! how many threads bela's parallel regions may use, shared by Python
//! (`sympy_bela.set_num_threads`, `sympy_bela.get_num_threads`) and C
//! (`bela_set_num_threads`, `bela_get_num_threads`, or these operations
//! through `bela_op_call`).
//!
//! The size defaults to 1 (every region runs today's serial loop) unless
//! `BELA_THREADS` sets it. The fork and worker-process operations are the
//! hooks a host calls around `fork()` and in pool workers.

use bela_core::{Error, par};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt};
use crate::value::Value;

pub static SET_THREADS: Op = Op::function(
    "_par_set_threads",
    "sympy_bela._parallel._par_set_threads",
    &[opt("n", Ty::Any, Lit::None)],
    Ty::Any,
    set_threads,
);

pub static GET_NUM_THREADS: Op = Op::function(
    "get_num_threads",
    "sympy_bela._parallel.get_num_threads",
    &[],
    Ty::Any,
    get_num_threads,
);

pub static SET_THREAD_OVERRIDE: Op = Op::function(
    "_par_set_thread_override",
    "sympy_bela._parallel._par_set_thread_override",
    &[opt("n", Ty::Any, Lit::None)],
    Ty::Any,
    set_thread_override,
);

pub static REGIONS_RUN: Op = Op::function(
    "_par_regions_run",
    "sympy_bela._parallel._par_regions_run",
    &[],
    Ty::Any,
    regions_run,
);

pub static BEFORE_FORK: Op = Op::function(
    "_par_before_fork",
    "sympy_bela._parallel._par_before_fork",
    &[],
    Ty::Any,
    before_fork,
);

pub static AFTER_FORK_IN_CHILD: Op = Op::function(
    "_par_after_fork_in_child",
    "sympy_bela._parallel._par_after_fork_in_child",
    &[],
    Ty::Any,
    after_fork_in_child,
);

pub static MARK_WORKER_PROCESS: Op = Op::function(
    "_par_mark_worker_process",
    "sympy_bela._parallel._par_mark_worker_process",
    &[],
    Ty::Any,
    mark_worker_process,
);

pub static INTERRUPT: Op = Op::function(
    "_par_interrupt",
    "sympy_bela._parallel._par_interrupt",
    &[],
    Ty::Any,
    interrupt,
);

/// `n`: None or 0 for the default, else a positive count.
fn count(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<usize> {
    if a.value(i).is_none() {
        return Ok(0);
    }
    let n = a.int(ctx, i)?;
    usize::try_from(n).map_err(|_| {
        Error::InvalidArgument(format!("the number of threads must be at least 0, not {n}")).into()
    })
}

/// `_set_threads(n=None)`: set the process-wide size (None or 0: the
/// default) and return the previous one.
fn set_threads(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = count(ctx, a, 0)?;
    Ok(Value::int(par::set_threads(n) as i64))
}

/// `get_num_threads()`: the number of threads a parallel region started
/// on this thread may use.
fn get_num_threads(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Ok(Value::int(par::threads() as i64))
}

/// `_set_thread_override(n=None)`: set this thread's size (None: follow
/// the process-wide size; 0: the default size) and return the previous
/// override, or None.
fn set_thread_override(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = if a.value(0).is_none() {
        None
    } else {
        Some(match count(ctx, a, 0)? {
            0 => par::default_threads(),
            n => n,
        })
    };
    let prev = par::set_thread_override(n);
    Ok(prev.map_or(Value::None, |p| Value::int(p as i64)))
}

/// How many parallel regions have run on the pool in this process.
fn regions_run(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Ok(Value::int(par::regions_run() as i64))
}

/// Wait until no parallel region runs (`os.register_at_fork(before=...)`).
fn before_fork(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    par::wait_idle();
    Ok(Value::None)
}

/// In a forked child: forget the pool (its threads don't exist there) and
/// count the process as a pool worker.
fn after_fork_in_child(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    par::after_fork_in_child();
    Ok(Value::None)
}

/// Count the process as a worker of a process pool: the default size
/// becomes 1.
fn mark_worker_process(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    par::mark_worker_process();
    Ok(Value::None)
}

/// Cancel every parallel region running now, from any thread (their
/// callers fail with an interruption error); how many were running.
fn interrupt(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Ok(Value::int(par::interrupt() as i64))
}

/// Marking is shared runtime protocol, not Python-side mathematics.
fn pure(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let hook = a.value(0);
    if !ctx.host.is_callable(&hook) {
        return Err(Error::Type("pure() requires a callable or Function subclass".into()).into());
    }
    match ctx
        .host
        .set_attr(&hook, bela_core::pure::MARKER, Value::Bool(true))
    {
        Ok(()) => Ok(hook),
        Err(error)
            if !ctx.host.is_type(&hook)
                && (ctx.host.is_attribute_error(&error) || ctx.host.is_type_error(&error)) =>
        {
            // Read-only callables (builtins, bound methods, frozen instances)
            // need only runtime forwarding glue, never Python math policy.
            let wrapper = ctx.host.call_function(
                "sympy_bela._engine_tools",
                "_pure_wrapper",
                vec![hook],
                vec![],
            )?;
            ctx.host
                .set_attr(&wrapper, bela_core::pure::MARKER, Value::Bool(true))?;
            Ok(wrapper)
        }
        Err(error) => Err(error),
    }
}

pub static PURE: Op = Op::function(
    "pure",
    "sympy_bela.ext.pure",
    &[crate::op::pos("hook", Ty::Any)],
    Ty::Any,
    pure,
);

fn pure_cache_hits(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::int(
        bela_core::pure::cache_hits(ctx.truthy(&a.value(0))?) as i64,
    ))
}

pub static PURE_CACHE_HITS: Op = Op::function(
    "_pure_cache_hits",
    "sympy_bela.ext._pure_cache_hits",
    &[opt("reset", Ty::Any, Lit::Bool(false))],
    Ty::Any,
    pure_cache_hits,
);

crate::register_ops! {
    PURE,
    PURE_CACHE_HITS,
    INTERRUPT,
    SET_THREADS,
    GET_NUM_THREADS,
    SET_THREAD_OVERRIDE,
    REGIONS_RUN,
    BEFORE_FORK,
    AFTER_FORK_IN_CHILD,
    MARK_WORKER_PROCESS,
}
