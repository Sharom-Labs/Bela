use bela_core::matrix_data::Matrix;
use bela_core::{Context, Result};
#[allow(unused_imports)]
use bela_matrix::prelude::*;

#[test]
fn finite_closed_roots_and_small_dyadics_never_add_a_third_orthonormal_column() -> Result<()> {
    bela_simplify::install();
    bela_evalf::install();
    let c = Context::new();
    let z = c.symbol("z");
    let half = c.rational(1, 2)?;
    for (a, b) in [
        (
            c.pow(&c.rational(3, 4)?, &half)?,
            c.add([z, c.float(-2.5)])?,
        ),
        (c.integer(2), c.float(-2.5)),
    ] {
        let m = Matrix::new(
            2,
            3,
            vec![
                a,
                b,
                c.func(bela_core::Func::Exp, &[half.clone()])?,
                c.integer(-1),
                c.integer(5),
                c.one(),
            ],
        );
        let (q, r) = c.matrix_qr(&m, true).unwrap();
        assert_eq!((q.rows, q.cols, r.rows, r.cols), (2, 2, 2, 3));
        assert!(
            q.data
                .iter()
                .chain(r.data.iter())
                .all(|e| has_no_certificate_atoms(e))
        );
    }
    assert!(bela_core::take_pending_error().is_none());
    Ok(())
}

fn has_no_certificate_atoms(e: &bela_core::Expr) -> bool {
    // Generic symbolic denominators are allowed; no nonfinite literals or
    // certificate-only atoms may leak into the returned factors.
    let text = bela_core::display::srepr(e);
    !text.contains("_qr_fixed_dyadic") && !text.contains("nan")
}
