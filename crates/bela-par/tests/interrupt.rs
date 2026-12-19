//! `interrupt` (C's `bela_interrupt`) cancels the regions running on
//! other threads. Its own test binary: it cancels every region in the
//! process.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bela_par::{Options, cancelled, interrupt, map, set_thread_override};

#[test]
fn interrupt_cancels_running_regions() {
    let items: Vec<usize> = (0..64).collect();
    let started = AtomicUsize::new(0);
    let interrupted = || "interrupted";
    let opts = Options {
        min_items: 2,
        wait: None,
        interrupted: Some(&interrupted),
    };
    let r = std::thread::scope(|s| {
        let h = s.spawn(|| {
            set_thread_override(Some(2));
            map(&items, &opts, |_, _| {
                started.fetch_add(1, Ordering::Relaxed);
                for _ in 0..200 {
                    if cancelled() {
                        return Err("cancelled");
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                Ok(())
            })
        });
        // Once the region runs, interrupt it from this thread.
        while started.load(Ordering::Relaxed) == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(interrupt(), 1);
        h.join().unwrap()
    });
    assert_eq!(r, Err("interrupted"));
    assert!(started.load(Ordering::Relaxed) < items.len());
    // Nothing runs now.
    assert_eq!(interrupt(), 0);
}
