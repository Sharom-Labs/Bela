//! How many threads a region may use (design §7.3–7.4).

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Whether the default is every available core (true) or 1 (false).
/// Parallelism ships off by default until the element-wise maps have run
/// in the gated suites; flipping this is the one-line switch.
pub const DEFAULT_IS_CORES: bool = false;

/// The process-wide size; 0 until the first read, which resolves it from
/// `BELA_THREADS` or the default.
static THREADS: AtomicUsize = AtomicUsize::new(0);

/// Set by the binding when the process is a worker of a process pool
/// (a `multiprocessing` child, or the child of a fork).
static WORKER_PROCESS: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// A per-thread size (`with sympy_bela.set_num_threads(n):` in one Python
    /// thread doesn't change another thread's regions); 0 for none.
    static OVERRIDE: Cell<usize> = const { Cell::new(0) };
}

/// The number of threads a region started on this thread may use.
#[inline]
pub fn threads() -> usize {
    let o = OVERRIDE.with(Cell::get);
    if o != 0 {
        return o;
    }
    match THREADS.load(Relaxed) {
        0 => resolve(),
        n => n,
    }
}

#[cold]
fn resolve() -> usize {
    let n = env_threads().unwrap_or_else(default_threads);
    match THREADS.compare_exchange(0, n, Relaxed, Relaxed) {
        Ok(_) => n,
        Err(set) => set,
    }
}

fn env_threads() -> Option<usize> {
    parse(std::env::var("BELA_THREADS").ok().as_deref())
}

fn parse(v: Option<&str>) -> Option<usize> {
    v?.trim().parse::<usize>().ok().filter(|&n| n > 0)
}

/// Set the process-wide size (0: the default) and return the previous one.
/// The pool is rebuilt at the next region that wants the new size.
pub fn set_threads(n: usize) -> usize {
    let n = if n == 0 { default_threads() } else { n };
    let prev = threads_global();
    THREADS.store(n, Relaxed);
    prev
}

fn threads_global() -> usize {
    match THREADS.load(Relaxed) {
        0 => resolve(),
        n => n,
    }
}

/// Set this thread's size (`None`: follow the process-wide size) and
/// return the previous override.
pub fn set_thread_override(n: Option<usize>) -> Option<usize> {
    let prev = OVERRIDE.with(|o| o.replace(n.unwrap_or(0)));
    (prev != 0).then_some(prev)
}

/// This thread's override, if any.
pub fn thread_override() -> Option<usize> {
    let o = OVERRIDE.with(Cell::get);
    (o != 0).then_some(o)
}

/// Mark the process as a worker of a process pool: the default becomes 1.
pub fn mark_worker_process() {
    WORKER_PROCESS.store(true, Relaxed);
}

/// Whether the process looks like a worker of a process pool: marked by
/// the binding, or under pytest-xdist.
pub fn is_worker_process() -> bool {
    WORKER_PROCESS.load(Relaxed) || std::env::var_os("PYTEST_XDIST_WORKER").is_some()
}

/// The default size for this process.
pub fn default_threads() -> usize {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let omp = parse(std::env::var("OMP_NUM_THREADS").ok().as_deref());
    default_for(DEFAULT_IS_CORES, is_worker_process(), omp, cores)
}

/// The default size: 1 unless the default is the core count; then 1 in a
/// pool worker process, else `OMP_NUM_THREADS` when set (joblib/loky
/// workers and HPC schedulers set it), else the core count.
pub fn default_for(cores_default: bool, worker: bool, omp: Option<usize>, cores: usize) -> usize {
    if !cores_default || worker {
        return 1;
    }
    omp.unwrap_or(cores).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        assert_eq!(default_for(false, false, None, 8), 1);
        assert_eq!(default_for(false, false, Some(4), 8), 1);
        assert_eq!(default_for(true, false, None, 8), 8);
        assert_eq!(default_for(true, true, None, 8), 1);
        assert_eq!(default_for(true, false, Some(3), 8), 3);
        assert_eq!(parse(Some(" 4 ")), Some(4));
        assert_eq!(parse(Some("0")), None);
        assert_eq!(parse(Some("x")), None);
    }

    #[test]
    fn override_is_per_thread() {
        let prev = set_thread_override(Some(3));
        assert_eq!(threads(), 3);
        std::thread::spawn(|| assert_eq!(thread_override(), None))
            .join()
            .unwrap();
        set_thread_override(prev);
    }
}
