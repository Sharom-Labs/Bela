//! Exercise the production scheduler with test-only seeded dispatch and yields.

use std::env;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use bela_par::{Options, in_worker, map, map_plain, race, set_threads};

fn splitmix(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}

fn perturb(seed: u64, label: u64) {
    for _ in 0..splitmix(seed ^ label) % 29 {
        thread::yield_now();
    }
}

fn workload(tasks: &[u64], seed: u64, workers: bool) -> (Vec<String>, Vec<String>, String, String) {
    let ran_on_worker = AtomicBool::new(false);
    let text = |&label: &u64| {
        if in_worker() {
            ran_on_worker.store(true, Ordering::Relaxed);
        }
        perturb(seed, label);
        format!("{label}:{}", label * label)
    };
    let opts = Options {
        min_items: 2,
        wait: None,
        interrupted: None,
    };
    let stateful = map(tasks, &opts, |_, task| Ok::<_, String>(text(task))).unwrap();
    assert_eq!(ran_on_worker.swap(false, Ordering::Relaxed), workers);
    let plain = map_plain(tasks, 2, text);
    assert_eq!(ran_on_worker.load(Ordering::Relaxed), workers);
    // Multiple tasks fail/succeed: the public answer is still the earliest
    // queue position, never the task that finishes first.
    let failed = map(tasks, &opts, |_, &label| {
        perturb(seed, label);
        if label % 7 == 0 {
            Err(format!("bad input: {label}"))
        } else {
            Ok(label)
        }
    })
    .unwrap_err();
    let found = race(tasks.len(), 2, |index| {
        let label = tasks[index];
        perturb(seed, label);
        (label % 5 == 0).then(|| format!("{index}:{label}"))
    })
    .unwrap()
    .1;
    (stateful, plain, failed, found)
}

#[test]
fn task_bytes_and_first_outcomes_survive_schedule_changes() {
    let slots = env::var("BELA_SLOTS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1);
    let widths = env::var("BELA_DETERMINISM_WIDTHS").unwrap_or_else(|_| "1".into());
    let seeds = env::var("BELA_DETERMINISM_SEEDS").unwrap_or_else(|_| "17".into());
    for seed in seeds.split(',').map(|s| s.parse::<u64>().unwrap()) {
        let mut tasks: Vec<_> = (1u64..=96).collect();
        tasks.sort_unstable_by_key(|&label| splitmix(seed ^ label));
        set_threads(1);
        let reference = workload(&tasks, 0, false);
        for width in widths.split(',').map(|s| s.parse::<usize>().unwrap()) {
            assert!(
                (1..=slots).contains(&width),
                "workers must fit the slot grant"
            );
            set_threads(width);
            assert_eq!(
                workload(&tasks, seed, width > 1),
                reference,
                "seed {seed}, width {width}"
            );
            println!(
                "seed={seed}, workers={width}: map, map_plain, first error and race winner matched"
            );
        }
    }
}
