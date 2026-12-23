//! bela's worker pool (`docs/design/parallelism.md`).
//!
//! One fixed rayon pool owned by bela (never rayon's global pool), created
//! lazily on the first region that wants more than one thread and rebuilt
//! when its size changes. The size comes from [`set_threads`] (Python's
//! `sympy_bela.set_num_threads`, C's `bela_set_num_threads`), else from the
//! `BELA_THREADS` environment variable, else from [`default_threads`],
//! which is 1 while parallelism is experimental.
//!
//! [`map`] and [`race`] run serially, as the loop they replace, when the
//! size is 1, on a worker (nested calls run inline), below the caller's
//! size threshold, or when a registered capture says the caller's thread
//! state can't be carried to a worker. Otherwise they run the items on the
//! pool, install the captured thread state around every task, and combine
//! the results in index order; the error (or panic) of the lowest failing
//! index is the one returned, as the serial loop would return it.
//!
//! This crate knows nothing of expressions: the engine registers what a
//! worker must see ([`register`]) and decides which items may leave the
//! calling thread.

mod pool;
mod region;
mod size;
pub mod work;

pub use pool::{after_fork_in_child, in_worker, wait_idle};
pub use region::{
    Captured, Options, ReleaseWait, cancelled, install_release_wait, interrupt, map, map_plain,
    race, regions_run, register, register_first, worker_cancel_requested,
};
pub use size::{
    DEFAULT_IS_CORES, default_for, default_threads, is_worker_process, mark_worker_process,
    set_thread_override, set_threads, thread_override, threads,
};
