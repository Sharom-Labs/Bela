//! Reviewed in-tree rule pack for native scalar `dsolve`.  The dialect does
//! not dispatch through this registry. Order is explicit, first match wins.

mod linear_normal;
mod rank_one;
mod separable;

use self::linear_normal::{
    second_order_bessel_forced, second_order_elementary_basis, second_order_monic_constant,
    second_order_normal_form, second_order_power_chart, second_order_reduction,
    second_order_reduction_ivp,
};
use bela_core::{Context, Expr, Result};
use bela_ode::ode::OdeOpts;
use bela_ode::ode::{dsolve, impulse_native, separable_native, series};

/// In-tree trusted pack; implementation order is the listed order within a phase.
pub const PACK_ID: &str = "sympy_bela.ode.linear2";
pub const PACK_VERSION: u16 = 1;
pub const OWNING_OPERATION: &str = "dsolve_native";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    BeforeDefault,
    AfterDefaultNotImplemented,
    RequestedJet,
    InitialValue,
}

pub struct OdeRule<S> {
    pub id: &'static str,
    pub version: u16,
    pub phase: Phase,
    pub pattern: &'static str,
    pub conditions: &'static str,
    pub checker: &'static str,
    pub fixtures: &'static str,
    pub budget: &'static str,
    pub fixture_source: &'static str,
    solve: S,
}

pub type ExactSolver = fn(&Context, &Expr, Option<&Expr>) -> Result<Option<Expr>>;
pub type JetSolver = fn(&Context, &Expr, Option<&Expr>, &OdeOpts) -> Result<Option<Expr>>;

/// Host allowlist, reserved to the solver crate. `id` is also the trace ID.
pub const INHOMOGENEOUS_SECOND_ORDER: &[OdeRule<ExactSolver>] = &[
    OdeRule {
        id: "ode.linear2.normal_form",
        version: 1,
        phase: Phase::BeforeDefault,
        pattern: "a2*y'' + a1*y' + a0*y = b",
        conditions: "regular local interval, b != 0, verified gauge primitive, constant normal-form potential",
        checker: "ode.original_residual.v1",
        fixtures: "tests/py/solvers/ode/test_native_linear_normal.py",
        budget: "one gauge, at most seven polynomial coefficient steps or two variation integrals",
        fixture_source: "in-tree analytical fixtures and Abbasi class replay",
        solve: second_order_normal_form,
    },
    OdeRule {
        id: "ode.linear2.reduction_of_order",
        version: 1,
        phase: Phase::BeforeDefault,
        pattern: "a2*y'' + a1*y' + a0*y = b with a known homogeneous solution",
        conditions: "regular local interval with a2 and the witnessed homogeneous solution nonzero",
        checker: "ode.original_residual.v1",
        fixtures: "tests/py/solvers/ode/test_native_linear_normal.py",
        budget: "bounded elementary basis catalogue, one verified integrating factor",
        fixture_source: "in-tree analytical fixtures and Abbasi class replay",
        solve: second_order_reduction,
    },
];

pub fn solve(c: &Context, eq: &Expr, func: Option<&Expr>) -> Option<(&'static str, Expr)> {
    dispatch(INHOMOGENEOUS_SECOND_ORDER, c, eq, func)
}

fn dispatch(
    rules: &[OdeRule<ExactSolver>],
    c: &Context,
    eq: &Expr,
    func: Option<&Expr>,
) -> Option<(&'static str, Expr)> {
    for rule in rules {
        if let Ok(Some(solution)) = (rule.solve)(c, eq, func) {
            return Some((rule.id, solution));
        }
    }
    None
}

