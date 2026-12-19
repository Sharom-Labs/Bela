//! N12 owner callbacks, composed by the existing immutable extension hook.
//! Public module so the facade can name REGISTERED_RUNTIME_EXTENSIONS.
static DERIVATIVE: crate::derivative_policy::Services = crate::derivative_policy::Services {
    variable_counts: crate::ops::calculus::variable_counts,
    new: crate::ops::calculus::derivative_new,
    dispatch: crate::ops::calculus::derivative_dispatch,
};
static EXTENSIONS: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    derivative_services: Some(&DERIVATIVE),
    entry_planners: &[&crate::ops::calculus::parallel::PLANNER],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
