//! Single-ODE classification and the problem objects retained by its solvers.

use num_traits::ToPrimitive;
use bela_core::{Compound, Node};
use bela_core::{Error, Expr};
use bela_ode::ode::HintMatch;
use bela_ode::ode::OdeOpts;
use bela_ode::ode::{self};

use crate::object::{
    attr,
    class::{ClassSpec, Property},
    generator, instance, slot,
};
use crate::op::{Lit, Ty, kwonly, opt, pos, varkw};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! {
    CLASSIFY_ODE, PROBLEM_INIT, PREPROCESSED, NUMBERED, ITER_NUMBERED, LINEAR,
    ORDER, EXPANDED, HIGH_ORDER_FREE, AUTONOMOUS, CACHED_PREPROCESSED,
}
crate::register_classes! { PROBLEM, }

pub static CLASSIFY_ODE: Op = Op::function(
    "classify_ode",
    "sympy.solvers.ode.ode.classify_ode",
    &[
        pos("eq", Ty::Any),
        opt("func", Ty::Any, Lit::None),
        opt("dict", Ty::Any, Lit::Bool(false)),
        opt("ics", Ty::Any, Lit::None),
        kwonly("prep", Ty::Any, Lit::Bool(true)),
        kwonly("xi", Ty::Any, Lit::None),
        kwonly("eta", Ty::Any, Lit::None),
        kwonly("n", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    classify_ode,
)
.borrow_objects();

fn expr(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    c.core.import(&c.sympify_expr(v)?).map_err(Into::into)
}

fn optional(c: &Ctx<'_>, v: &Value) -> Result<Option<Expr>> {
    if v.is_none() || c.host.same_object(v, &Value::None) {
        Ok(None)
    } else {
        expr(c, v).map(Some)
    }
}

fn classify_ode(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eq = expr(c, &a.value(0))?;
    let func = optional(c, &a.value(1))?;
    let want_dict = c.truthy(&a.value(2))?;
    let ics = if a.value(3).is_none() || c.host.same_object(&a.value(3), &Value::None) {
        Vec::new()
    } else {
        let value = c.sympify(&a.value(3))?;
        let items = attr::call(c, &value, "items", vec![])?;
        let it = c.host.iterator(&items)?;
        let mut pairs = Vec::new();
        while let Some(pair) = c.host.next_item(&it)? {
            let key = slot::get_item(c, &pair, &Value::int(0))?;
            let value = slot::get_item(c, &pair, &Value::int(1))?;
            pairs.push((expr(c, &key)?, expr(c, &value)?));
        }
        pairs
    };
    let prep = c.truthy(&a.value(4))?;
    let xi = optional(c, &a.value(5))?;
    let eta = optional(c, &a.value(6))?;
    let n = if a.value(7).is_none() {
        None
    } else {
        Some(
            usize::try_from(c.index(&a.value(7), "n")?)
                .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?,
        )
    };
    let kwarg = |name: &str, default: Value| {
        a.varkw
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .unwrap_or(default)
    };
    let x0 = optional(c, &kwarg("x0", Value::int(0)))?;
    let hint = kwarg("hint", Value::str("default"));
    let hint = c.string(&hint, "hint")?;
    let opts = OdeOpts {
        hint,
        ics,
        xi,
        eta,
        x0,
        n,
    };
    let result = crate::call_hooks::with_units(c, || {
        ode::classify_ode(c.core, &eq, func.as_ref(), prep, &opts, want_dict)
    })?;
    if !c.truthy(&a.value(2))? {
        return Ok(Value::Tuple(
            result
                .ordered
                .unwrap_or_default()
                .iter()
                .map(|s| Value::str(s))
                .collect(),
        ));
    }
    let original = if matches!(eq.node(), Node::Compound(Compound::Equality, _)) {
        c.core.sub(&eq.args()[0], &eq.args()[1])?
    } else {
        eq
    };
    let mut problem = None;
    let mut out = vec![(Value::str("order"), Value::int(result.order as i64))];
    for (name, matched) in result.hints {
        let value = match matched {
            HintMatch::Solver(hint, _) => {
                if problem.is_none() {
                    let p = Value::Shared(instance::new(&PROBLEM, PROBLEM.identity()).object());
                    let prep = c.truthy(&a.value(4))?;
                    let args = vec![
                        p.clone(),
                        Value::Expr(original.clone()),
                        Value::Expr(result.func.clone()),
                        Value::Expr(result.func.args()[0].clone()),
                        Value::Bool(prep),
                    ];
                    let bound = crate::bind(
                        &PROBLEM_INIT,
                        args,
                        [("xi", a.value(5)), ("eta", a.value(6))],
                    )?;
                    PROBLEM_INIT.run(c, &bound)?;
                    problem = Some(p);
                }
                super::ode_solver_views::solver(
                    c,
                    hint.class_name(),
                    problem.as_ref().unwrap().clone(),
                )?
            }
            HintMatch::Series1(s) => Value::Dict(vec![
                (Value::str("d"), Value::Expr(s.d)),
                (Value::str("e"), Value::Expr(s.e)),
                (Value::str("y"), Value::Expr(s.y)),
                (Value::str("terms"), Value::int(s.terms as i64)),
                (Value::str("f0"), Value::Expr(s.f0)),
                (Value::str("f0val"), Value::Expr(s.f0val)),
            ]),
            HintMatch::SeriesOrdinary(s) => Value::Dict(vec![
                (Value::str("a3"), Value::Expr(s.a3)),
                (Value::str("b3"), Value::Expr(s.b3)),
                (Value::str("c3"), Value::Expr(s.c3)),
                (Value::str("x0"), Value::Expr(s.x0)),
                (Value::str("terms"), Value::int(s.terms as i64)),
            ]),
            HintMatch::SeriesRegular(s) => Value::Dict(vec![
                (Value::str("p"), Value::Expr(s.p)),
                (Value::str("q"), Value::Expr(s.q)),
                (Value::str("x0"), Value::Expr(s.x0)),
                (Value::str("terms"), Value::int(s.terms as i64)),
            ]),
        };
        out.push((Value::str(&name), value));
    }
    out.push((
        Value::str("default"),
        result
            .default
            .map(|s| Value::str(&s))
            .unwrap_or(Value::None),
    ));
    if let Some(ordered) = result.ordered {
        out.push((
            Value::str("ordered_hints"),
            Value::Tuple(ordered.iter().map(|s| Value::str(s)).collect()),
        ));
    }
    Ok(Value::Dict(out))
}

pub static PROBLEM: ClassSpec = ClassSpec {
    key: "sympy.solvers.ode.single.SingleODEProblem",
    name: "SingleODEProblem",
    module: "sympy.solvers.ode.single",
    properties: &[
        Property {
            name: "order",
            get: order,
            set: None,
        },
        Property {
            name: "eq_preprocessed",
            get: preprocessed,
            set: None,
        },
        Property {
            name: "eq_expanded",
            get: expanded,
            set: None,
        },
        Property {
            name: "eq_high_order_free",
            get: high_order_free,
            set: None,
        },
        Property {
            name: "is_autonomous",
            get: autonomous,
            set: None,
        },
    ],
    methods: &[
        &PROBLEM_INIT,
        &PREPROCESSED,
        &NUMBERED,
        &ITER_NUMBERED,
        &LINEAR,
        &ORDER,
        &EXPANDED,
        &HIGH_ORDER_FREE,
        &AUTONOMOUS,
        &CACHED_PREPROCESSED,
    ],
};

pub static PROBLEM_INIT: Op = Op::method(
    "SingleODEProblem.__init__",
    "sympy.solvers.ode.single.SingleODEProblem.__init__",
    "SingleODEProblem",
    &[
        pos("self", Ty::Any),
        pos("eq", Ty::Any),
        pos("func", Ty::Any),
        pos("sym", Ty::Any),
        opt("prep", Ty::Any, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Any,
    problem_init,
)
.borrow_objects();

fn problem_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    for (index, class) in [(1, "Expr"), (2, "AppliedUndef"), (3, "Symbol"), (4, "bool")] {
        let class = if class == "bool" {
            c.host
                .module_value("builtins", "bool", Value::Class("builtins.bool".into()))?
        } else {
            c.host.module_value(
                "sympy.solvers.ode.single",
                class,
                Value::Class(class.into()),
            )?
        };
        if !c.host.instance_of(&a.value(index), &class)? {
            return Err(Error::Assertion(String::new()).into());
        }
    }
    for (index, name) in [(1, "eq"), (2, "func"), (3, "sym"), (4, "prep")] {
        attr::set(c, &a.value(0), name, a.value(index))?;
    }
    let params = crate::object::dict::new(crate::object::dict::Flavor::Dict);
    for (key, value) in &a.varkw {
        crate::object::dict::set_item(c, &params, Value::str(key), value.clone())?;
    }
    attr::set(c, &a.value(0), "params", Value::Shared(params.object()))?;
    Ok(Value::None)
}

pub fn problem(c: &Ctx<'_>, value: &Value) -> Result<ode::problem::OdeProblem> {
    let eq = expr(c, &attr::get(c, value, "eq")?)?;
    let func = expr(c, &attr::get(c, value, "func")?)?;
    let sym = expr(c, &attr::get(c, value, "sym")?)?;
    let prep = c.truthy(&attr::get(c, value, "prep")?)?;
    Ok(ode::problem::OdeProblem::new(
        c.core, &eq, &func, &sym, prep,
    ))
}

macro_rules! problem_getter {
    ($op:ident, $name:literal, $home:literal, $property:ident, $kernel:ident) => {
        pub static $op: Op = Op::method(
            concat!("SingleODEProblem.", $name),
            concat!("sympy.solvers.ode.single.SingleODEProblem.", $home),
            "SingleODEProblem",
            &[pos("self", Ty::Any)],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
        fn $property(c: &Ctx<'_>, value: &Value) -> Result<Value> {
            c.host.call_operation(c, &$op, vec![value.clone()])
        }
    };
}
problem_getter!(ORDER, "_get_order", "order", order, get_order);
problem_getter!(
    CACHED_PREPROCESSED,
    "_get_cached_eq_preprocessed",
    "eq_preprocessed",
    preprocessed,
    get_cached_preprocessed
);
problem_getter!(
    EXPANDED,
    "_get_eq_expanded",
    "eq_expanded",
    expanded,
    get_expanded
);
problem_getter!(
    HIGH_ORDER_FREE,
    "_get_eq_high_order_free",
    "eq_high_order_free",
    high_order_free,
    get_high_order_free
);
problem_getter!(
    AUTONOMOUS,
    "_get_is_autonomous",
    "is_autonomous",
    autonomous,
    get_autonomous
);

pub static PREPROCESSED: Op = Op::method(
    "SingleODEProblem._get_eq_preprocessed",
    "sympy.solvers.ode.single.SingleODEProblem._get_eq_preprocessed",
    "SingleODEProblem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    get_preprocessed,
)
.borrow_objects()
.annotations(&[("return", "Expr")]);

fn get_order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, &a.value(0), "order", |c, v| {
        Ok(Value::int(problem(c, v)?.order() as i64))
    })
}
fn get_cached_preprocessed(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, &a.value(0), "eq_preprocessed", |c, v| {
        attr::call(c, v, "_get_eq_preprocessed", vec![])
    })
}
fn get_preprocessed(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(problem(c, &a.value(0))?.eq_preprocessed()?))
}
fn get_expanded(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, &a.value(0), "eq_expanded", |c, v| {
        let equation = expr(c, &attr::get(c, v, "eq_preprocessed")?)?;
        Ok(Value::Expr(c.core.expand(&equation)?))
    })
}
fn get_high_order_free(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, &a.value(0), "eq_high_order_free", |c, v| {
        let mut problem = problem(c, v)?;
        if matches!(problem.eq.node(), Node::Add(_)) {
            let order = c.index(&attr::get(c, v, "order")?, "order")?;
            let order = usize::try_from(order).map_err(|_| {
                Error::InvalidArgument("order of differentiation must be nonnegative".into())
            })?;
            problem = problem.with_order(order);
        }
        Ok(Value::Expr(problem.eq_high_order_free()?))
    })
}
fn get_autonomous(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, &a.value(0), "is_autonomous", |c, v| {
        Ok(Value::Bool(problem(c, v)?.is_autonomous()?))
    })
}

