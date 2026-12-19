//! Propositional knowledge-base methods on the generic dict-subclass layout.
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, iter, set, slot};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, NativeError, Op, Result, Value};

crate::register_ops! { FACTKB_STR, FACTKB_INIT, FACTKB_TELL, FACTKB_DEDUCE, }
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.core.facts.FactKB",
    name: "FactKB",
    module: "sympy.core.facts",
    properties: &[],
    methods: &[&FACTKB_STR, &FACTKB_INIT, &FACTKB_TELL, &FACTKB_DEDUCE],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::DictSubclass,
};
pub fn none(c: &Ctx<'_>, v: &Value) -> bool {
    c.host.same_object(v, &Value::None)
}
pub fn next(c: &Ctx<'_>, it: &Value) -> Result<Option<Value>> {
    match it {
        Value::Iter(f) => (f.lock().expect("iterator lock"))(),
        _ => c.host.next_object(it),
    }
}
pub use crate::iter_support::unpack;
pub fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let mut values = unpack(c, value, 2)?;
    Ok((values.remove(0), values.remove(0)))
}

/// Implicit str of a native instance consults its class, not an instance shadow.
/// Runtime objects retain the runtime's own str slot.
pub fn source_str(c: &Ctx<'_>, value: &Value) -> Result<String> {
    if !c.host.exports_containers()
        && let Some(state) = crate::object::instance::of(value)
        && let crate::object::instance::Split::Native(_, spec, _) =
            crate::object::instance::split(&state)?
        && let Some(op) = crate::object::class::find_method(spec, "__str__")
    {
        let text = attr::invoke(c, op, value.clone(), vec![])?;
        if let Value::Str(text) = text {
            return Ok(text.to_string());
        }
        return Err(bela_core::Error::Type(format!(
            "__str__ returned non-string (type {})",
            c.host.type_name(&text)
        ))
        .into());
    }
    c.host.to_str(value)
}
pub fn str_(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let items = attr::call(c, &a.value(0), "items", vec![])?;
    let sorted = if c.host.exports_containers() {
        c.host
            .call_function("builtins", "sorted", vec![items], vec![])?
    } else {
        let items = iter::items(c, &items)?;
        Value::List(crate::iter_support::sorted_by(items, |x, y| {
            c.host.compare("<", x, y)
        })?)
    };
    let mut lines = Vec::new();
    for item in iter::items(c, &sorted)? {
        if c.host.exports_containers() {
            let line = c.host.call_method_preserving(
                &Value::str("\t%s: %s"),
                "__mod__",
                vec![item],
                vec![],
            )?;
            lines.push(c.host.to_str(&line)?);
        } else {
            // The constant two-placeholder format consumes a tuple, not an
            // arbitrary iterable. Native dict.items produces exact tuples.
            let Value::Tuple(fields) = item else {
                return Err(bela_core::Error::Type(
                    "not enough arguments for format string".into(),
                )
                .into());
            };
            if fields.len() != 2 {
                return Err(bela_core::Error::Type(
                    if fields.len() < 2 {
                        "not enough arguments for format string"
                    } else {
                        "not all arguments converted during string formatting"
                    }
                    .into(),
                )
                .into());
            }
            lines.push(format!(
                "\t{}: {}",
                source_str(c, &fields[0])?,
                source_str(c, &fields[1])?
            ));
        }
    }
    Ok(Value::str(&format!("{{\n{}}}", lines.join(",\n"))))
}
pub fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Source does NOT clear the builtin dict on reinitialization.
    attr::set(c, &a.value(0), "rules", a.value(1))?;
    Ok(Value::None)
}
pub fn tell(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, k, v) = (a.value(0), a.value(1), a.value(2));
    if slot::contains(c, &this, &k)? && !none(c, &slot::get_item(c, &this, &k)?) {
        if c.truthy(
            &c.host
                .rich_compare("==", &slot::get_item(c, &this, &k)?, &v)?,
        )? {
            return Ok(Value::Bool(false));
        }
        // Raising does not stringify the retained arguments in Python.
        let message = if c.host.exports_containers() {
            String::new()
        } else {
            format!(
                "{}, {}={}",
                source_str(c, &this)?,
                source_str(c, &k)?,
                source_str(c, &v)?
            )
        };
        return Err(NativeError::Raised {
            module: CLASS.module,
            class: "InconsistentAssumptions",
            args: vec![this, k, v],
            message,
        });
    }
    slot::set_item(c, &this, k, v)?;
    Ok(Value::Bool(true))
}
pub fn deduce(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut facts = a.value(1);
    let full = attr::get(c, &attr::get(c, &this, "rules")?, "full_implications")?;
    let triggers = attr::get(c, &attr::get(c, &this, "rules")?, "beta_triggers")?;
    let beta = attr::get(c, &attr::get(c, &this, "rules")?, "beta_rules")?;
    let is_dict = if c.host.exports_containers() {
        c.host
            .instance_of(&facts, &Value::Class("builtins.dict".into()))?
    } else {
        matches!(facts, Value::Dict(_))
            || crate::object::dict::of(&facts).is_some()
            || crate::object::instance::base(&facts)?
                .as_ref()
                .is_some_and(|b| crate::object::dict::of(b).is_some())
    };
    if is_dict {
        facts = match facts {
            // An ABI literal dict is immutable data, not a caller subclass;
            // its items view cannot escape this local iteration.
            Value::Dict(entries) if !c.host.exports_containers() => Value::List(
                entries
                    .into_iter()
                    .map(|(k, v)| Value::Tuple(vec![k, v]))
                    .collect(),
            ),
            _ => attr::call(c, &facts, "items", vec![])?,
        };
    }
    while c.truthy(&facts)? {
        let may = Value::Shared(set::new(c, set::Flavor::Set)?.object());
        let it = iter::of(c, &facts)?;
        while let Some(item) = next(c, &it)? {
            let (k, v) = pair(c, &item)?;
            let told = attr::call(c, &this, "_tell", vec![k.clone(), v.clone()])?;
            if !c.truthy(&told)? || none(c, &v) {
                continue;
            }
            let route = Value::Tuple(vec![k.clone(), v.clone()]);
            let implications = slot::get_item(c, &full, &route)?;
            let it = iter::of(c, &implications)?;
            while let Some(item) = next(c, &it)? {
                let (key, value) = pair(c, &item)?;
                attr::call(c, &this, "_tell", vec![key, value])?;
            }
            // Bind update before evaluating its argument, as in the source call.
            if c.host.exports_containers() {
                let update = attr::get(c, &may, "update")?;
                let incoming = slot::get_item(c, &triggers, &route)?;
                c.host
                    .call_method_preserving(&update, "__call__", vec![incoming], vec![])?;
            } else {
                // A fresh exact native set has no observable descriptor lookup.
                let incoming = slot::get_item(c, &triggers, &route)?;
                attr::call(c, &may, "update", vec![incoming])?;
            }
        }
        // This fresh local list never escapes or aliases a caller object.
        facts = Value::List(Vec::new());
        let it = iter::of(c, &may)?;
        while let Some(index) = next(c, &it)? {
            let (condition, implied) = pair(c, &slot::get_item(c, &beta, &index)?)?;
            let conditions = iter::of(c, &condition)?;
            let mut all = true;
            while let Some(item) = next(c, &conditions)? {
                let (k, v) = pair(c, &item)?;
                if !c
                    .host
                    .same_object(&attr::call(c, &this, "get", vec![k])?, &v)
                {
                    all = false;
                    break;
                }
            }
            if all && let Value::List(pending) = &mut facts {
                pending.push(implied);
            }
        }
    }
    Ok(Value::None)
}
macro_rules! method {
    ($id:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("FactKB.", $name),
            concat!("sympy.core.facts.FactKB.", $name),
            "FactKB",
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
method!(FACTKB_STR, "__str__", &[pos("self", Ty::Any)], str_);
method!(
    FACTKB_INIT,
    "__init__",
    &[pos("self", Ty::Any), pos("rules", Ty::Any)],
    init
);
method!(
    FACTKB_TELL,
    "_tell",
    &[pos("self", Ty::Any), pos("k", Ty::Any), pos("v", Ty::Any)],
    tell
);
method!(
    FACTKB_DEDUCE,
    "deduce_all_facts",
    &[pos("self", Ty::Any), pos("facts", Ty::Any)],
    deduce
);