/// Run only after the legacy default fails so its successful results retain
/// their existing presentation. Only native default dispatch calls this.
pub const DEFAULT_FALLBACK: &[OdeRule<ExactSolver>] = &[
    OdeRule {
        id: "ode.linear2.monomial_bessel_forcing",
        version: 1,
        phase: Phase::AfterDefaultNotImplemented,
        pattern: "y'' + b/x*y' + A*x^k*y = r(x)",
        conditions: "x>0 locally; rational b, A>0, rational k>-2 and k!=0; nonzero forcing",
        checker: "ode.original_bessel_wronskian_residual.v1",
        fixtures: "tests/py/solvers/ode/test_native_bessel_forcing.py",
        budget: "one monomial chart and two quadratures",
        fixture_source: "Abbasi October 2025 rows 1818 and 2410",
        solve: second_order_bessel_forced,
    },
    OdeRule {
        id: "ode.linear2.monic_constant",
        version: 1,
        phase: Phase::AfterDefaultNotImplemented,
        pattern: "a2*y'' + a1*y' + a0*y = b",
        conditions: "regular local interval, b != 0, a1/a2 and a0/a2 constant",
        checker: "ode.original_residual.v1",
        fixtures: "tests/py/solvers/ode/test_native_linear_normal.py",
        budget: "one monic normalization, one coefficient match and one variation attempt",
        fixture_source: "Abbasi October 2025 rows 346, 882 and 1810",
        solve: second_order_monic_constant,
    },
    OdeRule {
        id: "ode.linear2.power_chart",
        version: 1,
        phase: Phase::AfterDefaultNotImplemented,
        pattern: "a2*y'' + a1*y' + a0*y = b after z=x^m",
        conditions: "a2 and z' nonzero locally; the first derivative vanishes in z; negative rational potential and polynomial forcing",
        checker: "ode.original_residual.v1",
        fixtures: "tests/py/solvers/ode/test_native_linear_normal.py",
        budget: "two monomial coordinates, degree at most ten",
        fixture_source: "Abbasi October 2025 row 1822",
        solve: second_order_power_chart,
    },
    OdeRule {
        id: "ode.linear_symmetry.elementary_basis",
        version: 1,
        phase: Phase::AfterDefaultNotImplemented,
        pattern: "homogeneous linear second-order ODE with an elementary product basis",
        conditions: "regular local interval on the positive chart; both witnessed modes solve the original equation; their ratio is a nonconstant elementary coordinate",
        checker: "ode.original_residual.v1",
        fixtures: "tests/py/solvers/ode/test_native_linear_normal.py",
        budget: "at most three gauges and three coordinates",
        fixture_source: "Abbasi October 2025 rows 1752, 1776 and 1782",
        solve: second_order_elementary_basis,
    },
];

pub fn solve_fallback(c: &Context, eq: &Expr, func: Option<&Expr>) -> Option<(&'static str, Expr)> {
    dispatch(DEFAULT_FALLBACK, c, eq, func)
}

pub const FORCED_JET: OdeRule<JetSolver> = OdeRule {
    id: "ode.linear2.forced_jet",
    version: 2,
    phase: Phase::RequestedJet,
    pattern: "a2*y'' + a1*y' + a0*y = b at an ordinary or regular singular point",
    conditions: "explicit series hint; analytic normalized coefficients and forcing; no forced resonance; supported same-centre initial data only",
    checker: "ode.original_formal_jet.v1",
    fixtures: "tests/py/solvers/ode/test_native_linear_normal.py",
    budget: "3–12 Taylor coefficients and at most two homogeneous Frobenius branches",
    fixture_source: "in-tree analytical fixtures and Abbasi class replay",
    solve: series::forced_second_order_jet,
};

/// The scalar separable pack is independent of the second-order pack.
pub const SEPARABLE_PACK_ID: &str = "sympy_bela.ode.separable";
pub const SEPARABLE_PACK_VERSION: u16 = 1;

pub const SEPARABLE_QUADRATURE: OdeRule<JetSolver> = OdeRule {
    id: "ode.separable.original_coordinates",
    version: SEPARABLE_PACK_VERSION,
    phase: Phase::BeforeDefault,
    pattern: "M(x,y)*y' + N(x,y) = 0 where M and N split into independent factors",
    conditions: "regular local chart; for one initial value require finite regular anchor or a verified constant branch",
    checker: "ode.original_implicit_residual_and_initial_value.v1",
    fixtures: "tests/py/solvers/ode/test_native_separable_pack.py",
    budget: "96 expression nodes, two separations, at most two eight-term primitives or quadratures; no inverse search",
    fixture_source: "Abbasi October 2025 separable gap panel and analytical fixtures",
    solve: separable_native::quadrature,
};

