//! Bulk application against an independent dense matrix product: points by
//! the homogeneous matrix, vectors by the linear part, covectors by the
//! inverse transpose (checked as Mᵀ·y = v, with no inverse computed).
use super::*;
use proptest::prelude::*;

fn ints(c: &Context, xs: &[i64]) -> Vec<Expr> {
    xs.iter().map(|&n| c.int(n)).collect()
}

fn dense(c: &Context, m: &Matrix, xs: &[Expr], transpose: bool) -> Vec<Expr> {
    (0..m.rows)
        .map(|i| {
            let terms = (0..m.cols)
                .map(|j| {
                    let entry = if transpose { m.get(j, i) } else { m.get(i, j) };
                    c.mul([entry.clone(), xs[j].clone()]).unwrap()
                })
                .collect::<Vec<_>>();
            c.add(terms).unwrap()
        })
        .collect()
}

fn check(c: &Context, t: &Expr, values: &[Expr]) {
    let bulk = apply_all(c, t, values).unwrap();
    let m = linear(c, t).unwrap();
    let h = homogeneous_matrix(c, t).unwrap();
    for (x, y) in values.iter().zip(&bulk) {
        assert_eq!(
            y,
            &apply(c, t, x).unwrap(),
            "bulk differs from one application"
        );
        let xs = components(c, x).unwrap();
        let ys = components(c, y).unwrap();
        let expected = if is_covector(x) {
            // y = M⁻ᵀ·x exactly when Mᵀ·y = x.
            assert!(is_covector(y));
            assert_eq!(dense(c, &m, &ys, true), xs);
            continue;
        } else if is_point(x) {
            let mut homogeneous = xs.clone();
            homogeneous.push(c.one());
            assert!(is_point(y));
            dense(c, &h, &homogeneous, false)[..xs.len()].to_vec()
        } else {
            assert!(is_vector(y) && !is_point(y));
            dense(c, &m, &xs, false)
        };
        assert_eq!(ys, expected);
    }
}

fn values(c: &Context, triples: &[[i64; 3]]) -> Vec<Expr> {
    triples
        .iter()
        .enumerate()
        .map(|(i, xs)| {
            let v = vector(c, ints(c, xs)).unwrap();
            match i % 3 {
                0 => point(c, ints(c, xs)).unwrap(),
                1 => v,
                _ => covector(c, &v).unwrap(),
            }
        })
        .collect()
}

fn triple() -> impl Strategy<Value = [i64; 3]> {
    prop::array::uniform3(-4i64..=4)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, rng_seed: proptest::test_runner::RngSeed::Fixed(421), ..Default::default() })]

    #[test]
    fn bulk_affine_matches_dense_product(
        entries in prop::array::uniform9(prop_oneof![3 => Just(0i64), 2 => -3i64..=3]),
        shift in triple(),
        items in prop::collection::vec(triple(), 0..7),
    ) {
        let c = Context::new();
        let m = Matrix::new(3, 3, ints(&c, &entries));
        prop_assume!(!determinant(&c, &m).unwrap().is_zero());
        let t = affine(&c, &m, &vector(&c, ints(&c, &shift)).unwrap()).unwrap();
        check(&c, &t, &values(&c, &items));
    }

    #[test]
    fn bulk_special_kinds_match_dense_product(
        kind in 0usize..6,
        k in -3i64..=3,
        shift in triple(),
        items in prop::collection::vec(triple(), 0..7),
    ) {
        let c = Context::new();
        let z = vector(&c, ints(&c, &[0, 0, 1])).unwrap();
        let quarter = c.mul([c.int(k), c.pi(), c.rational(1, 2).unwrap()]).unwrap();
        let shift = vector(&c, ints(&c, &shift)).unwrap();
        let factors = ints(&c, &[2, if k == 0 { 1 } else { k }, -1]);
        let axis_turn = rotation::axis_angle(&c, &z, &quarter).unwrap();
        let t = match kind {
            0 => axis_turn,
            1 => rigid(&c, &axis_turn, &shift).unwrap(),
            2 => translated(&c, &shift).unwrap(),
            3 => scaling::scaling(&c, scaling::Factors::PerAxis(&factors), None, None).unwrap(),
            4 => reflection(&c, &vector(&c, ints(&c, &[1, k, 2])).unwrap()).unwrap(),
            // A signed permutation: x -> y -> -z -> x.
            _ => matrix_transform(&c, &[0, 0, -1, 1, 0, 0, 0, 1, 0], &shift),
        };
        check(&c, &t, &values(&c, &items));
    }
}

fn matrix_transform(c: &Context, entries: &[i64], shift: &Expr) -> Expr {
    affine(c, &Matrix::new(3, 3, ints(c, entries)), shift).unwrap()
}

#[test]
fn bulk_symbolic_rotation_shares_one_matrix() {
    let c = Context::new();
    let theta = c.real_dummy("theta");
    let axis = vector(&c, ints(&c, &[0, 0, 1])).unwrap();
    let r = rotation::axis_angle(&c, &axis, &theta).unwrap();
    let t = rigid(&c, &r, &vector(&c, ints(&c, &[1, 2, 3])).unwrap()).unwrap();
    // Points and vectors only: Mᵀ·(M·x) = x needs sin² + cos² = 1.
    let items = [[1, 0, 0], [0, 1, 0], [2, -1, 3]]
        .iter()
        .flat_map(|xs| {
            [
                point(&c, ints(&c, xs)).unwrap(),
                vector(&c, ints(&c, xs)).unwrap(),
            ]
        })
        .collect::<Vec<_>>();
    check(&c, &t, &items);
}
