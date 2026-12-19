// Included by crates/bela-polys/src/algfactor/norm/modular.rs (run with --ignored --nocapture).
#[cfg(test)]
mod phase2_bench {
    use super::*;
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../bench/phase2/common.rs"
    ));

    fn dense(r: &mut Lcg, u: usize, deg: usize) -> Dmp {
        if u == 0 {
            let mut v: Vec<Coef> = (0..=deg)
                .map(|_| Coef::Rat(BigRational::from_integer(r.small(9))))
                .collect();
            v[0] = Coef::Rat(BigRational::from_integer(BigInt::from(
                1 + r.next() as i64 % 5,
            )));
            return Dmp::L(v);
        }
        Dmp::N((0..=deg).map(|_| dense(r, u - 1, deg)).collect())
    }

    #[test]
    #[ignore]
    fn phase2_bench_norm() {
        // sqrt(2) + 2**(1/3)
        let modulus: Vec<BigRational> = [1i64, 0, -6, -4, 12, -24, -4]
            .iter()
            .map(|&c| BigRational::from_integer(c.into()))
            .collect();
        for (u, deg) in [(0usize, 64usize), (1, 12), (1, 28)] {
            let mut r = Lcg(5);
            let parts: Vec<Dmp> = (0..6).map(|_| dense(&mut r, u, deg)).collect();
            time(&format!("norm u={u} deg={deg}"), || {
                format!("{:?}", norm(&parts, u, &modulus))
            });
        }
    }
}