pub const SEPARABLE_ZERO_POWER_IVP: OdeRule<JetSolver> = OdeRule {
    id: "ode.separable.zero_power_ivp",
    version: SEPARABLE_PACK_VERSION,
    phase: Phase::InitialValue,
    pattern: "y'=q(x)*y**a, y(x0)=0 with symbolic a",
    conditions: "q has a verified elementary primitive and is finite at the anchor; return a conditional branch for a=0 or real a>0 only",
    checker: "ode.original_residual_on_parameter_strata.v1",
    fixtures: "tests/py/solvers/ode/test_native_separable_pack.py",
    budget: "one eight-term primitive and two disjoint parameter conditions",
    fixture_source: "Abbasi October 2025 row 2536",
    solve: separable::power_zero_ivp,
};

pub const SEPARABLE_SINE_WEIGHT_IVP: OdeRule<JetSolver> = OdeRule {
    id: "ode.separable.sine_weight_ivp",
    version: SEPARABLE_PACK_VERSION,
    phase: Phase::InitialValue,
    pattern: "homogeneous linear equation with integrating factor x*sin(x)",
    conditions: "one finite initial value, nonzero integrating factor and leading coefficient at anchor, regular cotangent chart",
    checker: "ode.original_residual_and_initial_values.v1",
    fixtures: "tests/py/solvers/ode/test_native_separable_pack.py",
    budget: "one chart and one derivative identity; no integration search",
    fixture_source: "Abbasi October 2025 row 1544",
    solve: separable::sine_weight_ivp,
};

pub const SEPARABLE_SINGULAR_JET: OdeRule<JetSolver> = OdeRule {
    id: "ode.separable.singular_linear_jet",
    version: SEPARABLE_PACK_VERSION,
    phase: Phase::RequestedJet,
    pattern: "y' + b*x**(-m)*y = 0 with rational nonzero b and integer 1 <= m <= 3",
    conditions: "explicit first-order series request at zero, no initial data; a stronger pole permits only the zero Laurent/Puiseux jet",
    checker: "ode.original_formal_jet.v1",
    fixtures: "tests/py/solvers/ode/test_native_separable_pack.py",
    budget: "3–12 requested terms, three pole checks, at most one monomial mode",
    fixture_source: "Abbasi October 2025 rows 414–417 and 1056–1059",
    solve: separable::singular_jet,
};

/// The closed chart can have more than one branch, unlike the generic
/// single-curve separable rule.
pub fn solve_principal_separable(
    c: &Context,
    eq: &Expr,
    f: Option<&Expr>,
    opts: &OdeOpts,
) -> Option<dsolve::Sols> {
    dsolve::principal_separable_charts(c, eq, f, opts)
        .ok()
        .flatten()
}

pub fn solve_separable(
    c: &Context,
    eq: &Expr,
    f: Option<&Expr>,
    opts: &OdeOpts,
) -> Option<(&'static str, Expr)> {
    run_with_options(&SEPARABLE_ZERO_POWER_IVP, c, eq, f, opts)
        .or_else(|| run_with_options(&SEPARABLE_SINE_WEIGHT_IVP, c, eq, f, opts))
        .or_else(|| run_with_options(&SEPARABLE_QUADRATURE, c, eq, f, opts))
}

fn run_with_options(
    rule: &OdeRule<JetSolver>,
    c: &Context,
    eq: &Expr,
    f: Option<&Expr>,
    opts: &OdeOpts,
) -> Option<(&'static str, Expr)> {
    (rule.solve)(c, eq, f, opts)
        .ok()
        .flatten()
        .map(|s| (rule.id, s))
}

const HOMOGENEOUS_JET: OdeRule<JetSolver> = OdeRule {
    id: "ode.linear_symmetry.exceptional_indicial_jet",
    version: 2,
    phase: Phase::RequestedJet,
    pattern: "homogeneous second-order Taylor jet or exceptional indicial jet",
    conditions: "explicit series request; certified analytic normalized coefficients; same-centre data at ordinary points, or exact indicial roots without initial data on a right local chart",
    checker: "ode.original_formal_jet.v1",
    fixtures: "tests/py/solvers/ode/test_native_linear_normal.py",
    budget: "at most eighteen coefficient steps for each of two formal modes",
    fixture_source: "Abbasi linear-symmetry gap panel and independent residual fixtures",
    solve: series::exceptional_homogeneous_jet,
};

