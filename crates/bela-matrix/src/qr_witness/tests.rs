use super::*;
use crate::expr::Context;
#[test]
fn exact_nonzero_constant_products_certify_prefixes() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let gamma = c.intern(Node::Special(Special::EulerGamma));
    let x = c.symbol("x");
    let m = Matrix::new(
        2,
        3,
        vec![
            c.integer(5),
            c.integer(5),
            c.integer(2),
            c.pow_(&gamma, &c.integer(-2)),
            c.zero(),
            x,
        ],
    );
    assert!(c.matrix_qr_minor_witness(&m, &[0]));
    assert!(c.matrix_qr_minor_witness(&m, &[0, 1]));
    assert!(c.matrix_qr_column_defined_witness(&m, 2));
    let pi = c.intern(Node::Special(Special::Pi));
    let odd = c.symbol_with("o", &[(Fact::Odd, true)]).unwrap();
    let real = c.symbol_with("r", &[(Fact::Real, true)]).unwrap();
    let z = c.symbol("z");
    let m = Matrix::new(
        2,
        3,
        vec![
            c.integer(3),
            odd,
            c.pow_(&z, &c.integer(3)),
            c.mul_(vec![c.integer(2), real]),
            pi,
            c.zero(),
        ],
    );
    assert!(c.matrix_qr_minor_witness(&m, &[0, 1]));
    assert!(c.matrix_qr_column_defined_witness(&m, 2));
}

#[test]
fn defined_columns_do_not_certify_rank_or_zero_base_powers() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let m = Matrix::new(2, 2, vec![x.clone(), x.clone(), x.clone(), x.clone()]);
    assert!(c.matrix_qr_column_defined_witness(&m, 0));
    assert!(!c.matrix_qr_minor_witness(&m, &[0, 1]));
    for value in [
        c.zoo(),
        c.intern(Node::Pow([c.zero(), x.clone()])),
        c.func_(Func::Gamma, vec![x.clone()]),
        c.symbol_with("w", &[(Fact::Finite, false)]).unwrap(),
        c.symbol_with("v", &[(Fact::Commutative, false)]).unwrap(),
        c.intern(Node::Pow([
            c.symbol_with("z", &[(Fact::Zero, true)]).unwrap(),
            x.clone(),
        ])),
    ] {
        let m = Matrix::new(2, 1, vec![c.one(), value]);
        assert!(!c.matrix_qr_column_defined_witness(&m, 0));
    }
}

#[test]
fn closed_positive_roots_and_small_dyadics_have_exact_prefixes() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let z = c.symbol("z");
    let a = c.pow_(&c.rational(3, 4).unwrap(), &c.rational(1, 2).unwrap());
    let b = c.add_(vec![z, c.float(-2.5)]);
    let m = Matrix::new(
        2,
        3,
        vec![
            a,
            b,
            c.exp_(&c.rational(1, 2).unwrap()).unwrap(),
            c.integer(-1),
            c.integer(5),
            c.one(),
        ],
    );
    assert!(c.matrix_qr_minor_witness(&m, &[0]));
    assert!(c.matrix_qr_minor_witness(&m, &[0, 1]));
    // The full-span path already accepts directly known finite columns.
    assert!(
        m.column(2)
            .data
            .iter()
            .all(|e| ask(e, Fact::Finite) == Some(true))
    );
    let minimum = Matrix::new(
        2,
        3,
        vec![
            c.integer(2),
            c.float(-2.5),
            m.get(0, 2).clone(),
            c.integer(-1),
            c.integer(5),
            c.one(),
        ],
    );
    assert!(c.matrix_qr_minor_witness(&minimum, &[0, 1]));
    // A real coordinate varying under a square root is not a closed
    // positive constant: branch-sensitive sampling remains ineligible.
    let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
    let branch = c.pow_(&x, &c.rational(1, 2).unwrap());
    let branch = Matrix::new(2, 2, vec![branch, c.float(-2.5), c.one(), c.one()]);
    assert!(!c.matrix_qr_minor_witness(&branch, &[0, 1]));
    assert!(crate::take_pending_error().is_none());
}

