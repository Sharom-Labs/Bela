//! Matrix intermediate-simplification contexts, distinct from the simplifier.

use crate::object::{attr, class::ClassSpec, generator, instance};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;

crate::register_ops! { DOTPRODSIMP, BODY, ENTER, EXIT, RECREATE, INTERMEDIATE, }
crate::register_classes! { MANAGER, }

pub static DOTPRODSIMP: Op = Op::function(
    "matrices.utilities.dotprodsimp",
    "sympy.matrices.utilities.dotprodsimp",
    &[pos("x", Ty::Any)],
    Ty::Any,
    context,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("dotprodsimp"),
})
.default_object()
.borrow_objects();

pub static BODY: Op = Op::function(
    "matrices.utilities.wrapped.dotprodsimp",
    "sympy.matrices.utilities.dotprodsimp.__wrapped__",
    &[pos("x", Ty::Any)],
    Ty::Any,
    body,
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("dotprodsimp"),
})
.borrow_objects();

pub static MANAGER: ClassSpec = ClassSpec {
    key: "sympy.matrices.utilities._GeneratorContextManager",
    name: "_GeneratorContextManager",
    module: "sympy.matrices.utilities",
    properties: &[],
    methods: &[&ENTER, &EXIT, &RECREATE],
};

fn context(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let manager = Value::Shared(instance::new(&MANAGER, MANAGER.identity()).object());
    let function = c.host.module_value(
        "sympy.matrices.utilities",
        "_dotprodsimp_generator",
        Value::Builtin(BODY.name),
    )?;
    attr::set(c, &manager, "func", function)?;
    attr::set(c, &manager, "args", Value::Tuple(vec![a.value(0)]))?;
    attr::set(
        c,
        &manager,
        "kwds",
        Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object()),
    )?;
    attr::set(c, &manager, "gen", body(c, a)?)?;
    attr::set(c, &manager, "_entered", Value::Bool(false))?;
    Ok(manager)
}

struct Restore(Option<Option<bool>>);
impl Restore {
    fn restore(&mut self) {
        if let Some(old) = self.0.take() {
            bela_matrix::set_dotprodsimp_state(old);
        }
    }
}
impl Drop for Restore {
    fn drop(&mut self) {
        self.restore();
    }
}

fn body(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut restore = Restore(None);
    let mut entered = false;
    Ok(generator::generator(vec![a.value(0)], move |c, locals| {
        if entered {
            restore.restore();
            return Ok(None);
        }
        entered = true;
        let value = &locals[0];
        let state = if value.is_none() || c.host.same_object(value, &Value::None) {
            None
        } else if c.host.same_object(value, &Value::Bool(true)) {
            Some(true)
        } else if c.host.same_object(value, &Value::Bool(false)) {
            Some(false)
        } else {
            return Err(Error::Type(format!(
                "argument 'state': '{}' object cannot be converted to 'PyBool'",
                c.host.type_name(value),
            ))
            .into());
        };
        restore.0 = Some(bela_matrix::dotprodsimp_state());
        bela_matrix::set_dotprodsimp_state(state);
        Ok(Some(Value::None))
    }))
}

fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
    crate::with_iter_host(c.host, || c.host.next_item(iterator))
}

pub static ENTER: Op = Op::method(
    "_GeneratorContextManager.__enter__",
    "sympy.utilities.exceptions.contextlib._GeneratorContextManager.__enter__",
    "_GeneratorContextManager",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        for name in ["args", "kwds", "func"] {
            attr::del(c, &this, name)?;
        }
        let iterator = attr::get(c, &this, "gen")?;
        match next(c, &iterator)? {
            Some(value) => {
                attr::set(c, &this, "_entered", Value::Bool(true))?;
                Ok(value)
            }
            None => Err(Error::Runtime("generator didn't yield".into()).into()),
        }
    },
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
})
.borrow_objects();

pub static EXIT: Op = Op::method(
    "_GeneratorContextManager.__exit__",
    "sympy.utilities.exceptions.contextlib._GeneratorContextManager.__exit__",
    "_GeneratorContextManager",
    &[
        pos("self", Ty::Any),
        pos("typ", Ty::Any),
        pos("value", Ty::Any),
        pos("traceback", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let iterator = attr::get(c, &this, "gen")?;
        let exceptional = !a.value(1).is_none() && !c.host.same_object(&a.value(1), &Value::None);
        if exceptional && !c.truthy(&attr::get(c, &this, "_entered")?)? {
            if let Value::Iter(iterator) = &iterator {
                generator::gc_clear(iterator);
            } else {
                attr::call(c, &iterator, "close", vec![])?;
            }
            return Ok(Value::Bool(false));
        }
        if next(c, &iterator)?.is_some() {
            next(c, &iterator)?;
            return Err(Error::Runtime("generator didn't stop".into()).into());
        }
        Ok(Value::Bool(false))
    },
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
})
.borrow_objects();

pub static RECREATE: Op = Op::method(
    "_GeneratorContextManager._recreate_cm",
    "sympy.utilities.exceptions.contextlib._GeneratorContextManager._recreate_cm",
    "_GeneratorContextManager",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let function = attr::get(c, &this, "func")?;
        let args = attr::get(c, &this, "args")?;
        let kwargs = attr::get(c, &this, "kwds")?;
        let iterator =
            if let Some(value) = c.host.call_expanded(&function, vec![], &args, &kwargs)? {
                value
            } else {
                let mut values = Vec::new();
                let input = c.host.iterator(&args)?;
                while let Some(value) = next(c, &input)? {
                    values.push(value);
                }
                let mut keywords = Vec::new();
                let items = attr::call(c, &kwargs, "items", vec![])?;
                let input = c.host.iterator(&items)?;
                while let Some(pair) = next(c, &input)? {
                    let key = crate::object::slot::get_item(c, &pair, &Value::int(0))?;
                    let value = crate::object::slot::get_item(c, &pair, &Value::int(1))?;
                    keywords.push((c.string(&key, "keyword")?, value));
                }
                crate::object::callable::call(c, &function, &values, &keywords)
                    .ok_or_else(|| Error::Type("object is not callable".into()))??
            };
        let recreated = Value::Shared(instance::new(&MANAGER, MANAGER.identity()).object());
        for (key, value) in [
            ("func", function),
            ("args", args),
            ("kwds", kwargs),
            ("gen", iterator),
            ("_entered", Value::Bool(false)),
        ] {
            attr::set(c, &recreated, key, value)?;
        }
        Ok(recreated)
    },
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
})
.borrow_objects();

pub static INTERMEDIATE: Op = Op::function(
    "_get_intermediate_simp_bool",
    "sympy.matrices.utilities._get_intermediate_simp_bool",
    &[
        opt("default", Ty::Any, Lit::Bool(false)),
        opt("dotprodsimp", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let state = bela_matrix::dotprodsimp_state();
        let arg = a.value(1);
        if c.host.same_object(&arg, &Value::Bool(false)) || state == Some(false) {
            Ok(Value::Bool(false))
        } else if c.host.same_object(&arg, &Value::Bool(true)) || state == Some(true) {
            Ok(Value::Bool(true))
        } else {
            Ok(a.value(0))
        }
    },
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
})
.borrow_objects();
