//! Exact laws exercised on independent, small integer Cartesian witnesses.
use super::*;
use proptest::prelude::*;
use bela_core::Func;

fn ints(c: &Context, values: [i64; 3]) -> Vec<Expr> {
    values.map(|n| c.int(n)).into()
}

fn triple() -> impl Strategy<Value = [i64; 3]> {
    prop::array::uniform3(-4i64..=4)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, rng_seed: proptest::test_runner::RngSeed::Fixed(528), ..Default::default() })]

    #[test]
    fn cross_is_orthogonal_and_anticommutative(xs in triple(), ys in triple()) {
        let c = Context::new();
        let u = vector(&c, ints(&c, xs)).unwrap();
        let v = vector(&c, ints(&c, ys)).unwrap();
        let uv = cross(&c, &u, &v).unwrap();
        let vu = cross(&c, &v, &u).unwrap();
        let explicit = expand_components(&c, &uv).unwrap();
        prop_assert!(dot(&c, &explicit, &u).unwrap().is_zero());
        prop_assert!(dot(&c, &explicit, &v).unwrap().is_zero());
        prop_assert!(components(&c, &add(&c, &uv, &vu).unwrap()).unwrap().iter().all(Expr::is_zero));
        // Orientation is not determined by orthogonality alone.
        let det = xs[0] * ys[1] - xs[1] * ys[0];
        prop_assert_eq!(component(&c, &uv, 2).unwrap(), c.int(det));
    }

    #[test]
    fn affine_difference_inverts_translation(xs in triple(), ys in triple()) {
        let c = Context::new();
        let p = point(&c, ints(&c, xs)).unwrap();
        let q = point(&c, ints(&c, ys)).unwrap();
        let displacement = sub(&c, &q, &p).unwrap();
        prop_assert!(is_vector(&displacement));
        prop_assert_eq!(add(&c, &p, &displacement).unwrap(), q.clone());
        prop_assert_eq!(distance(&c, &p, &q).unwrap(), distance(&c, &q, &p).unwrap());
    }
}

#[test]
fn dual_of_known_components_has_the_cross_product_components() {
    let c = Context::new();
    let x = vector(&c, ints(&c, [1, 0, 0])).unwrap();
    let y = vector(&c, ints(&c, [0, 1, 0])).unwrap();
    let z = dual(&c, &wedge(&c, &x, &y).unwrap()).unwrap();
    assert_eq!(components(&c, &z).unwrap(), ints(&c, [0, 0, 1]));
}

#[test]
fn same_axis_rotations_add_full_angles() {
    let c = Context::new();
    let theta = c.real_dummy("theta");
    let z = vector(&c, ints(&c, [0, 0, 1])).unwrap();
    let r = |a: &Expr| rotation::axis_angle(&c, &z, a).unwrap();
    let m = rotation::to_matrix(&c, &r(&theta)).unwrap();
    let f = |g: Func| c.func(g, std::slice::from_ref(&theta)).unwrap();
    assert_eq!(m.data[0], f(Func::Cos));
    assert_eq!(m.data[3], f(Func::Sin));
    let minus = c.neg(&theta).unwrap();
    assert_eq!(
        rotation::compose(&c, &r(&theta), &r(&minus)).unwrap(),
        rotation::identity(&c, 3).unwrap()
    );
    let twice = c.mul([c.int(2), theta.clone()]).unwrap();
    let thrice = c.mul([c.int(3), theta.clone()]).unwrap();
    assert_eq!(
        rotation::compose(&c, &r(&theta), &r(&twice)).unwrap(),
        r(&thrice)
    );
}

#[test]
fn coordinate_free_operations_preserve_symbolic_intent() {
    let c = Context::new();
    let unit_domain = unit_vectors(&c, 3).unwrap();
    let u = declare(&c, "u", &unit_domain).unwrap().unwrap();
    let v = declare(&c, "v", &unit_domain).unwrap().unwrap();
    let w = declare(&c, "w", &unit_domain).unwrap().unwrap();
    assert!(dot(&c, &u, &u).unwrap().is_one());
    assert_eq!(
        dot(&c, &u, &cross(&c, &v, &w).unwrap()).unwrap(),
        dot(&c, &v, &cross(&c, &w, &u).unwrap()).unwrap()
    );
    let expression = cross(&c, &u, &cross(&c, &v, &w).unwrap()).unwrap();
    let rhs = sub(
        &c,
        &scale(&c, &dot(&c, &u, &w).unwrap(), &v).unwrap(),
        &scale(&c, &dot(&c, &u, &v).unwrap(), &w).unwrap(),
    )
    .unwrap();
    assert_eq!(expression, rhs);
}

#[test]
fn projection_substitution_is_not_an_unrelated_scalar_symbol() {
    let c = Context::new();
    let v = declare(&c, "v", &unit_vectors(&c, 3).unwrap())
        .unwrap()
        .unwrap();
    let vx = component(&c, &v, 0).unwrap();
    let replacement = vector(&c, ints(&c, [0, 1, 0])).unwrap();
    assert!(c.subs(&vx, &v, &replacement).unwrap().is_zero());
    assert_eq!(ask(&vx, Fact::Real), Some(true));
    assert_eq!(bela_core::display::to_str(&vx), "v[0]");
}

#[test]
fn projected_cartesian_components_are_differentiation_variables() {
    let c = Context::new();
    let domain = c.intern(Node::Compound(
        Compound::ProductSet,
        vec![c.set_singleton(Compound::Reals); 3].into(),
    ));
    let u = declare(&c, "u", &domain).unwrap().unwrap();
    let x = component(&c, &u, 0).unwrap();
    let y = component(&c, &u, 1).unwrap();
    let direction = vector(&c, ints(&c, [3, 4, 5])).unwrap();
    let projected = expand_components(&c, &dot(&c, &u, &direction).unwrap()).unwrap();
    assert_eq!(c.diff1(&projected, &x).unwrap(), c.int(3));
    assert_eq!(c.diff1(&projected, &y).unwrap(), c.int(4));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, rng_seed: proptest::test_runner::RngSeed::Fixed(528), ..Default::default() })]

    #[test]
    fn spatial_differentials_preserve_the_pairing_under_affine_maps(
        normal in triple(), direction in triple(), shear in -4i64..=4, sign in prop_oneof![Just(1i64), Just(-1i64)],
    ) {
        use bela_core::matrix_data::Matrix;
        let c = Context::new();
        let map = transforms::affine(&c, &Matrix::new(3, 3, ints(&c, [2 * sign, shear, 0]).into_iter()
            .chain(ints(&c, [0, 3, 0])).chain(ints(&c, [0, 0, 1])).collect()), &filled(&c, &c.one(), 3).unwrap()).unwrap();
        let n = transforms::covector(&c, &vector(&c, ints(&c, normal)).unwrap()).unwrap();
        let u = vector(&c, ints(&c, direction)).unwrap();
        let factors = ints(&c, [2 * sign, 3, 1]);
        let scale = scaling::scaling(&c, scaling::Factors::PerAxis(&factors), None, None).unwrap();
        let pairing = dot(&c, &n, &u).unwrap();
        for map in [map, scale] {
            let image = transforms::apply(&c, &map, &n).unwrap();
            prop_assert!(transforms::is_covector(&image));
            prop_assert_eq!(&dot(&c, &image, &transforms::apply(&c, &map, &u).unwrap()).unwrap(), &pairing);
        }
    }
}