#[test]
fn fixed_dyadics_certify_without_rounding_or_materializing_exponents() {
    crate::test_support::install_subsystems();
    use crate::number::Float;
    use bela_mp::Rnd;
    let c = Context::new();
    let tiny = c.number(Number::Float(
        Float::from_mpf(
            bela_mp::mpf::from_man_exp(1.into(), -2_000_000_000_000_i64, 103, Rnd::Nearest),
            103,
        )
        .unwrap(),
    ));
    let x = c.symbol("x");
    let r = c.symbol_with("r", &[(Fact::Positive, true)]).unwrap();
    let m = Matrix::new(
        2,
        2,
        vec![
            tiny.clone(),
            c.pow_(&c.integer(4), &r),
            c.pow_(&x, &c.integer(2)),
            c.mul_(vec![c.rational(1, 4).unwrap(), r]),
        ],
    );
    assert!(c.matrix_qr_minor_witness(&m, &[0]));
    assert!(c.matrix_qr_minor_witness(&m, &[0, 1]));
    let mut exact = m.clone();
    exact.data[0] = c.one();
    // This extension must not relax the old Float-free growth budget.
    assert!(!c.matrix_qr_minor_witness(&exact, &[0, 1]));
    let dependent = Matrix::new(2, 2, vec![tiny.clone(), tiny.clone(), c.one(), c.one()]);
    assert!(!c.matrix_qr_minor_witness(&dependent, &[0, 1]));
    let rounded = Matrix::new(
        2,
        2,
        vec![c.float(0.1), c.float(0.2), c.float(0.3), c.float(0.6)],
    );
    assert!(!c.matrix_qr_minor_witness(&rounded, &[0, 1]));
    let branch = c.sub_(&c.func_(Func::Abs, vec![x.clone()]), &x);
    let branch = Matrix::new(
        2,
        2,
        vec![
            c.mul_(vec![tiny.clone(), branch]),
            c.zero(),
            c.zero(),
            c.one(),
        ],
    );
    assert!(!c.matrix_qr_minor_witness(&branch, &[0, 1]));
    for invalid in [
        c.nan(),
        c.zoo(),
        c.symbol_with("w", &[(Fact::Finite, false)]).unwrap(),
    ] {
        assert!(!c.matrix_qr_minor_witness(&Matrix::new(2, 1, vec![tiny.clone(), invalid]), &[0]));
    }
    assert!(crate::take_pending_error().is_none());
}

#[test]
fn constant_products_never_certify_sums_or_branch_sensitive_rank() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let pi = c.intern(Node::Special(Special::Pi));
    assert!(exact_constant_nonzero(&c.pow_(&pi, &c.integer(-3))));
    assert!(!exact_constant_nonzero(
        &c.add_(vec![pi.clone(), c.integer(-3)])
    ));
    assert!(!exact_constant_nonzero(&c.zero()));
    let x = c.symbol_with("x", &[(Fact::Real, true)]).unwrap();
    let difference = c.add_(vec![c.func_(Func::Abs, vec![x.clone()]), c.neg_(&x)]);
    let m = Matrix::new(
        2,
        2,
        vec![c.mul_(vec![pi, difference]), c.zero(), c.zero(), c.one()],
    );
    // Nonzero at x=-1, but zero on the entire positive half line.
    assert!(!c.matrix_qr_minor_witness(&m, &[0, 1]));
}

#[test]
fn symbol_free_complex_minors_use_exact_components() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let cosine = c.func_(Func::Cos, vec![c.integer(2)]);
    let m = Matrix::new(
        3,
        3,
        vec![
            cosine,
            c.zero(),
            c.integer(5),
            c.integer(-1),
            c.mul_(vec![c.integer(-2), c.imaginary_unit()]),
            c.zero(),
            c.one(),
            c.integer(12),
            c.integer(5),
        ],
    );
    // Prefix minors: -1, -12+2I, and -60+10I*(1-cos(2)).
    // Their exact rational components certify all three nonzero values.
    for columns in [&[0][..], &[0, 1][..], &[0, 1, 2][..]] {
        assert!(c.matrix_qr_minor_witness(&m, columns));
    }
}

