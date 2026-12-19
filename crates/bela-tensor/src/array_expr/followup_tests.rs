//! Root regressions: original axes, scalar entries, and matrix composition.
#[allow(unused_imports)]
use crate::prelude::*;

use super::*;
use crate::{Context, Expr};
use bela_matrices::expressions as mx;

fn matrix(ctx: &Context, name: &str, rows: i64, cols: i64) -> Expr {
    mx::matexpr::symbol(ctx, &ctx.symbol(name), &ctx.int(rows), &ctx.int(cols)).unwrap()
}

#[test]
fn rectangular_diagonal_uses_inner_axis_coordinates() {
    let ctx = Context::new();
    let a = elements::array_symbol(&ctx, &ctx.symbol("P"), vec![ctx.int(2), ctx.int(3)]).unwrap();
    let b = elements::array_symbol(&ctx, &ctx.symbol("Q"), vec![ctx.int(3), ctx.int(2)]).unwrap();
    let tp = product::new(&ctx, vec![a.clone(), b.clone()], false).unwrap();
    let expr = diagonal::new(&ctx, &tp, vec![vec![1, 2]], false, false).unwrap();
    let (i, j, k) = (ctx.symbol("i"), ctx.symbol("j"), ctx.symbol("k"));
    let got =
        to_indexed::convert_array_to_indexed(&expr, vec![i.clone(), j.clone(), k.clone()]).unwrap();
    let left = elements::array_element(&ctx, &a, vec![i, k.clone()]).unwrap();
    let right = elements::array_element(&ctx, &b, vec![k, j]).unwrap();
    assert_eq!(got, ctx.mul([left, right]).unwrap());
}

#[test]
fn composite_matrix_power_contracts_before_conversion() {
    let ctx = Context::new();
    let m = matrix(&ctx, "P", 3, 3);
    let transposed = mx::transpose::transpose(&ctx, &m);
    let square = mx::matpow::new(&ctx, &transposed, &ctx.int(2)).unwrap();
    let got = from_matrix::convert_matrix_to_array(&square).unwrap();
    let tp = product::tensor_product(&ctx, vec![m.clone(), m]).unwrap();
    assert_eq!(
        got,
        contraction::contraction(&ctx, &tp, vec![vec![0, 3]]).unwrap()
    );
    assert_eq!(
        shape::known_shape(&got).unwrap(),
        vec![ctx.int(3), ctx.int(3)]
    );
}

#[test]
fn fractional_matrix_power_is_not_an_entrywise_power() {
    let ctx = Context::new();
    let exponent = ctx.rational(1, 2).unwrap();
    let m = matrix(&ctx, "P", 2, 2);
    let power = mx::matpow::new(&ctx, &m, &exponent).unwrap();
    assert_eq!(from_matrix::convert_matrix_to_array(&power).unwrap(), power);
    let scalar = matrix(&ctx, "S", 1, 1);
    let power = mx::matpow::new(&ctx, &scalar, &exponent).unwrap();
    assert!(is(
        &from_matrix::convert_matrix_to_array(&power).unwrap(),
        A::ArrayElementwiseApplyFunc
    ));
}

#[test]
fn scalar_add_roundtrip_and_scalar_arrayadd_validation() {
    let ctx = Context::new();
    let m = matrix(&ctx, "P", 2, 2);
    let trace = mx::trace::new(&ctx, &m).unwrap();
    let expr = ctx
        .add([trace, ctx.symbol("coefficient"), ctx.int(2)])
        .unwrap();
    let converted = from_matrix::convert_matrix_to_array(&expr).unwrap();
    assert_ne!(expr, converted);
    assert_eq!(
        to_matrix::convert_array_to_matrix(&converted).unwrap(),
        Some(expr)
    );
    assert!(add::new(&ctx, vec![ctx.symbol("u"), ctx.symbol("v")], false).is_err());
    assert_eq!(
        add::array_add(&ctx, vec![ctx.int(2), ctx.int(3)]).unwrap(),
        ctx.int(5)
    );
    let foreign = Context::new();
    assert!(matches!(
        add::scalar_add(&ctx.one(), &foreign.one(), true),
        Err(crate::Error::ContextMismatch)
    ));
}

#[test]
fn scalar_arithmetic_wrappers_recurse_without_reinterpreting_plain_scalars() {
    let ctx = Context::new();
    let matrix = matrix(&ctx, "P", 2, 2);
    let trace = mx::trace::new(&ctx, &matrix).unwrap();
    let contraction = contraction::contraction(&ctx, &matrix, vec![vec![0, 1]]).unwrap();
    let parameter = ctx.symbol("parameter");
    let scalar = add::array_add(
        &ctx,
        vec![contraction.clone(), contraction.clone(), parameter.clone()],
    )
    .unwrap();
    assert_eq!(
        to_matrix::convert_array_to_matrix(&scalar).unwrap(),
        Some(
            ctx.add([ctx.mul([ctx.int(2), trace.clone()]).unwrap(), parameter])
                .unwrap()
        )
    );
    let power = ctx.pow(&contraction, &ctx.int(2)).unwrap();
    assert_eq!(
        to_matrix::convert_array_to_matrix(&power).unwrap(),
        Some(ctx.pow(&trace, &ctx.int(2)).unwrap())
    );
    let indexed = to_indexed::convert_array_to_indexed(&scalar, vec![]).unwrap();
    assert!(!utils::contains_array_operation(&indexed));
    let indexed = to_indexed::convert_array_to_indexed(&power, vec![]).unwrap();
    assert!(!utils::contains_array_operation(&indexed));
    let plain = ctx.mul([ctx.symbol("a"), ctx.symbol("b")]).unwrap();
    assert_eq!(
        to_matrix::convert_array_to_matrix(&plain).unwrap(),
        Some(plain)
    );
}

