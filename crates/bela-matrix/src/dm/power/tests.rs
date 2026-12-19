use super::*;
use crate::expr::Context;
#[allow(unused_imports)]
use crate::prelude::*;
use proptest::prelude::*;

/// An entry `a*x + b*y + c` (with `I` in the coefficients when
/// `gaussian`), or one of the shapes that turn `prevsimp` off: zero, a
/// lone symbol, a number.
fn entry(c: &Context, gaussian: bool, code: (i8, i8, i8, i8, u8)) -> Expr {
    let (a, b, k, d, shape) = code;
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    match shape % 8 {
        0 => return c.zero(),
        1 => return x,
        2 => return c.int(i64::from(k)),
        _ => {}
    }
    let i_unit = c.special(Special::ImaginaryUnit);
    let int = |v: i8| c.int(i64::from(v));
    let second = if gaussian {
        // (a + d*I)*x*y**2 + (k + b*I): ZZ_I[x, y].
        c.mul_(vec![
            c.add_(vec![int(a), c.mul_(vec![int(d), i_unit.clone()])]),
            x.clone(),
            c.pow_(&y, &c.int(2)),
        ])
    } else {
        c.mul_(vec![
            c.number_rat(num_rational::BigRational::new(b.into(), 3.into())),
            y,
        ])
    };
    let constant = if gaussian {
        c.add_(vec![int(k), c.mul_(vec![int(b), i_unit])])
    } else {
        int(k)
    };
    c.add_(vec![c.mul_(vec![int(a), x]), second, constant])
}

fn matrix(c: &Context, gaussian: bool, n: usize, codes: &[(i8, i8, i8, i8, u8)]) -> Matrix {
    Matrix::new(
        n,
        n,
        codes[..n * n]
            .iter()
            .map(|&code| entry(c, gaussian, code))
            .collect(),
    )
}

fn codes() -> impl Strategy<Value = Vec<(i8, i8, i8, i8, u8)>> {
    prop::collection::vec((-3i8..=3, -3i8..=3, -3i8..=3, -2i8..=2, 0u8..40), 9)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    /// The domain power is the expression algorithm's answer, form and all,
    /// over QQ[x, y] and ZZ_I[x, y], including entries whose `prevsimp`
    /// turns off.
    #[test]
    fn polynomial_power_matches_expression_power(
        codes in codes(),
        gaussian in any::<bool>(),
        n in 2usize..=3,
        e in 2u64..=5,
    ) {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let m = matrix(&c, gaussian, n, &codes);
        let Some(fast) = c.matrix_pow_polynomial(&m, e).unwrap() else {
            // Only matrices of numbers are left to the expression algorithm.
            prop_assert!(m.data.iter().all(|x| x.as_number().is_some()));
            return Ok(());
        };
        let mut prevsimp = vec![true; m.data.len()];
        let slow = c.pow_by_recursion_dotprodsimp(&m, e, &mut prevsimp);
        prop_assert_eq!(fast.data, slow.data);
    }
}

#[test]
fn non_polynomial_entries_keep_the_expression_algorithm() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let one = c.one();
    for odd in [
        c.div_(&one, &x),
        c.func(crate::expr::Func::Sin, std::slice::from_ref(&x))
            .unwrap(),
        c.sqrt(&c.int(2)).unwrap(),
        c.pow_(&c.int(2), &x),
    ] {
        let m = Matrix::new(2, 2, vec![x.clone(), odd, one.clone(), x.clone()]);
        assert!(
            c.matrix_pow_polynomial(&m, 3).unwrap().is_none(),
            "{:?}",
            m.data[1]
        );
    }
}

/// Check the expanded answer over Gaussian integers, including cancellation
/// between negative real and imaginary coefficients at adjacent exponents.
#[test]
fn dense_gaussian_polynomial_power_matches_expression_arithmetic() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let i_unit = c.special(Special::ImaginaryUnit);
    let data = (0..4)
        .map(|k| {
            c.add_(
                (0..20)
                    .map(|j| {
                        let re = c.int((j * j + 3 * k + 1) % 13 - 6);
                        let im = c.mul_(vec![c.int((3 * j + k + 2) % 11 - 5), i_unit.clone()]);
                        c.mul_(vec![c.add_(vec![re, im]), c.pow_(&x, &c.int(j))])
                    })
                    .collect(),
            )
        })
        .collect();
    let m = Matrix::new(2, 2, data);
    let fast = c.matrix_pow_polynomial(&m, 2).unwrap().unwrap();
    let mut prevsimp = vec![true; 4];
    let expanded = c.pow_by_recursion_dotprodsimp(&m, 2, &mut prevsimp);
    assert_eq!(fast.data, expanded.data);
}
