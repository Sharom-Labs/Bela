//! Compare real expression construction inside production worker regions.

use std::env;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use bela_core::display::srepr;
use bela_core::{Context, Expr, par};

fn run(order: &[u64], workers: usize, seed: u64) -> Vec<String> {
    par::set_threads(workers);
    let cx = Context::global();
    let items: Vec<_> = order.iter().map(|&i| cx.integer(i as i64)).collect();
    let ran_on_worker = AtomicBool::new(false);
    let make = |label: &Expr| {
        if par::in_worker() {
            ran_on_worker.store(true, Ordering::Relaxed);
        }
        // Interleave repeated symbol/node construction across tasks.
        let x = cx.symbol("determinism_x");
        if seed != 0 {
            for _ in 0..mix(seed ^ label.to_string().parse::<u64>().unwrap()) % 19 {
                thread::yield_now();
            }
        }
        let p = cx.pow(&x, &cx.integer(2))?;
        let y = cx.symbol("determinism_y");
        let sy = cx.mul([label.clone(), y])?;
        let d = cx.dummy(Some("stable"), &[], Some(78145))?;
        cx.add([sy, d, x, p])
    };
    let results = par::map_exprs(&items, make).unwrap();
    assert_eq!(ran_on_worker.load(Ordering::Relaxed), workers > 1);
    let mut by_role: Vec<_> = order.iter().zip(results).collect();
    by_role.sort_unstable_by_key(|pair| *pair.0);
    by_role.into_iter().map(|(_, e)| srepr(&e)).collect()
}

fn mix(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}

#[test]
fn expression_bytes_survive_shuffled_dispatch_and_worker_yields() {
    let slots = env::var("BELA_SLOTS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1);
    let widths = env::var("BELA_DETERMINISM_WIDTHS").unwrap_or_else(|_| "1".into());
    let seeds = env::var("BELA_DETERMINISM_SEEDS").unwrap_or_else(|_| "17".into());
    let original: Vec<_> = (1..=96).collect();
    let reference = run(&original, 1, 0);
    for seed in seeds.split(',').map(|s| s.parse::<u64>().unwrap()) {
        let mut shuffled = original.clone();
        shuffled.sort_unstable_by_key(|&label| mix(seed ^ label));
        for width in widths.split(',').map(|s| s.parse::<usize>().unwrap()) {
            assert!((1..=slots).contains(&width));
            assert_eq!(
                run(&shuffled, width, seed),
                reference,
                "seed={seed}, workers={width}"
            );
            println!("seed={seed}, workers={width}: expression bytes matched");
        }
    }
}