#[test]
fn constant_functions_are_not_independent_sampled_variables() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let cosine = c.func_(Func::Cos, vec![c.integer(2)]);
    let m = Matrix::new(2, 2, vec![cosine.clone(), cosine, c.one(), c.one()]);
    assert!(!c.matrix_qr_minor_witness(&m, &[0, 1]));
}

#[test]
fn constant_poles_cannot_hide_outside_the_selected_minor() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let pole = c.div_(&c.one(), &c.zero());
    let m = Matrix::new(2, 2, vec![c.one(), pole, c.zero(), c.one()]);
    assert!(!c.matrix_qr_minor_witness(&m, &[0, 1]));
}

#[test]
fn constant_minor_ignores_a_defined_transcendental_entry() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let m = Matrix::new(
        3,
        3,
        vec![
            c.integer(0),
            c.integer(5),
            c.integer(0),
            c.integer(17),
            c.div_(&c.intern(Node::Special(Special::Pi)), &x),
            c.integer(5),
            c.integer(2),
            c.integer(1),
            c.integer(1),
        ],
    );
    assert!(c.matrix_qr_minor_witness(&m, &[0, 1, 2]));
    assert!(c.matrix_qr_minor_witness(&m, &[0, 1]));
}
#[test]
fn assumption_forced_zero_cannot_be_a_pivot() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let z = c.symbol_with("z", &[(Fact::Zero, true)]).unwrap();
    let m = Matrix::new(2, 2, vec![z, c.zero(), c.zero(), c.one()]);
    assert!(!c.matrix_qr_minor_witness(&m, &[0, 1]));
}

#[test]
fn shared_numeric_growth_is_rejected_before_substitution() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let mut large = c.integer(2);
    for _ in 0..12 {
        large = c.intern(Node::Mul(vec![large; 16].into_boxed_slice()));
    }
    let m = Matrix::new(2, 2, vec![large, x, c.one(), c.zero()]);
    assert!(!c.matrix_qr_minor_witness(&m, &[0, 1]));
}

#[test]
fn unreduced_zero_is_rejected_and_fixed_float_is_not_rounded() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let zero = c.number(Number::rational_unreduced(Integer::ZERO, Integer::Small(3)));
    let m = Matrix::new(2, 2, vec![zero, c.zero(), x.clone(), c.one()]);
    assert!(!c.matrix_qr_minor_witness(&m, &[0, 1]));
    let value = c.number(Number::float(0.1).unwrap());
    let m = Matrix::new(2, 2, vec![value, c.one(), x, c.zero()]);
    // The determinant is exactly -x, independently of the Float.
    assert!(c.matrix_qr_minor_witness(&m, &[0, 1]));
}

#[test]
fn composite_exponents_are_rejected_before_eager_evaluation() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let power = c.intern(Node::Mul(vec![x.clone(); 16].into_boxed_slice()));
    let power = c.intern(Node::Mul(vec![power; 16].into_boxed_slice()));
    let value = c.intern(Node::Pow([x.clone(), power]));
    let m = Matrix::new(2, 2, vec![value.clone(), value, x, c.one()]);
    assert!(!c.matrix_qr_minor_witness(&m, &[0, 1]));
}

#[test]
fn dependent_columns_and_explicit_poles_cannot_certify() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let m = Matrix::new(2, 2, vec![c.integer(0), c.integer(0), x.clone(), x]);
    assert!(!c.matrix_qr_minor_witness(&m, &[0, 1]));
    let m = Matrix::new(
        2,
        2,
        vec![c.zoo(), c.integer(1), c.integer(1), c.integer(0)],
    );
    assert!(!c.matrix_qr_minor_witness(&m, &[0, 1]));
}
