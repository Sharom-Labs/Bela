//! Native views of the solver classes returned by ODE classification.
use super::ode_solver_object;
use crate::object::{
    class::{ClassAttrs, ClassSpec, Layout, Shape},
    instance,
};
use crate::{Ctx, Result, Value};

macro_rules! solver_view {
    ($module:ident, $name:literal, [$($base:path),*], [$(($key:literal, $value:expr)),*]) => {
        mod $module {
            use super::*;
            pub static SPEC: ClassSpec = ClassSpec {
                key: concat!("sympy.solvers.ode.single.", $name),
                name: $name, module: "sympy.solvers.ode.single", properties: &[], methods: &[],
            };
            pub static SHAPE: Shape = Shape { class: &SPEC, mro: &[$(&$base),*], layout: Layout::Dict };
            pub static ATTRS: ClassAttrs = ClassAttrs { class: &SPEC, attrs: &[$(($key, || $value)),*] };
        }
    };
}
solver_view!(
    single_patternode_solver,
    "SinglePatternODESolver",
    [ode_solver_object::SOLVER],
    []
);
solver_view!(
    nth_algebraic,
    "NthAlgebraic",
    [ode_solver_object::SOLVER],
    [
        ("hint", Value::str("nth_algebraic")),
        ("has_integral", Value::Bool(true)),
        ("order", Value::None),
        ("_native", Value::str("NthAlgebraic"))
    ]
);
solver_view!(
    first_exact,
    "FirstExact",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        ("hint", Value::str("1st_exact")),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("FirstExact"))
    ]
);
solver_view!(
    first_linear,
    "FirstLinear",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        ("hint", Value::str("1st_linear")),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("FirstLinear"))
    ]
);
solver_view!(
    almost_linear,
    "AlmostLinear",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        ("hint", Value::str("almost_linear")),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("AlmostLinear"))
    ]
);
solver_view!(
    bernoulli,
    "Bernoulli",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        ("hint", Value::str("Bernoulli")),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("Bernoulli"))
    ]
);
solver_view!(
    factorable,
    "Factorable",
    [ode_solver_object::SOLVER],
    [
        ("hint", Value::str("factorable")),
        ("has_integral", Value::Bool(false)),
        ("order", Value::None),
        ("_native", Value::str("Factorable"))
    ]
);
solver_view!(
    riccati_special,
    "RiccatiSpecial",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        ("hint", Value::str("Riccati_special_minus2")),
        ("has_integral", Value::Bool(false)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("RiccatiSpecial"))
    ]
);
solver_view!(
    rational_riccati,
    "RationalRiccati",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        ("hint", Value::str("1st_rational_riccati")),
        ("has_integral", Value::Bool(false)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("RationalRiccati"))
    ]
);
solver_view!(
    second_nonlinear_autonomous_conserved,
    "SecondNonlinearAutonomousConserved",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        ("hint", Value::str("2nd_nonlinear_autonomous_conserved")),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(2)]).object())
        ),
        ("_native", Value::str("SecondNonlinearAutonomousConserved"))
    ]
);
solver_view!(
    liouville,
    "Liouville",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        ("hint", Value::str("Liouville")),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(2)]).object())
        ),
        ("_native", Value::str("Liouville"))
    ]
);
solver_view!(
    separable,
    "Separable",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        ("hint", Value::str("separable")),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("Separable"))
    ]
);
solver_view!(
    separable_reduced,
    "SeparableReduced",
    [
        separable::SPEC,
        single_patternode_solver::SPEC,
        ode_solver_object::SOLVER
    ],
    [
        ("hint", Value::str("separable_reduced")),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("SeparableReduced"))
    ]
);
solver_view!(
    homogeneous_coeff_subs_dep_div_indep,
    "HomogeneousCoeffSubsDepDivIndep",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        (
            "hint",
            Value::str("1st_homogeneous_coeff_subs_dep_div_indep")
        ),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("HomogeneousCoeffSubsDepDivIndep"))
    ]
);
solver_view!(
    homogeneous_coeff_subs_indep_div_dep,
    "HomogeneousCoeffSubsIndepDivDep",
    [single_patternode_solver::SPEC, ode_solver_object::SOLVER],
    [
        (
            "hint",
            Value::str("1st_homogeneous_coeff_subs_indep_div_dep")
        ),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("HomogeneousCoeffSubsIndepDivDep"))
    ]
);
solver_view!(
    homogeneous_coeff_best,
    "HomogeneousCoeffBest",
    [
        homogeneous_coeff_subs_indep_div_dep::SPEC,
        homogeneous_coeff_subs_dep_div_indep::SPEC,
        single_patternode_solver::SPEC,
        ode_solver_object::SOLVER
    ],
    [
        ("hint", Value::str("1st_homogeneous_coeff_best")),
        ("has_integral", Value::Bool(false)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("HomogeneousCoeffBest"))
    ]
);
solver_view!(
    linear_coefficients,
    "LinearCoefficients",
    [
        homogeneous_coeff_best::SPEC,
        homogeneous_coeff_subs_indep_div_dep::SPEC,
        homogeneous_coeff_subs_dep_div_indep::SPEC,
        single_patternode_solver::SPEC,
        ode_solver_object::SOLVER
    ],
    [
        ("hint", Value::str("linear_coefficients")),
        ("has_integral", Value::Bool(true)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(1)]).object())
        ),
        ("_native", Value::str("LinearCoefficients"))
    ]
);
solver_view!(
    nth_order_reducible,
    "NthOrderReducible",
    [ode_solver_object::SOLVER],
    [
        ("hint", Value::str("nth_order_reducible")),
        ("has_integral", Value::Bool(false)),
        ("order", Value::None),
        ("_native", Value::str("NthOrderReducible"))
    ]
);
solver_view!(
    second_hypergeometric,
    "SecondHypergeometric",
    [ode_solver_object::SOLVER],
    [
        ("hint", Value::str("2nd_hypergeometric")),
        ("has_integral", Value::Bool(true)),
        ("order", Value::None),
        ("_native", Value::str("SecondHypergeometric"))
    ]
);
solver_view!(
    nth_linear_constant_coeff_homogeneous,
    "NthLinearConstantCoeffHomogeneous",
    [ode_solver_object::SOLVER],
    [
        ("hint", Value::str("nth_linear_constant_coeff_homogeneous")),
        ("has_integral", Value::Bool(false)),
        ("order", Value::None),
        ("_native", Value::str("NthLinearConstantCoeffHomogeneous"))
    ]
);
solver_view!(
    nth_linear_constant_coeff_variation_of_parameters,
    "NthLinearConstantCoeffVariationOfParameters",
    [ode_solver_object::SOLVER],
    [
        (
            "hint",
            Value::str("nth_linear_constant_coeff_variation_of_parameters")
        ),
        ("has_integral", Value::Bool(true)),
        ("order", Value::None),
        (
            "_native",
            Value::str("NthLinearConstantCoeffVariationOfParameters")
        )
    ]
);
solver_view!(
    nth_linear_constant_coeff_undetermined_coefficients,
    "NthLinearConstantCoeffUndeterminedCoefficients",
    [ode_solver_object::SOLVER],
    [
        (
            "hint",
            Value::str("nth_linear_constant_coeff_undetermined_coefficients")
        ),
        ("has_integral", Value::Bool(false)),
        ("order", Value::None),
        (
            "_native",
            Value::str("NthLinearConstantCoeffUndeterminedCoefficients")
        )
    ]
);
solver_view!(
    nth_linear_euler_eq_homogeneous,
    "NthLinearEulerEqHomogeneous",
    [ode_solver_object::SOLVER],
    [
        ("hint", Value::str("nth_linear_euler_eq_homogeneous")),
        ("has_integral", Value::Bool(false)),
        ("order", Value::None),
        ("_native", Value::str("NthLinearEulerEqHomogeneous"))
    ]
);
solver_view!(
    nth_linear_euler_eq_nonhomogeneous_variation_of_parameters,
    "NthLinearEulerEqNonhomogeneousVariationOfParameters",
    [ode_solver_object::SOLVER],
    [
        (
            "hint",
            Value::str("nth_linear_euler_eq_nonhomogeneous_variation_of_parameters")
        ),
        ("has_integral", Value::Bool(true)),
        ("order", Value::None),
        (
            "_native",
            Value::str("NthLinearEulerEqNonhomogeneousVariationOfParameters")
        )
    ]
);
solver_view!(
    nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients,
    "NthLinearEulerEqNonhomogeneousUndeterminedCoefficients",
    [ode_solver_object::SOLVER],
    [
        (
            "hint",
            Value::str("nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients")
        ),
        ("has_integral", Value::Bool(false)),
        ("order", Value::None),
        (
            "_native",
            Value::str("NthLinearEulerEqNonhomogeneousUndeterminedCoefficients")
        )
    ]
);
solver_view!(
    second_linear_bessel,
    "SecondLinearBessel",
    [ode_solver_object::SOLVER],
    [
        ("hint", Value::str("2nd_linear_bessel")),
        ("has_integral", Value::Bool(false)),
        ("order", Value::None),
        ("_native", Value::str("SecondLinearBessel"))
    ]
);
solver_view!(
    second_linear_bessel_transform,
    "SecondLinearBesselTransform",
    [ode_solver_object::SOLVER],
    [
        ("hint", Value::str("2nd_linear_bessel_transform")),
        ("has_integral", Value::Bool(false)),
        (
            "order",
            Value::Shared(crate::object::list::new(vec![Value::int(2)]).object())
        ),
        ("_native", Value::str("SecondLinearBesselTransform"))
    ]
);
solver_view!(
    second_linear_airy,
    "SecondLinearAiry",
    [ode_solver_object::SOLVER],
    [
        ("hint", Value::str("2nd_linear_airy")),
        ("has_integral", Value::Bool(false)),
        ("order", Value::None),
        ("_native", Value::str("SecondLinearAiry"))
    ]
);
solver_view!(
    lie_group,
    "LieGroup",
    [ode_solver_object::SOLVER],
    [
        ("hint", Value::str("lie_group")),
        ("has_integral", Value::Bool(false)),
        ("order", Value::None),
        ("_native", Value::str("LieGroup"))
    ]
);
crate::register_classes! {
single_patternode_solver::SPEC,
nth_algebraic::SPEC,
first_exact::SPEC,
first_linear::SPEC,
almost_linear::SPEC,
bernoulli::SPEC,
factorable::SPEC,
riccati_special::SPEC,
rational_riccati::SPEC,
second_nonlinear_autonomous_conserved::SPEC,
liouville::SPEC,
separable::SPEC,
separable_reduced::SPEC,
homogeneous_coeff_subs_dep_div_indep::SPEC,
homogeneous_coeff_subs_indep_div_dep::SPEC,
homogeneous_coeff_best::SPEC,
linear_coefficients::SPEC,
nth_order_reducible::SPEC,
second_hypergeometric::SPEC,
nth_linear_constant_coeff_homogeneous::SPEC,
nth_linear_constant_coeff_variation_of_parameters::SPEC,
nth_linear_constant_coeff_undetermined_coefficients::SPEC,
nth_linear_euler_eq_homogeneous::SPEC,
nth_linear_euler_eq_nonhomogeneous_variation_of_parameters::SPEC,
nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients::SPEC,
second_linear_bessel::SPEC,
second_linear_bessel_transform::SPEC,
second_linear_airy::SPEC,
lie_group::SPEC,
}
crate::register_shapes! {
single_patternode_solver::SHAPE,
nth_algebraic::SHAPE,
first_exact::SHAPE,
first_linear::SHAPE,
almost_linear::SHAPE,
bernoulli::SHAPE,
factorable::SHAPE,
riccati_special::SHAPE,
rational_riccati::SHAPE,
second_nonlinear_autonomous_conserved::SHAPE,
liouville::SHAPE,
separable::SHAPE,
separable_reduced::SHAPE,
homogeneous_coeff_subs_dep_div_indep::SHAPE,
homogeneous_coeff_subs_indep_div_dep::SHAPE,
homogeneous_coeff_best::SHAPE,
linear_coefficients::SHAPE,
nth_order_reducible::SHAPE,
second_hypergeometric::SHAPE,
nth_linear_constant_coeff_homogeneous::SHAPE,
nth_linear_constant_coeff_variation_of_parameters::SHAPE,
nth_linear_constant_coeff_undetermined_coefficients::SHAPE,
nth_linear_euler_eq_homogeneous::SHAPE,
nth_linear_euler_eq_nonhomogeneous_variation_of_parameters::SHAPE,
nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients::SHAPE,
second_linear_bessel::SHAPE,
second_linear_bessel_transform::SHAPE,
second_linear_airy::SHAPE,
lie_group::SHAPE,
}
crate::register_class_attrs! {
single_patternode_solver::ATTRS,
nth_algebraic::ATTRS,
first_exact::ATTRS,
first_linear::ATTRS,
almost_linear::ATTRS,
bernoulli::ATTRS,
factorable::ATTRS,
riccati_special::ATTRS,
rational_riccati::ATTRS,
second_nonlinear_autonomous_conserved::ATTRS,
liouville::ATTRS,
separable::ATTRS,
separable_reduced::ATTRS,
homogeneous_coeff_subs_dep_div_indep::ATTRS,
homogeneous_coeff_subs_indep_div_dep::ATTRS,
homogeneous_coeff_best::ATTRS,
linear_coefficients::ATTRS,
nth_order_reducible::ATTRS,
second_hypergeometric::ATTRS,
nth_linear_constant_coeff_homogeneous::ATTRS,
nth_linear_constant_coeff_variation_of_parameters::ATTRS,
nth_linear_constant_coeff_undetermined_coefficients::ATTRS,
nth_linear_euler_eq_homogeneous::ATTRS,
nth_linear_euler_eq_nonhomogeneous_variation_of_parameters::ATTRS,
nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients::ATTRS,
second_linear_bessel::ATTRS,
second_linear_bessel_transform::ATTRS,
second_linear_airy::ATTRS,
lie_group::ATTRS,
}

