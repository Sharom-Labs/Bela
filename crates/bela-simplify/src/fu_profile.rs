//! Diagnostic-only Fu call/identity-duplicate/time census; no TLS or default-build work.
use crate::Expr;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    thread::ThreadId,
    time::{Duration, Instant},
};
type Key = (&'static str, u32);
#[derive(Default)]
struct Row {
    calls: u64,
    elapsed: Duration,
    exclusive: Duration,
    inputs: HashMap<usize, Expr>,
}
struct Frame {
    key: Key,
    child: Duration,
}
#[derive(Default)]
struct State {
    rows: HashMap<Key, Row>,
    stack: Vec<Frame>,
}
static STATE: LazyLock<Mutex<HashMap<ThreadId, State>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
pub(crate) struct Span {
    start: Instant,
    thread: ThreadId,
    root: bool,
}
impl Span {
    pub(crate) fn new(label: &'static str, line: u32, e: &Expr) -> Self {
        let thread = std::thread::current().id();
        let mut all = STATE.lock().unwrap();
        let state = all.entry(thread).or_default();
        let row = state.rows.entry((label, line)).or_default();
        row.calls += 1;
        row.inputs.insert(e.id(), e.clone());
        let root = state.stack.is_empty();
        state.stack.push(Frame {
            key: (label, line),
            child: Duration::ZERO,
        });
        Self {
            start: Instant::now(),
            thread,
            root,
        }
    }
}
impl Drop for Span {
    fn drop(&mut self) {
        let elapsed = self.start.elapsed();
        let mut all = STATE.lock().unwrap();
        let state = all.get_mut(&self.thread).unwrap();
        let frame = state.stack.pop().unwrap();
        if let Some(parent) = state.stack.last_mut() {
            parent.child += elapsed;
        }
        let row = state.rows.get_mut(&frame.key).unwrap();
        row.elapsed += elapsed;
        row.exclusive += elapsed.saturating_sub(frame.child);
        if self.root {
            let state = all.remove(&self.thread).unwrap();
            drop(all);
            if elapsed.as_millis() > 1 {
                for ((label, line), r) in &state.rows {
                    eprintln!(
                        "FU_PROFILE {{\"label\":{:?},\"line\":{},\"calls\":{},\"unique\":{},\"us\":{},\"self_us\":{}}}",
                        label,
                        line,
                        r.calls,
                        r.inputs.len(),
                        r.elapsed.as_micros(),
                        r.exclusive.as_micros()
                    );
                }
                eprintln!("FU_PROFILE END {}", elapsed.as_micros());
            }
        }
    }
}
pub(crate) fn run<T>(label: &'static str, line: u32, e: &Expr, f: impl FnOnce() -> T) -> T {
    let _span = Span::new(label, line, e);
    f()
}
