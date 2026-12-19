//! Relational callback precedence and construction, over general capabilities.
use super::slim_co2_assumptions::items;
use super::slim_co2_assumptions::nil;
use crate::class_identity::Identity;
use crate::object::{attr, base, slot};
use crate::op::{Lit, Ty, opt, pos, varkw};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
pub const BOOLEAN_RELATIONAL: &str = "\nA Boolean argument can only be used in Eq and Ne; all other\nrelationals expect real expressions.";
crate::register_ops! { USER, EQ_NEW, NE_NEW, INEQ_NEW, REL_NEW, BOOL, REWRITE, }
pub static USER: Op = Op::function(
    "_core_user_relation",
    "sympy_bela._runtime.co2.core.relational.is_eq",
    &[
        pos("ge", Ty::Any),
        pos("lhs", Ty::Any),
        pos("rhs", Ty::Any),
        pos("handlers", Ty::Any),
        pos("namespace", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let ge = c.host.strict_bool(&a.value(0), "ge")?;
        Ok(
            user_relation(c, ge, &a.value(1), &a.value(2), &a.value(3), &a.value(4))?
                .map_or(Value::None, Value::Bool),
        )
    },
)
.borrow_objects();
macro_rules! constructor {
    ($id:ident, $owner:literal, $kind:expr) => {
        pub static $id: Op = Op::function(
            concat!($owner, ".__new__"),
            concat!("sympy_bela._runtime.co2.core.relational.", $owner, ".__new__"),
            &[
                pos("cls", Ty::Any),
                pos("lhs", Ty::Any),
                pos("rhs", Ty::Any),
                varkw("options"),
            ],
            Ty::Any,
            |c, a| new(c, a, $kind),
        )
        .staticmethod()
        .borrow_objects();
    };
}
constructor!(EQ_NEW, "Equality", 0);
constructor!(NE_NEW, "Unequality", 1);
constructor!(INEQ_NEW, "_Inequality", 2);
pub static REL_NEW: Op = Op::function(
    "Relational.__new__",
    "sympy_bela._runtime.co2.core.relational.Relational.__new__",
    &[
        pos("cls", Ty::Any),
        pos("lhs", Ty::Any),
        pos("rhs", Ty::Any),
        opt("rop", Ty::Any, Lit::None),
        varkw("assumptions"),
    ],
    Ty::Any,
    relational_new,
)
.staticmethod()
.borrow_objects();
pub static BOOL: Op = Op::function(
    "Relational.__bool__",
    "sympy_bela._runtime.co2.core.relational.Relational.__bool__",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        Err(Error::Type(format!(
            "cannot determine truth value of Relational: {}",
            c.host.to_str(&a.value(0))?
        ))
        .into())
    },
)
.borrow_objects();
pub static REWRITE: Op = Op::function(
    "Equality._eval_rewrite_as_Add",
    "sympy_bela._runtime.co2.core.relational.Equality._eval_rewrite_as_Add",
    &[
        pos("self", Ty::Any),
        pos("L", Ty::Any),
        pos("R", Ty::Any),
        opt("evaluate", Ty::Any, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Any,
    rewrite,
)
.borrow_objects();
fn dict_get(c: &Ctx<'_>, value: &Value, key: Value) -> Result<Value> {
    if !c.host.exports_containers() {
        let mapping = crate::object::copy::adopt_snapshot(c, value.clone())?;
        if let Some(state) = crate::object::dict::of(&mapping) {
            return crate::object::dict::get(c, &state, &key, Value::None);
        }
    }
    attr::call(c, value, "get", vec![key])
}
fn missing(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.call_object(&Value::Builtin("object"), vec![])
    } else {
        Ok(Value::Shared(crate::object::list::new(vec![]).object()))
    }
}
fn dispatch(
    c: &Ctx<'_>,
    namespace: &Value,
    name: &str,
    left: &Value,
    right: &Value,
) -> Result<Option<Value>> {
    let missing = missing(c)?;
    let namespace = if !c.host.exports_containers() {
        crate::object::copy::adopt_snapshot(c, namespace.clone())?
    } else {
        namespace.clone()
    };
    let dispatcher = base::call_on_class(
        c,
        base::Base::Named("builtins", "dict"),
        "get",
        vec![namespace.clone(), Value::str(name), missing.clone()],
        vec![],
    )?;
    if c.host.same_object(&dispatcher, &missing) {
        return Ok(None);
    }
    let method = attr::call(
        c,
        &dispatcher,
        "dispatch",
        vec![c.host.class_of(left)?, c.host.class_of(right)?],
    )?;
    Ok((!nil(c, &method)).then_some(method))
}
fn truth(c: &Ctx<'_>, value: Value) -> Result<Option<bool>> {
    if nil(c, &value) {
        Ok(None)
    } else {
        c.truthy(&value).map(Some)
    }
}
fn raw_subtype(c: &Ctx<'_>, class: &Value, base: &Value) -> Result<bool> {
    if !c.host.is_type(base) {
        return Ok(true);
    }
    Identity::raw_subtype(
        &c.host.class_identity(class)?,
        &c.host.class_identity(base)?,
    )
}
fn user_eq(c: &Ctx<'_>, lhs: &Value, rhs: &Value, handlers: &Value) -> Result<Option<Value>> {
    let (left, right) = (c.host.class_of(lhs)?, c.host.class_of(rhs)?);
    let mut applies = false;
    // Snapshot the keys, as dict.keys() did in the original adapter.
    for key in items(c, &attr::call(c, handlers, "keys", vec![])?)? {
        let values = match c.host.tuple_items(&key) {
            Ok(values) => values,
            Err(_) => {
                applies = true;
                break;
            }
        };
        if values.len() != 2 {
            applies = true;
            break;
        }
        if raw_subtype(c, &left, &values[0])? && raw_subtype(c, &right, &values[1])? {
            applies = true;
            break;
        }
    }
    if !applies {
        return Ok(None);
    }
    let missing = missing(c)?;
    let right_mro = items(c, &attr::get(c, &right, "__mro__")?)?;
    for left in items(c, &attr::get(c, &left, "__mro__")?)? {
        for right in &right_mro {
            let key = Value::Tuple(vec![left.clone(), right.clone()]);
            let method = base::call_on_class(
                c,
                base::Base::Named("builtins", "dict"),
                "get",
                vec![handlers.clone(), key, missing.clone()],
                vec![],
            )?;
            if !c.host.same_object(&method, &missing) {
                let result = c
                    .host
                    .call_object(&method, vec![lhs.clone(), rhs.clone()])?;
                return Ok((!nil(c, &result)).then_some(result));
            }
        }
    }
    Ok(None)
}
pub fn user_relation(
    c: &Ctx<'_>,
    ge: bool,
    lhs: &Value,
    rhs: &Value,
    handlers: &Value,
    namespace: &Value,
) -> Result<Option<bool>> {
    if !ge {
        for (a, b) in [(lhs, rhs), (rhs, lhs)] {
            let user = c
                .host
                .native_expression(a)?
                .is_none_or(|e| matches!(e.node(), bela_core::Node::Opaque(..)));
            if user
                && c.host.optional_attribute(a, "_eval_Eq")?.is_some()
                && let Some(result) = truth(c, attr::call(c, a, "_eval_Eq", vec![b.clone()])?)?
            {
                return Ok(Some(result));
            }
        }
        if slot::len(c, handlers)? != 0
            && let Some(value) = user_eq(c, lhs, rhs, handlers)?
        {
            return c.truthy(&value).map(Some);
        }
    }
    let name = if ge { "_eval_is_ge" } else { "_eval_is_eq" };
    let method = dispatch(c, namespace, name, lhs, rhs)?;
    if let Some(method) = &method
        && let Some(result) = truth(
            c,
            c.host.call_object(method, vec![lhs.clone(), rhs.clone()])?,
        )?
    {
        return Ok(Some(result));
    }
    if !ge
        && let Some(reverse) = dispatch(c, namespace, name, rhs, lhs)?
        && !method
            .as_ref()
            .is_some_and(|method| c.host.same_object(method, &reverse))
        && let Some(result) = truth(
            c,
            c.host
                .call_object(&reverse, vec![rhs.clone(), lhs.clone()])?,
        )?
    {
        return Ok(Some(result));
    }
    Ok(None)
}
fn strict(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    c.host.sympify_with(
        c.core,
        value,
        &crate::context::SympifyOptions {
            strict: true,
            ..Default::default()
        },
    )
}
fn evaluate(c: &Ctx<'_>, options: &[(String, Value)]) -> Result<bool> {
    match options.iter().find(|(k, _)| k == "evaluate") {
        Some((_, value)) if !nil(c, &value) => c.truthy(value),
        _ => Ok(bela_core::parameters::evaluate()),
    }
}
#[inline]
pub fn logic(
    core: &bela_core::Context,
    name: &str,
    args: Vec<Expr>,
    evaluate: bool,
) -> bela_core::Result<Expr> {
    core.logic_new(name, args, evaluate)
}
fn new(c: &Ctx<'_>, a: &Args, kind: u8) -> Result<Value> {
    new_values(c, &a.value(0), &a.value(1), &a.value(2), &a.varkw, kind)
}
pub fn new_values(
    c: &Ctx<'_>,
    class_value: &Value,
    lhs: &Value,
    rhs: &Value,
    options: &[(String, Value)],
    kind: u8,
) -> Result<Value> {
    let sides = (|| Ok((strict(c, &lhs.clone())?, strict(c, &rhs.clone())?)))();
    let (left, right) = match sides {
        Ok(sides) => sides,
        Err(e) if kind == 2 && crate::exception_class(&e) == Some("SympifyError") => {
            return Ok(Value::NotImplemented);
        }
        Err(e) => return Err(e),
    };
    let evaluate = evaluate(c, options)?;
    if evaluate && kind != 2 {
        let handlers =
            c.host
                .module_value("sympy.core.relational", "_IS_EQ", Value::Dict(vec![]))?;
        let namespace = c.host.module_value(
            "sympy.multipledispatch.core",
            "global_namespace",
            Value::Dict(vec![]),
        )?;
        if let Some(value) = user_relation(c, false, &left, &right, &handlers, &namespace)? {
            return Ok(Value::Expr(c.core.boolean(value != (kind == 1))));
        }
    }
    let name = match kind {
        0 => "Equality".into(),
        1 => "Unequality".into(),
        _ => c.string(&attr::get(c, &class_value.clone(), "__name__")?, "name")?,
    };
    Ok(Value::Expr(logic(
        c.core,
        &name,
        vec![c.convert(&left)?, c.convert(&right)?],
        evaluate,
    )?))
}

fn class(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    c.host
        .module_value("sympy.core.relational", name, Value::Class(name.into()))
}
fn nontrivial_bool(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let boolean = c.host.module_value(
        "sympy.logic.boolalg",
        "Boolean",
        Value::Class("Boolean".into()),
    )?;
    let symbol =
        c.host
            .module_value("sympy.core.symbol", "Symbol", Value::Class("Symbol".into()))?;
    Ok(c.host.instance_of(value, &boolean)? && !c.host.instance_of(value, &symbol)?)
}
fn relational_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    relational_new_values(
        c,
        &a.value(0),
        &a.value(1),
        &a.value(2),
        &a.value(3),
        &a.varkw,
    )
}
pub fn relational_new_values(
    c: &Ctx<'_>,
    class_value: &Value,
    lhs: &Value,
    rhs: &Value,
    rop: &Value,
    options: &[(String, Value)],
) -> Result<Value> {
    let relational = class(c, "Relational")?;
    let canonical_base = !c.host.exports_containers()
        && matches!(class_value,
        Value::Class(name) if matches!(name.as_ref(), "core.relational.Relational" | "sympy.core.relational.Relational"));
    if !canonical_base && !c.host.same_object(&class_value, &relational) {
        let name = c.string(&attr::get(c, &class_value, "__name__")?, "name")?;
        return Ok(Value::Expr(logic(
            c.core,
            &name,
            vec![c.sympify_expr(&lhs.clone())?, c.sympify_expr(&rhs.clone())?],
            false,
        )?));
    }
    let operators = if c.host.exports_containers() {
        attr::get(c, &relational, "ValidRelationOperator")?
    } else {
        let mut pairs = vec![(Value::None, class(c, "Equality")?)];
        for (tokens, name) in [
            (&["==", "eq"][..], "Equality"),
            (&["!=", "<>", "ne"][..], "Unequality"),
            (&[">=", "ge"][..], "GreaterThan"),
            (&["<=", "le"][..], "LessThan"),
            (&[">", "gt"][..], "StrictGreaterThan"),
            (&["<", "lt"][..], "StrictLessThan"),
        ] {
            for token in tokens {
                pairs.push((Value::str(token), class(c, name)?));
            }
        }
        Value::Dict(pairs)
    };
    let relation = dict_get(c, &operators, rop.clone())?;
    if nil(c, &relation) {
        return Err(Error::InvalidArgument(format!(
            "Invalid relational operator symbol: {}",
            c.host.repr(&rop.clone())?
        ))
        .into());
    }
    let equality = class(c, "Equality")?;
    let unequality = class(c, "Unequality")?;
    let eq_ne = if c.host.exports_containers() {
        c.host
            .subclass_of(&relation, &Value::Tuple(vec![equality, unequality]))?
    } else {
        c.host.subclass_of(&relation, &equality)? || c.host.subclass_of(&relation, &unequality)?
    };
    if !eq_ne
        && (nontrivial_bool(c, &c.host.sympify(c.core, &lhs.clone())?)?
            || nontrivial_bool(c, &c.host.sympify(c.core, &rhs.clone())?)?)
    {
        return Err(Error::Type(BOOLEAN_RELATIONAL.into()).into());
    }
    if !c.host.exports_containers() {
        let name = c.string(&attr::get(c, &relation, "__name__")?, "name")?;
        let kind = match name.as_str() {
            "Equality" => 0,
            "Unequality" => 1,
            _ => 2,
        };
        return new_values(c, &relation, lhs, rhs, options, kind);
    }
    c.host
        .call_kw_preserving(&relation, vec![lhs.clone(), rhs.clone()], options.to_vec())
}

