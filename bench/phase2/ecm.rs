// Included by crates/bela-ntheory-kernel/src/ecm.rs (run with --ignored --nocapture).
#[cfg(test)]
mod phase2_bench {
    use super::*;
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../bench/phase2/common.rs"
    ));

    #[test]
    #[ignore]
    fn phase2_bench_ecm() {
        let p = |s: &str| s.parse::<BigInt>().unwrap();
        // Semiprimes with factors of 15, 20, 25 digits found by search (the
        // lowest successful curve); 30 and 40 digits by throughput: a fixed
        // number of curves that find nothing.
        let found = [
            (
                "ecm 15+15 digits",
                p("100000000000031") * p("100000000000067"),
                2000u64,
                200_000u64,
                500u64,
            ),
            (
                "ecm 20+20 digits",
                p("10000000000000000051") * p("10000000000000000087"),
                11000,
                1_100_000,
                500,
            ),
            (
                "ecm 25+25 digits",
                p("1000000000000000000000007") * p("1000000000000000000000049"),
                50000,
                5_000_000,
                500,
            ),
        ];
        let fixed = [
            (
                "ecm 30+30 digits, 8 curves",
                p("100000000000000000000000000319") * p("100000000000000000000000001027"),
                250000u64,
                25_000_000u64,
                8u64,
            ),
            (
                "ecm 40+40 digits, 8 curves",
                p("1000000000000000000000000000000000000003")
                    * p("1000000000000000000000000000000000001039"),
                250000,
                25_000_000,
                8,
            ),
        ];
        for (name, n, b1, b2, curves) in found.into_iter().chain(fixed) {
            time(name, || {
                format!("{:?}", ecm_one_factor(&n, b1, b2, curves, &big(1234)))
            });
        }
    }
}