/// An explicitly requested jet is never returned from default exact dispatch.
pub fn solve_requested_jet(
    c: &Context,
    eq: &Expr,
    fun: Option<&Expr>,
    opts: &OdeOpts,
) -> Option<(&'static str, Expr)> {
    match opts.hint() {
        "1st_power_series" => run_with_options(&SEPARABLE_SINGULAR_JET, c, eq, fun, opts),
        "2nd_power_series_regular" | "2nd_power_series_ordinary" => {
            run_with_options(&FORCED_JET, c, eq, fun, opts)
                .or_else(|| run_with_options(&HOMOGENEOUS_JET, c, eq, fun, opts))
        }
        _ => None,
    }
}

const IMPULSE_IVP: OdeRule<JetSolver> = OdeRule {
    id: "ode.linear2.causal_impulse",
    version: 1,
    phase: Phase::InitialValue,
    pattern: "constant-coefficient second-order linear ODE with Dirac impulses",
    conditions: "real rational coefficients; two same-point IVP data; unit-slope impulses at or after the anchor; pre-impulse data at the anchor",
    checker: "ode.original_distributional_residual_and_left_initial_values.v1",
    fixtures: "tests/py/solvers/ode/test_native_impulse_ivp.py",
    budget: "one Green kernel and at most sixteen forcing terms",
    fixture_source: "in-tree distributional IVP fixtures and Abbasi Laplace-method rows",
    solve: impulse_native::solve,
};

pub fn solve_impulse(
    c: &Context,
    eq: &Expr,
    f: Option<&Expr>,
    opts: &OdeOpts,
) -> Option<(&'static str, Expr)> {
    run_with_options(&IMPULSE_IVP, c, eq, f, opts)
}

const INITIAL_VALUE: OdeRule<JetSolver> = OdeRule {
    id: "ode.linear2.anchored_reduction",
    version: 1,
    phase: Phase::InitialValue,
    pattern: "linear second-order ODE with one witnessed homogeneous function and two same-point initial data",
    conditions: "regular interval containing the initial point, verified integrating factor and nonvanishing homogeneous function",
    checker: "ode.original_residual_and_initial_values.v1",
    fixtures: "tests/py/solvers/ode/test_native_linear_normal.py",
    budget: "bounded elementary basis catalogue and two anchored quadratures",
    fixture_source: "Abbasi October 2025 rows 1789 and 1834",
    solve: second_order_reduction_ivp,
};

pub fn solve_ivp(
    c: &Context,
    eq: &Expr,
    f: Option<&Expr>,
    opts: &OdeOpts,
) -> Option<(&'static str, Expr)> {
    (INITIAL_VALUE.solve)(c, eq, f, opts)
        .ok()
        .flatten()
        .map(|s| (INITIAL_VALUE.id, s))
}

/// Small coupled-system rules are dispatched only by native dsolve.
pub type SystemSolver = fn(&Context, &[Expr], &[Expr]) -> Result<Option<Vec<Expr>>>;
pub const SYSTEM_RANK_ONE: OdeRule<SystemSolver> = OdeRule {
    id: "ode.systems.rank_one_descriptor",
    version: 1,
    phase: Phase::BeforeDefault,
    pattern: "two first-order equations with proportional derivative rows",
    conditions: "rational derivative coefficients; literal nonzero constraint pivot; constant linear scalar reduction; no initial data",
    checker: "ode.original_coupled_residual.v1",
    fixtures: "tests/py/solvers/ode/test_native_descriptor.py",
    budget: "one direct elimination and one scalar solve",
    fixture_source: "Abbasi October 2025 row 3242",
    solve: rank_one::rank_one_descriptor,
};

pub fn solve_system(
    c: &Context,
    equations: &[Expr],
    funcs: &[Expr],
) -> Option<(&'static str, Vec<Expr>)> {
    (SYSTEM_RANK_ONE.solve)(c, equations, funcs)
        .ok()
        .flatten()
        .map(|v| (SYSTEM_RANK_ONE.id, v))
}
