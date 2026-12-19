//! The result of an `applyfunc` callback (matrices and N-dimensional arrays).
use crate::{Context, Expr};

/// Callback result retains the primitive-versus-symbolic zero comparison.
/// Python False equals integer zero, whereas symbolic false does not.
pub struct Image {
    pub expression: Expr,
    pub equal_zero: bool,
}
impl Image {
    pub fn symbolic(c: &Context, expression: Expr) -> Self {
        let equal_zero = expression == c.zero();
        Self {
            expression,
            equal_zero,
        }
    }
    pub fn boolean(expression: Expr, value: bool) -> Self {
        Self {
            expression,
            equal_zero: !value,
        }
    }
    pub fn float(expression: Expr, value: f64) -> Self {
        Self {
            expression,
            equal_zero: value == 0.0,
        }
    }
    pub fn complex(expression: Expr, value: num_complex::Complex64) -> Self {
        Self {
            expression,
            equal_zero: value.re == 0.0 && value.im == 0.0,
        }
    }
}
