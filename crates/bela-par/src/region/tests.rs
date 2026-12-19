use std::any::Any;
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::*;
use crate::size::set_thread_override;

/// Runs `f` with this thread's regions at `n` threads.
fn at<T>(n: usize, f: impl FnOnce() -> T) -> T {
    let prev = set_thread_override(Some(n));
    let r = f();
    set_thread_override(prev);
    r
}

#[test]
fn index_order_and_serial_agree() {
    let items: Vec<u64> = (0..100).collect();
    let f = |_: usize, x: &u64| -> Result<u64, ()> {
        std::thread::sleep(Duration::from_micros(100 * (x % 7)));
        Ok(x * x)
    };
    let serial = at(1, || map(&items, &Options::default(), f)).unwrap();
    let par = at(4, || map(&items, &Options::default(), f)).unwrap();
    assert_eq!(serial, par);
}

#[test]
fn lowest_index_error_wins() {
    let items: Vec<usize> = (0..64).collect();
    let r = at(4, || {
        map(&items, &Options::default(), |i, _| {
            // Later failures finish first.
            std::thread::sleep(Duration::from_micros(if i == 10 { 2000 } else { 10 }));
            if i == 10 || i == 40 || i == 63 {
                Err(i)
            } else {
                Ok(i)
            }
        })
    });
    assert_eq!(r, Err(10));
}

#[test]
fn lowest_index_panic_or_error_wins() {
    let items: Vec<usize> = (0..32).collect();
    let r = std::panic::catch_unwind(|| {
        at(4, || {
            map(&items, &Options::default(), |i, _| {
                if i == 5 {
                    panic!("task 5");
                }
                if i == 20 { Err(i) } else { Ok(i) }
            })
        })
    });
    let payload = r.expect_err("the panic of task 5 comes first");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"task 5"));
    let r = at(4, || {
        map(&items, &Options::default(), |i, _| {
            if i == 25 {
                panic!("task 25");
            }
            if i == 3 { Err(i) } else { Ok(i) }
        })
    });
    assert_eq!(r, Err(3));
}

#[test]
fn nested_regions_run_inline() {
    let items: Vec<usize> = (0..8).collect();
    let r = at(4, || {
        map(&items, &Options::default(), |_, _| -> Result<bool, ()> {
            let inner: Vec<usize> = (0..8).collect();
            let workers = map(&inner, &Options::default(), |_, _| Ok::<_, ()>(in_worker()))?;
            // Every inner task ran on the same worker as the outer one.
            Ok(in_worker() && workers.iter().all(|&w| w))
        })
    })
    .unwrap();
    assert!(r.iter().all(|&w| w));
}

thread_local! {
    static SETTING: Cell<u32> = const { Cell::new(0) };
    static MEMO: Cell<u32> = const { Cell::new(0) };
}

struct Setting(u32);

impl Captured for Setting {
    fn install(&self) -> Box<dyn Any> {
        struct Restore(u32);
        impl Drop for Restore {
            fn drop(&mut self) {
                SETTING.with(|s| s.set(self.0));
            }
        }
        Box::new(Restore(SETTING.with(|s| s.replace(self.0))))
    }
}

fn capture_setting() -> Option<Box<dyn Captured>> {
    match SETTING.with(Cell::get) {
        // A value that can't leave the thread.
        u32::MAX => None,
        v => Some(Box::new(Setting(v))),
    }
}

fn clear_memo() {
    MEMO.with(|m| m.set(0));
}

#[test]
fn settings_reach_workers_and_memos_are_cleared() {
    register("test-setting", capture_setting, clear_memo);
    let items: Vec<usize> = (0..16).collect();
    SETTING.with(|s| s.set(7));
    let seen = at(4, || {
        map(&items, &Options::default(), |_, _| {
            MEMO.with(|m| m.set(1));
            Ok::<_, ()>((SETTING.with(Cell::get), in_worker()))
        })
    })
    .unwrap();
    assert!(seen.iter().all(|&(s, w)| s == 7 && w));
    // Between regions the workers hold no memo and their setting is back
    // to the default.
    let after = at(4, || {
        map(&items, &Options::default(), |_, _| {
            Ok::<_, ()>(MEMO.with(Cell::get))
        })
    })
    .unwrap();
    assert!(after.iter().all(|&m| m == 0));
    // A state that can't be captured runs serially, on this thread.
    SETTING.with(|s| s.set(u32::MAX));
    let seen = at(4, || {
        map(&items, &Options::default(), |_, _| Ok::<_, ()>(in_worker()))
    })
    .unwrap();
    assert!(seen.iter().all(|&w| !w));
    SETTING.with(|s| s.set(0));
}

#[test]
fn a_wait_error_cancels_the_region() {
    let items: Vec<usize> = (0..64).collect();
    let started = AtomicUsize::new(0);
    let wait =
        |poll: &mut dyn FnMut(Duration) -> bool, cancel: &dyn Fn()| -> Result<(), &'static str> {
            poll(Duration::from_millis(5));
            cancel();
            while !poll(Duration::from_millis(5)) {}
            Err("interrupted")
        };
    let opts = Options {
        min_items: 2,
        wait: Some(&wait),
        interrupted: None,
    };
    let r = at(2, || {
        map(&items, &opts, |_, _| {
            started.fetch_add(1, Ordering::Relaxed);
            // A long loop checking for interrupts.
            for _ in 0..200 {
                if cancelled() {
                    return Err("cancelled");
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            Ok(())
        })
    });
    assert_eq!(r, Err("interrupted"));
    assert!(started.load(Ordering::Relaxed) < items.len());
}

#[test]
fn race_takes_the_lowest_success() {
    for n in [1, 4] {
        let r = at(n, || {
            race(50, 2, |i| {
                std::thread::sleep(Duration::from_micros(if i == 17 { 3000 } else { 50 }));
                (i == 17 || i == 30 || i == 45).then_some(i * 2)
            })
        });
        assert_eq!(r, Some((17, 34)));
        assert_eq!(at(n, || race(10, 2, |_| None::<()>)), None);
    }
}
