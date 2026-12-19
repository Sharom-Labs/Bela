//! Build-time-only stage attribution; absent from ordinary builds.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::thread::ThreadId;
use std::time::Instant;

fn depths() -> &'static Mutex<HashMap<ThreadId, usize>> {
    static DEPTHS: OnceLock<Mutex<HashMap<ThreadId, usize>>> = OnceLock::new();
    DEPTHS.get_or_init(Default::default)
}

pub(crate) struct Timer {
    thread: ThreadId,
    root: bool,
    start: Instant,
    stage: &'static str,
}

impl Timer {
    pub(crate) fn new() -> Self {
        let thread = std::thread::current().id();
        let mut depths = depths().lock().unwrap();
        let depth = depths.entry(thread).or_default();
        let root = *depth == 0;
        *depth += 1;
        Self {
            thread,
            root,
            start: Instant::now(),
            stage: "dispatch",
        }
    }

    pub(crate) fn next(&mut self, stage: &'static str) {
        if self.root {
            eprintln!(
                "SIMPLIFY_STAGE {} {:.9}",
                self.stage,
                self.start.elapsed().as_secs_f64()
            );
            self.start = Instant::now();
        }
        self.stage = stage;
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.next("end");
        let mut depths = depths().lock().unwrap();
        let depth = depths.get_mut(&self.thread).unwrap();
        *depth -= 1;
        if *depth == 0 {
            depths.remove(&self.thread);
        }
    }
}
