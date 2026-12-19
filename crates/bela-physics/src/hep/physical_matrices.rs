//! Constant physical matrices shared by adapter transports.
use crate::Context;
use crate::matrix_data::Matrix;
pub fn minkowski(ctx: &Context) -> Matrix {
    Matrix::new(
        4,
        4,
        (0..16)
            .map(|i| {
                ctx.integer(if i % 5 != 0 {
                    0
                } else if i == 0 {
                    1
                } else {
                    -1
                })
            })
            .collect(),
    )
}
