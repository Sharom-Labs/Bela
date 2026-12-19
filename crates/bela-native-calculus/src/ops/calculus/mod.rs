//! Calculus: limits and series (`sympy.series`), and the analysis
//! functions of `sympy.calculus` (singularities, monotonicity, domains,
//! ranges, extrema, periods, finite differences).

pub mod derivative;
pub mod euler;
pub mod series;
pub mod util;

pub use derivative::option;
pub use derivative::{
    BOOLEAN_DIFF, DIFF, EXPR_DIFF, QUATERNION_DIFF, derivative_dispatch, derivative_new,
    variable_counts,
};
pub use euler::{EULER_EQUATIONS, IS_CONVEX, RESIDUE};

pub use series::{
    EXPR_AS_LEADING_TERM, EXPR_LEADTERM, EXPR_LIMIT, EXPR_SERIES, GRUNTZ, LIMIT, SERIES,
};
pub use util::{
    APPLY_FINITE_DIFF, CONTINUOUS_DOMAIN, FINITE_DIFF_WEIGHTS, FUNCTION_RANGE, IS_DECREASING,
    IS_INCREASING, IS_MONOTONIC, IS_STRICTLY_DECREASING, IS_STRICTLY_INCREASING, LCIM, MAXIMUM,
    MINIMUM, NOT_EMPTY_IN, PERIODICITY, SINGULARITIES, STATIONARY_POINTS,
};

// prep-N12: derivative preparation and jobs belong with their operation.
pub mod parallel;
