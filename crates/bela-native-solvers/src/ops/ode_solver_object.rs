//! `sympy.solvers.ode.single.SingleODESolver` (the base) on the generic
//! object model: `matches` and `get_general_solution` call site by call
//! site; a failed match raises the source's own `ODEMatchError` with its
//! message as the one argument (contract A6.6). Subclass hooks
//! (`_matches`, `_get_general_solution`) stay whatever the instance's class
//! defines, looked up at each call.
use crate::object::attr;
use crate::object::class::{ClassAttrs, ClassSpec};
use crate::op::{Lit, Ty, kwonly, pos};
use crate::{Args, Ctx, NativeError, Op, Result, Value};

crate::register_ops! { SOLVER_INIT, SOLVER_MATCHES, SOLVER_GENERAL_SOLUTION, SOLVER_NATIVE_MATCHES, SOLVER_NATIVE_SOLUTION, }
crate::register_classes! { SOLVER, }
crate::register_class_attrs! { SOLVER_ATTRS, }

pub static SOLVER: ClassSpec = ClassSpec {
    key: "sympy.solvers.ode.single.SingleODESolver",
    name: "SingleODESolver",
    module: "sympy.solvers.ode.single",
    properties: &[],
    methods: &[
        &SOLVER_INIT,
        &SOLVER_MATCHES,
        &SOLVER_GENERAL_SOLUTION,
        &SOLVER_NATIVE_MATCHES,
        &SOLVER_NATIVE_SOLUTION,
    ],
};

/// The class-body defaults `_matched = None`, `order = None`.
static SOLVER_ATTRS: ClassAttrs = ClassAttrs {
    class: &SOLVER,
    attrs: &[
        ("_matched", || Value::None),
        ("order", || Value::None),
        ("_native", || Value::None),
    ],
};

fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::set(c, &a.value(0), "ode_problem", a.value(1))?;
    Ok(Value::None)
}

/// `v is None` (identity, recipe rule).
fn is_none(c: &Ctx<'_>, v: &Value) -> bool {
    matches!(v, Value::None) || c.host.same_object(v, &Value::None)
}

fn matches(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let order = attr::get(c, &this, "order")?;
    if !is_none(c, &order) {
        let problem = attr::get(c, &this, "ode_problem")?;
        let wanted = attr::get(c, &problem, "order")?;
        if !crate::object::slot::contains(c, &order, &wanted)? {
            attr::set(c, &this, "_matched", Value::Bool(false))?;
            return attr::get(c, &this, "_matched");
        }
    }
    if is_none(c, &attr::get(c, &this, "_matched")?) {
        let matched = attr::call(c, &this, "_matches", vec![])?;
        attr::set(c, &this, "_matched", matched)?;
    }
    attr::get(c, &this, "_matched")
}

fn general_solution(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, simplify) = (a.value(0), a.value(1));
    let matched = attr::call(c, &this, "matches", vec![])?;
    if !c.truthy(&matched)? {
        // `msg % (self.hint, self.ode_problem.eq)`: `%s` is `str()`.
        let hint = attr::get(c, &this, "hint")?;
        let problem = attr::get(c, &this, "ode_problem")?;
        let eq = attr::get(c, &problem, "eq")?;
        let text = |v: &Value| match v {
            Value::Str(s) => Ok(s.to_string()),
            v => c.host.to_str(v),
        };
        let message = format!("{} solver cannot solve:\n{}", text(&hint)?, text(&eq)?);
        return Err(NativeError::raised(
            c,
            SOLVER.module,
            "ODEMatchError",
            vec![Value::str(&message)],
        ));
    }
    attr::call_kw(
        c,
        &this,
        "_get_general_solution",
        vec![],
        vec![("simplify_flag".into(), simplify)],
    )
}

fn native_solver(c: &Ctx<'_>, a: &Args, solve: bool) -> Result<Value> {
    let this = a.value(0);
    let native = attr::get(c, &this, "_native")?;
    if is_none(c, &native) {
        let method = if solve {
            "get_general_solution"
        } else {
            "matches"
        };
        return Err(bela_core::Error::NotImplemented(format!(
            "Subclasses of SingleODESolver should implement {method}."
        ))
        .into());
    }
    let problem = attr::get(c, &this, "ode_problem")?;
    let params = attr::get(c, &problem, "params")?;
    let has_params = crate::object::slot::contains(c, &params, &Value::str("xi"))?
        && crate::object::slot::contains(c, &params, &Value::str("eta"))?;
    let mut p = super::ode_classification::problem(c, &problem)?;
    let xi = attr::call(c, &params, "get", vec![Value::str("xi")])?;
    let eta = attr::call(c, &params, "get", vec![Value::str("eta")])?;
    let simplify = if solve { c.truthy(&a.value(1))? } else { true };
    let name = c.string(&native, "cls")?;
    let hint = bela_ode::ode::Hint::from_class_name(&name).ok_or_else(|| {
        bela_core::Error::NotImplemented(
            "Subclasses of SingleODESolver should implement matches.".into(),
        )
    })?;
    let optional = |value: &Value| -> Result<Option<bela_core::Expr>> {
        if is_none(c, value) {
            Ok(None)
        } else {
            Ok(Some(c.core.import(&c.sympify_expr(value)?)?))
        }
    };
    let (xi, eta) = (optional(&xi)?, optional(&eta)?);
    if has_params {
        p = p.with_params(xi, eta);
    }
    let matched = bela_ode::ode::single::try_match(&p, hint)?;
    if !solve {
        return Ok(Value::Bool(matched.is_some()));
    }
    let Some(matched) = matched else {
        let hint = attr::get(c, &this, "hint")?;
        let eq = attr::get(c, &problem, "eq")?;
        let message = format!(
            "{} solver cannot solve:\n{}",
            c.host.to_str(&hint)?,
            c.host.to_str(&eq)?
        );
        return Err(NativeError::raised(
            c,
            SOLVER.module,
            "ODEMatchError",
            vec![Value::str(&message)],
        ));
    };
    let result = bela_ode::ode::single::general_solution(&p, hint, &matched, simplify)?;
    Ok(Value::List(result.into_iter().map(Value::Expr).collect()))
}

fn native_matches(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    native_solver(c, a, false)
}
fn native_solution(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    native_solver(c, a, true)
}

macro_rules! method {
    ($id:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("SingleODESolver.", $name),
            concat!("sympy.solvers.ode.single.SingleODESolver.", $name),
            "SingleODESolver",
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}

method!(
    SOLVER_INIT,
    "__init__",
    &[pos("self", Ty::Any), pos("ode_problem", Ty::Any)],
    init
);
method!(SOLVER_MATCHES, "matches", &[pos("self", Ty::Any)], matches);
method!(
    SOLVER_GENERAL_SOLUTION,
    "get_general_solution",
    &[
        pos("self", Ty::Any),
        kwonly("simplify", Ty::Any, Lit::Bool(true))
    ],
    general_solution
);

method!(
    SOLVER_NATIVE_MATCHES,
    "_matches",
    &[pos("self", Ty::Any)],
    native_matches
);
method!(
    SOLVER_NATIVE_SOLUTION,
    "_get_general_solution",
    &[
        pos("self", Ty::Any),
        kwonly("simplify_flag", Ty::Any, Lit::Bool(true))
    ],
    native_solution
);