fn cached(
    c: &Ctx<'_>,
    value: &Value,
    field: &str,
    compute: fn(&Ctx<'_>, &Value) -> Result<Value>,
) -> Result<Value> {
    let name = format!("__{field}");
    match attr::get(c, value, &name) {
        Ok(value) => return Ok(value),
        Err(error) if c.host.is_attribute_error(&error) => {}
        Err(error) => return Err(error),
    }
    let result = compute(c, value)?;
    attr::set(c, value, &name, result.clone())?;
    Ok(result)
}

pub static NUMBERED: Op = Op::method(
    "SingleODEProblem.get_numbered_constants",
    "sympy.solvers.ode.single.SingleODEProblem.get_numbered_constants",
    "SingleODEProblem",
    &[
        pos("self", Ty::Any),
        opt("num", Ty::Any, Lit::Int(1)),
        opt("start", Ty::Any, Lit::Int(1)),
        opt("prefix", Ty::Any, Lit::Str("C")),
    ],
    Ty::Any,
    numbered,
)
.borrow_objects()
.annotations(&[("return", "list[Symbol]")]);
pub static ITER_NUMBERED: Op = Op::method(
    "SingleODEProblem.iter_numbered_constants",
    "sympy.solvers.ode.single.SingleODEProblem.iter_numbered_constants",
    "SingleODEProblem",
    &[
        pos("self", Ty::Any),
        opt("start", Ty::Any, Lit::Int(1)),
        opt("prefix", Ty::Any, Lit::Str("C")),
    ],
    Ty::Any,
    iter_numbered,
)
.borrow_objects()
.annotations(&[("return", "Iterator[Symbol]")]);
fn numbered(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let it = constants(c, &a.value(0), a.value(2), a.value(3))?;
    let mut n = c.host.index_integer(&a.value(1))?.to_big();
    let mut out = Vec::new();
    while n > 0.into() {
        if let Some(value) = crate::with_iter_host(c.host, || c.host.next_item(&it))? {
            out.push(value);
        }
        n -= 1;
    }
    Ok(Value::List(out))
}
fn iter_numbered(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    constants(c, &a.value(0), a.value(1), a.value(2))
}
fn constants(c: &Ctx<'_>, value: &Value, start: Value, prefix: Value) -> Result<Value> {
    let eq = expr(c, &attr::get(c, value, "eq")?)?;
    let mut excluded: Vec<Value> = c
        .core
        .free_symbols(&eq)
        .into_iter()
        .map(Value::Expr)
        .collect();
    fn functions(core: &bela_core::Context, expr: &Expr, out: &mut Vec<Value>) {
        match expr.node() {
            Node::Apply(h, _) => out.push(Value::Expr(core.symbol(h.name()))),
            Node::Func(f, _) => out.push(Value::Expr(core.symbol(f.name()))),
            _ => {}
        }
        for child in expr.args() {
            functions(core, child, out);
        }
    }
    functions(c.core, &eq, &mut excluded);
    let mut advance = false;
    let core = c.core.clone();
    Ok(generator::generator(
        vec![start, prefix, Value::List(excluded)],
        move |host_context, values| {
            let c = &Ctx::new(&core, host_context.host);
            loop {
                if advance {
                    values[0] =
                        crate::raw_ops::binary(c, crate::Arith::Add, &values[0], &Value::int(1))?;
                }
                advance = true;
                let name = format!(
                    "{}{}",
                    c.host.to_str(&values[1])?,
                    c.host.to_str(&values[0])?
                );
                let symbol = Value::Expr(c.core.symbol(&name));
                if !slot::contains(c, &values[2], &symbol)? {
                    return Ok(Some(symbol));
                }
            }
        },
    ))
}

pub static LINEAR: Op = Op::method(
    "SingleODEProblem.get_linear_coefficients",
    "sympy.solvers.ode.single.SingleODEProblem.get_linear_coefficients",
    "SingleODEProblem",
    &[
        pos("self", Ty::Any),
        pos("eq", Ty::Any),
        pos("func", Ty::Any),
        pos("order", Ty::Any),
    ],
    Ty::Any,
    linear,
)
.borrow_objects();
fn linear(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eq = expr(c, &a.value(1))?;
    let func = expr(c, &a.value(2))?;
    let order = c.host.index_integer(&a.value(3))?.to_big();
    if order < 0.into() {
        fn has(eq: &Expr, f: &Expr) -> bool {
            eq == f || eq.args().iter().any(|e| has(e, f))
        }
        return Ok(if has(&eq, &func) {
            Value::None
        } else {
            Value::Dict(vec![(Value::int(-1), Value::Expr(eq))])
        });
    }
    let order = order
        .to_usize()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C ssize_t".into()))?;
    Ok(
        match ode::problem::linear_coefficients(c.core, &eq, &func, order)? {
            None => Value::None,
            Some(coefficients) => {
                let mut terms: Vec<_> = coefficients
                    .terms
                    .into_iter()
                    .enumerate()
                    .map(|(i, e)| (Value::int(i as i64), Value::Expr(e)))
                    .collect();
                terms.push((Value::int(-1), Value::Expr(coefficients.rhs)));
                Value::Dict(terms)
            }
        },
    )
}