pub fn solver(c: &Ctx<'_>, name: &str, problem: Value) -> Result<Value> {
    let spec = match name {
        "SinglePatternODESolver" => &single_patternode_solver::SPEC,
        "NthAlgebraic" => &nth_algebraic::SPEC,
        "FirstExact" => &first_exact::SPEC,
        "FirstLinear" => &first_linear::SPEC,
        "AlmostLinear" => &almost_linear::SPEC,
        "Bernoulli" => &bernoulli::SPEC,
        "Factorable" => &factorable::SPEC,
        "RiccatiSpecial" => &riccati_special::SPEC,
        "RationalRiccati" => &rational_riccati::SPEC,
        "SecondNonlinearAutonomousConserved" => &second_nonlinear_autonomous_conserved::SPEC,
        "Liouville" => &liouville::SPEC,
        "Separable" => &separable::SPEC,
        "SeparableReduced" => &separable_reduced::SPEC,
        "HomogeneousCoeffSubsDepDivIndep" => &homogeneous_coeff_subs_dep_div_indep::SPEC,
        "HomogeneousCoeffSubsIndepDivDep" => &homogeneous_coeff_subs_indep_div_dep::SPEC,
        "HomogeneousCoeffBest" => &homogeneous_coeff_best::SPEC,
        "LinearCoefficients" => &linear_coefficients::SPEC,
        "NthOrderReducible" => &nth_order_reducible::SPEC,
        "SecondHypergeometric" => &second_hypergeometric::SPEC,
        "NthLinearConstantCoeffHomogeneous" => &nth_linear_constant_coeff_homogeneous::SPEC,
        "NthLinearConstantCoeffVariationOfParameters" => {
            &nth_linear_constant_coeff_variation_of_parameters::SPEC
        }
        "NthLinearConstantCoeffUndeterminedCoefficients" => {
            &nth_linear_constant_coeff_undetermined_coefficients::SPEC
        }
        "NthLinearEulerEqHomogeneous" => &nth_linear_euler_eq_homogeneous::SPEC,
        "NthLinearEulerEqNonhomogeneousVariationOfParameters" => {
            &nth_linear_euler_eq_nonhomogeneous_variation_of_parameters::SPEC
        }
        "NthLinearEulerEqNonhomogeneousUndeterminedCoefficients" => {
            &nth_linear_euler_eq_nonhomogeneous_undetermined_coefficients::SPEC
        }
        "SecondLinearBessel" => &second_linear_bessel::SPEC,
        "SecondLinearBesselTransform" => &second_linear_bessel_transform::SPEC,
        "SecondLinearAiry" => &second_linear_airy::SPEC,
        "LieGroup" => &lie_group::SPEC,
        _ => {
            return Err(
                bela_core::Error::NotImplemented(format!("unknown ODE solver {name}")).into(),
            );
        }
    };
    let object = Value::Shared(instance::new(spec, spec.identity()).object());
    let init = &super::ode_solver_object::SOLVER_INIT;
    let args = crate::bind(
        init,
        vec![object.clone(), problem],
        std::iter::empty::<(&str, Value)>(),
    )?;
    init.run(c, &args)?;
    Ok(object)
}
