//! Test-only stage diagnostics; absent from production libraries and adapters.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Default)]
struct State {
    enabled: bool,
    stack: Vec<(&'static str, Duration)>,
    rows: BTreeMap<&'static str, (usize, Duration, Duration)>,
}
thread_local! { static STATE: RefCell<State> = RefCell::new(State::default()); }
thread_local! { static REFERENCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

pub struct Span(Option<(&'static str, Instant, bool)>);
pub fn span(name: &'static str) -> Span {
    Span(STATE.with(|s| {
        let mut s = s.borrow_mut();
        if !s.enabled {
            return None;
        }
        let recursive = s.stack.iter().any(|(parent, _)| *parent == name);
        s.stack.push((name, Duration::ZERO));
        Some((name, Instant::now(), recursive))
    }))
}
impl Drop for Span {
    fn drop(&mut self) {
        if let Some((name, start, recursive)) = self.0 {
            let elapsed = start.elapsed();
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                let (_, children) = s.stack.pop().unwrap();
                let row = s.rows.entry(name).or_default();
                row.0 += 1;
                if !recursive {
                    row.1 += elapsed;
                }
                row.2 += elapsed.saturating_sub(children);
                if let Some(parent) = s.stack.last_mut() {
                    parent.1 += elapsed;
                }
            });
        }
    }
}

pub fn profile_case<T: PartialEq + std::fmt::Debug>(label: &str, mut factor: impl FnMut() -> T) {
    let mut expected = None;
    for repeat in 0..3 {
        for baseline in if repeat % 2 == 0 {
            [true, false]
        } else {
            [false, true]
        } {
            set_reference_division(baseline);
            STATE.with(|s| {
                *s.borrow_mut() = State {
                    enabled: true,
                    ..State::default()
                }
            });
            let start = Instant::now();
            let result = factor();
            let elapsed = start.elapsed();
            if let Some(expected) = &expected {
                assert_eq!(&result, expected);
            } else {
                expected = Some(result);
            }
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.enabled = false;
                assert!(s.stack.is_empty());
                println!(
                    "FACTOR_STAGE,{label},{repeat},{baseline},total,1,{:.9},{:.9}",
                    elapsed.as_secs_f64(),
                    elapsed.as_secs_f64()
                );
                for (name, (count, inclusive, exclusive)) in &s.rows {
                    println!(
                        "FACTOR_STAGE,{label},{repeat},{baseline},{name},{count},{:.9},{:.9}",
                        inclusive.as_secs_f64(),
                        exclusive.as_secs_f64()
                    );
                }
            });
        }
    }
    set_reference_division(false);
}

pub fn set_reference_division(on: bool) {
    REFERENCE.with(|v| v.set(on));
}

pub fn reference_division() -> bool {
    REFERENCE.with(|v| v.get())
}
