use super::*;
use num_traits::Zero as _;

#[test]
fn montgomery_products_match_integer_remainders() {
    for bits in [3, 63, 64, 65, 113, 127, 128, 129, 257] {
        let n: BigInt = (BigInt::one() << bits) - 1u32;
        let ring = Ring::new(&n);
        let values = [
            BigInt::zero(),
            BigInt::one(),
            &n / 2,
            &n - 1,
            &n + 3,
            -&n - 7,
        ];
        for a in &values {
            for b in &values {
                let product = ring.mul(&ring.encode(a), &ring.encode(b));
                assert_eq!(BigInt::from(ring.reduce(product)), (a * b).mod_floor(&n));
            }
        }
    }
}

#[test]
fn stage_two_preserves_the_classic_product_and_reuses_storage() {
    for bits in [3, 63, 64, 65, 113, 127, 128, 129, 257] {
        let n: BigInt = (BigInt::one() << bits) - 1u32;
        let mut stage = StageTwo::new(&n, 2);
        for d in [2_u64, 3, 11] {
            let deltas = vec![
                vec![],
                vec![0],
                vec![d as usize - 1],
                (0..d as usize).collect(),
                vec![1, 0],
                vec![],
            ];
            for offset in [0, 1, -17] {
                let p = Point::new(
                    (&n / 3) + offset,
                    (&n / 7) - offset,
                    BigInt::from(23 + offset),
                    n.clone(),
                );
                for b1 in [2 * d + 2, 4 * d + 20] {
                    assert_eq!(
                        stage.product(&p, d, b1, &deltas),
                        super::super::stage_two_classic(&p, d, b1, &deltas)
                    );
                }
            }
        }
    }
}

#[test]
fn ladders_preserve_exact_coordinates() {
    for bits in [7, 63, 64, 65, 113, 127, 128, 129, 257] {
        let n: BigInt = (BigInt::one() << bits) - 1u32;
        for offset in [0, 1, -17] {
            let p = Point::new(
                (&n / 3) + offset,
                (&n / 7) - offset,
                BigInt::from(23),
                n.clone(),
            );
            for k in [
                BigInt::one(),
                BigInt::from(2),
                BigInt::from(37),
                (BigInt::one() << 129) + 17,
            ] {
                let expected = p.mont_ladder_classic(&k);
                let actual = ladder(&p, &k);
                assert_eq!((actual.x, actual.z), (expected.x, expected.z));
            }
        }
    }
}
