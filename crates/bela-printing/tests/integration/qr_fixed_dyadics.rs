use bela_core::assume::Fact;
use bela_core::matrix_data::Matrix;
use bela_core::number::{Float, Number};
use bela_core::{Context, Result};
#[allow(unused_imports)]
use bela_matrix::prelude::*;
use bela_mp::mpf::{self as mp, Rnd};

#[test]
fn astronomical_fixed_dyadics_do_not_need_rationalized_norms() -> Result<()> {
    let c = Context::new();
    let value = |s| {
        c.number(Number::Float(
            Float::from_mpf(mp::from_str(s, 103, Rnd::Nearest).unwrap(), 103).unwrap(),
        ))
    };
    let tiny = c.pow(&value("1e-20"), &value("2.0e+10"))?;
    let r = c.symbol_with("r", &[(Fact::Real, true)])?;
    let x = c.symbol("x");
    let m = Matrix::new(
        2,
        2,
        vec![
            tiny,
            c.pow(&c.integer(4), &r)?,
            c.pow(&x, &c.integer(2))?,
            c.div(&r, &c.integer(4))?,
        ],
    );
    let (q, r) = c.matrix_qr(&m, true).unwrap();
    assert_eq!((q.rows, q.cols, r.rows, r.cols), (2, 2, 2, 2));
    for e in q.data.iter().chain(r.data.iter()) {
        assert!(!bela_core::display::srepr(e).contains("_qr_fixed_dyadic"));
    }
    assert!(bela_core::take_pending_error().is_none());
    Ok(())
}