#[inline]
pub fn unevaluated_difference(
    core: &bela_core::Context,
    left: Expr,
    right: &Expr,
) -> bela_core::Result<Expr> {
    let neg = core.neg(right)?;
    let mut terms = if matches!(left.node(), bela_core::Node::Add(_)) {
        bela_core::order::sympy_args(&left)
    } else {
        vec![left]
    };
    if matches!(neg.node(), bela_core::Node::Add(_)) {
        terms.extend(bela_core::order::sympy_args(&neg));
    } else {
        terms.push(neg);
    }
    core.add_unevaluated(terms)
}
fn rewrite(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let flag = a.value(3);
    let evaluate = if nil(c, &flag) {
        None
    } else {
        Some(c.host.strict_bool(&flag, "evaluate")?)
    };
    let message = "\nEq.rewrite(Add) is deprecated.\n\nFor ``eq = Eq(a, b)`` use ``eq.lhs - eq.rhs`` to obtain\n``a - b``.\n";
    if c.host.exports_containers() {
        // Retain the original compatibility wrapper and its Python frame;
        // the wrapper is part of the observable warning stacklevel.
        c.host.call_function(
            "sympy_bela.printing._compat",
            "sympy_deprecation_warning",
            vec![Value::str(message)],
            vec![
                ("deprecated_since_version".into(), Value::str("1.13")),
                (
                    "active_deprecations_target".into(),
                    Value::str("eq-rewrite-Add"),
                ),
                ("stacklevel".into(), Value::int(5)),
            ],
        )?;
    } else {
        c.host
            .deprecation_warning(message, "1.13", "eq-rewrite-Add", 5)?;
    }
    let (left, right) = (a.value(1), a.value(2));
    if c.host.eq(&left, &Value::int(0))? {
        return Ok(right);
    }
    if c.host.eq(&right, &Value::int(0))? {
        return Ok(left);
    }
    // Conversion precedes the branch, including evaluate=None, as before.
    let (l, r) = (c.convert(&left)?, c.convert(&right)?);
    match evaluate {
        Some(true) => super::slim_co2_assumptions::binary(c, "-", &left, &right),
        None => Err(Error::NotImplemented(
            "Eq.rewrite(Add, evaluate=None) is not supported".into(),
        )
        .into()),
        Some(false) => Ok(Value::Expr(unevaluated_difference(c.core, l, &r)?)),
    }
}