#[test]
fn trivial_dims_record_original_axes_after_recursive_reduction() {
    let ctx = Context::new();
    let scalar = matrix(&ctx, "S", 1, 1);
    let vector = matrix(&ctx, "v", 4, 1);
    let tp = product::new(&ctx, vec![scalar.clone(), vector.clone()], false).unwrap();
    let (reduced, removed) = to_matrix::trivial::remove_trivial_dims(&tp).unwrap();
    assert_eq!(removed, vec![0, 1]);
    assert_eq!(reduced, mx::ops::mul(&vector, &scalar).unwrap());
    let inner = product::new(
        &ctx,
        vec![
            vector.clone(),
            mx::special::identity(&ctx, &ctx.one()).unwrap(),
        ],
        false,
    )
    .unwrap();
    let nested = product::new(&ctx, vec![scalar, inner], false).unwrap();
    let (reduced, removed) = to_matrix::trivial::remove_trivial_dims(&nested).unwrap();
    let original = shape::known_shape(&nested).unwrap();
    let kept: Vec<_> = original
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !removed.contains(i))
        .map(|(_, size)| size)
        .collect();
    assert_eq!(shape::known_shape(&reduced).unwrap(), kept);
}

#[test]
fn diagonal_of_scalar_function_keeps_original_removed_axes() {
    let ctx = Context::new();
    let scalar = matrix(&ctx, "S", 1, 1);
    let vector = matrix(&ctx, "v", 4, 1);
    let d = ctx.dummy(Some("d"), &[], None).unwrap();
    let function = ctx
        .lambda1(
            &d,
            &ctx.func(crate::Func::Exp, std::slice::from_ref(&d))
                .unwrap(),
        )
        .unwrap();
    let applied = elements::elementwise_apply(&ctx, &function, &scalar).unwrap();
    let tp = product::new(
        &ctx,
        vec![applied, scalar.clone(), vector.clone(), scalar.clone()],
        false,
    )
    .unwrap();
    let expr = diagonal::new(&ctx, &tp, vec![vec![0, 2, 6], vec![1, 3, 7]], false, false).unwrap();
    let (actual, removed) = to_matrix::trivial::remove_trivial_dims(&expr).unwrap();
    let entry = mx::matexpr::element(&ctx, &scalar, &ctx.zero(), &ctx.zero()).unwrap();
    let coefficient = ctx.func(crate::Func::Exp, &[entry]).unwrap();
    let square = mx::matpow::new(&ctx, &scalar, &ctx.int(2)).unwrap();
    let expected = mx::ops::mul(&coefficient, &mx::ops::mul(&vector, &square).unwrap()).unwrap();
    assert_eq!(
        (actual, removed),
        (expected, vec![2, 3]),
        "input {expr}, shape {:?}, inner {:?}",
        shape::known_shape(&expr),
        to_matrix::trivial::remove_trivial_dims(&tp)
    );
}

#[test]
fn scalar_function_conversion_uses_held_matrix_entry() {
    let ctx = Context::new();
    let x = matrix(&ctx, "v", 3, 1);
    let y = matrix(&ctx, "w", 3, 1);
    let product = mx::ops::mul(&mx::transpose::transpose(&ctx, &x), &y).unwrap();
    let d = ctx.dummy(Some("d"), &[], None).unwrap();
    let function = ctx
        .lambda1(
            &d,
            &ctx.func(crate::Func::Sin, std::slice::from_ref(&d))
                .unwrap(),
        )
        .unwrap();
    let expr = elements::apply_func(&ctx, &function, &product).unwrap();
    let entry = mx::matexpr::element(&ctx, &product, &ctx.zero(), &ctx.zero()).unwrap();
    assert_eq!(
        to_matrix::convert_array_to_matrix(&expr).unwrap(),
        Some(ctx.func(crate::Func::Sin, &[entry]).unwrap())
    );
}

#[test]
fn nonpairwise_links_are_not_silently_erased() {
    assert!(utils::contraction_links(&[2, 2, 2], &[vec![0, 2, 4]]).is_err());
    let links = utils::contraction_links(&[2, 2], &[vec![1, 2]]).unwrap();
    assert_eq!(links[&0][&1], (1, 0));
}

#[test]
fn scalar_matrix_derivative_discards_shaped_zero_terms() {
    let ctx = Context::new();
    let x = matrix(&ctx, "P", 2, 2);
    let y = matrix(&ctx, "Q", 2, 2);
    let expr = mx::matadd::new_evaluated(&ctx, vec![x, y.clone()]).unwrap();
    let index = ctx.symbol("index");
    let entry = mx::matexpr::element(&ctx, &y, &index, &ctx.zero()).unwrap();
    let expected = mx::special::unit(&ctx, &ctx.int(2), &ctx.int(2), &index, &ctx.zero());
    assert_eq!(
        mx::derivative::eval_derivative(&expr, &entry).unwrap(),
        Some(expected)
    );
}
