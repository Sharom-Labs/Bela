//! The names of the methods, in the only place where they are written.
//!
//! The first four are SymPy's ([`bela_ode::pde::PDE_ALLHINTS`]). The others
//! are provisional.

/// Linear and quasilinear equations of the first order.
pub const CHARACTERISTICS: &str = "1st_quasilinear_characteristics";
/// Nonlinear equations of the first order.
pub const COMPLETE_INTEGRAL: &str = "1st_nonlinear_complete_integral";
/// Linear equations with constant coefficients and a factored operator.
pub const FACTORED: &str = "nth_linear_constant_coeff_factored";

/// Linear equations of the second order for a derivative of the function.
pub const REDUCED: &str = "2nd_linear_reduction_of_order";
/// Heat, wave, and Laplace equations with conditions at the two ends of an
/// interval.
pub const SEPARATED: &str = "2nd_linear_constant_coeff_separation";

/// The methods SymPy does not have, most preferred first.
pub const OWN: &[&str] = &[
    CHARACTERISTICS,
    COMPLETE_INTEGRAL,
    FACTORED,
    REDUCED,
    SEPARATED,
];
