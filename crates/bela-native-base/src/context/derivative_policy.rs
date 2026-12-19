//! Borrowed legacy calculus transport; behavior belongs to its registered owner.
use crate::{Ctx, Result, Value};
use bela_core::Expr;

pub struct Services {
    pub variable_counts: fn(&Ctx<'_>, &[Value]) -> Result<Vec<(Expr, Expr)>>,
    pub new: fn(&Ctx<'_>, Value, Vec<Value>, Vec<(String, Value)>, bool) -> Result<Value>,
    pub dispatch: fn(&Ctx<'_>, Value, Vec<Value>, Vec<(String, Value)>) -> Result<Value>,
}

pub fn services() -> &'static Services {
    static OWNER: std::sync::OnceLock<&'static Services> = std::sync::OnceLock::new();
    OWNER.get_or_init(|| {
        let mut owners = crate::registry::extensions()
            .iter()
            .filter_map(|e| e.derivative_services);
        let owner = owners.next().expect("registered derivative owner");
        assert!(owners.next().is_none(), "duplicate derivative owners");
        owner
    })
}

pub fn variable_counts(c: &Ctx<'_>, variables: &[Value]) -> Result<Vec<(Expr, Expr)>> {
    (crate::derivative_policy::services().variable_counts)(c, variables)
}
pub fn derivative_new(
    c: &Ctx<'_>,
    expression: Value,
    variables: Vec<Value>,
    kwargs: Vec<(String, Value)>,
    derivative: bool,
) -> Result<Value> {
    (crate::derivative_policy::services().new)(c, expression, variables, kwargs, derivative)
}
pub fn derivative_dispatch(
    c: &Ctx<'_>,
    expression: Value,
    variables: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    (crate::derivative_policy::services().dispatch)(c, expression, variables, kwargs)
}
