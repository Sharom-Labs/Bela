//! Exact recognition of two profiles whose features can lie between all of
//! a numerical method's sample points.

use crate::{Context, Expr, Func, Node, Number, Special};

/// `exp(-scale*(x-center)^2)` or `height/(1+scale*(x-center)^2)`, with
/// positive scale and height. Exact recognition requires rational values;
/// sample placement can also use binary Float parameters.
#[doc(hidden)]
pub struct QuadraticPeak {
    pub center: Expr,
    pub scale: Expr,
    pub height: Expr,
    pub gaussian: bool,
}

fn parameter(x: &Expr, sample_only: bool) -> bool {
    match x.as_number() {
        Some(Number::Integer(_) | Number::Rational(_)) => true,
        Some(Number::Float(_)) => sample_only,
        _ => false,
    }
}

fn signed_square(
    c: &Context,
    expr: &Expr,
    x: &Expr,
    negative: bool,
    sample_only: bool,
) -> Option<(Expr, Expr)> {
    let (scalar, power) = if sample_only {
        c.as_coeff_mul(expr)
    } else {
        c.as_coeff_mul_rational(expr)
    };
    let Node::Pow([base, degree]) = power.node() else {
        return None;
    };
    if degree != &c.int(2) {
        return None;
    }
    let scalar = if negative { scalar.neg() } else { scalar };
    let scale = scalar.expr(c);
    if !parameter(&scale, sample_only) || !scale.as_number()?.is_positive() {
        return None;
    }
    let [slope, offset]: [Expr; 2] = c
        .linear_coeffs(base, std::slice::from_ref(x))?
        .try_into()
        .ok()?;
    if !parameter(&slope, sample_only) || slope.is_zero() || !parameter(&offset, sample_only) {
        return None;
    }
    let center = c.div_(&c.neg_(&offset), &slope);
    let scale = c.mul_(vec![scale, slope.clone(), slope]);
    Some((center, scale))
}

impl QuadraticPeak {
    #[doc(hidden)]
    pub fn recognize_exact(c: &Context, e: &Expr, x: &Expr) -> Option<Self> {
        Self::recognize(c, e, x, false)
    }

    pub fn recognize_for_sampling(c: &Context, e: &Expr, x: &Expr) -> Option<Self> {
        Self::recognize(c, e, x, true)
    }

    fn recognize(c: &Context, e: &Expr, x: &Expr, sample_only: bool) -> Option<Self> {
        let (square, denominator) = match e.node() {
            Node::Func(Func::Exp, args) => (&args[0], None),
            Node::Pow([base, arg]) if matches!(base.node(), Node::Special(Special::E)) => {
                (arg, None)
            }
            Node::Pow([base, degree]) if degree == &c.int(-1) => {
                let Node::Add(terms) = base.node() else {
                    return None;
                };
                let [a, b] = &terms[..] else { return None };
                let (constant, square) = if parameter(a, sample_only) {
                    (a, b)
                } else {
                    (b, a)
                };
                if !parameter(constant, sample_only) || !constant.as_number()?.is_positive() {
                    return None;
                }
                (square, Some(constant))
            }
            _ => return None,
        };
        let (center, mut scale) = signed_square(c, square, x, denominator.is_none(), sample_only)?;
        let mut height = c.one();
        if let Some(denominator) = denominator {
            scale = c.div_(&scale, denominator);
            height = c.div_(&height, denominator);
        }
        Some(Self {
            center,
            scale,
            height,
            gaussian: denominator.is_none(),
        })
    }
}
