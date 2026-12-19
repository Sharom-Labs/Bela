// Included by crates/bela-polys/src/euclidtools/modres.rs (run with --ignored --nocapture).
#[cfg(test)]
mod phase2_bench {
    use super::*;
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../bench/phase2/common.rs"
    ));

    fn poly(r: &mut Lcg, n: usize, du: usize) -> Vec<UPoly> {
        (0..=n)
            .map(|_| (0..=du).map(|_| r.small(20)).collect())
            .collect()
    }

    #[test]
    #[ignore]
    fn phase2_bench_modres() {
        for (n, du) in [(16usize, 6usize), (24, 10), (36, 18)] {
            let mut r = Lcg(9);
            let (f, g) = (poly(&mut r, n, du), poly(&mut r, n - 1, du));
            let d = resultant_degree(&f, &g);
            let h2 = resultant_bound_squared(&f, &g);
            time(&format!("modres n={n} du={du}"), || {
                format!("{:?}", reconstruct(&f, &g, d, &h2).map(|c| c.values))
            });
        }
    }
}
