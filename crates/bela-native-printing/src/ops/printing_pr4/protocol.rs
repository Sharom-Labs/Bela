//! Runtime primitives used by the shared source planner. No Python object is
//! snapshotted into a replacement class/profile or mathematical closure.
static LAMBDAREPR: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("lambdarepr");

use crate::object::{attr, base, dict, slot};
use crate::{Ctx, Result, Value};

pub fn nil(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}
pub fn string(c: &Ctx<'_>, value: &Value) -> Result<String> {
    match c.string_value(value) {
        Some(s) => Ok(s),
        None => c.host.to_str(value),
    }
}
pub fn kind(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    c.host.builtin_type_is(value, name, false)
}
pub fn values(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let it = c.host.iterator(value)?;
    let mut out = vec![];
    while let Some(value) = c.host.next_object(&it)? {
        out.push(value);
    }
    Ok(out)
}
pub fn dictionary(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.dictionary(vec![])
    } else {
        Ok(Value::Shared(dict::new(dict::Flavor::Dict).object()))
    }
}
pub fn put(c: &Ctx<'_>, target: &Value, key: Value, value: Value) -> Result<()> {
    slot::set_item(c, target, key, value)
}
pub fn builtin_call(
    c: &Ctx<'_>,
    kind: &'static str,
    method: &str,
    args: Vec<Value>,
) -> Result<Value> {
    if c.host.exports_containers() {
        // Recover the actual builtin from a fresh primitive, not a mutable
        // builtins namespace binding. This is a storage descriptor call.
        let empty = if kind == "dict" {
            Value::Dict(vec![])
        } else {
            Value::List(vec![])
        };
        let class = c.host.class_of(&empty)?;
        let function = attr::get(c, &class, method)?;
        return c.host.call_kw_preserving(&function, args, vec![]);
    }
    base::call_on_class(c, base::Base::Named("builtins", kind), method, args, vec![])
}
pub fn builtin_list_iter(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    builtin_call(c, "list", "__iter__", vec![value.clone()])
}
pub fn source_class(c: &Ctx<'_>, module: &str, name: &str) -> Result<Value> {
    c.host.module_value(module, name, Value::Class(name.into()))
}

pub struct Names {
    pub basic: Value,
    pub expr: Value,
    pub dummy: Value,
    pub function: Value,
    pub derivative: Value,
    pub matrix_base: Value,
    pub sympify: Value,
    pub storage_iter: Option<Value>,
}
impl Names {
    /// Actual captured runtime objects, not class-name profiles or snapshots.
    pub fn captured(b: &[Value]) -> Self {
        Self {
            basic: b[0].clone(),
            expr: b[1].clone(),
            dummy: b[2].clone(),
            function: b[3].clone(),
            derivative: b[4].clone(),
            matrix_base: b[5].clone(),
            sympify: b[6].clone(),
            storage_iter: None,
        }
    }
    pub fn new(c: &Ctx<'_>) -> Result<Self> {
        Ok(Self {
            basic: source_class(c, "sympy.core", "Basic")?,
            expr: source_class(c, "sympy.core", "Expr")?,
            dummy: source_class(c, "sympy.core", "Dummy")?,
            function: source_class(c, "sympy.core", "Function")?,
            derivative: source_class(c, "sympy.core", "Derivative")?,
            matrix_base: source_class(c, "sympy.matrices.matrixbase", "MatrixBase")?,
            sympify: c.host.module_value("sympy.core", "sympify", Value::None)?,
            storage_iter: None,
        })
    }
    /// The actual typed runtime cursor, or the C model's builtin storage.
    pub fn dict_iter(&self, c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
        if let Some(factory) = &self.storage_iter {
            return c.call_value(factory, vec![value.clone()]).map(Some);
        }
        c.host.builtin_dict_iterator(value)
    }
    pub fn iterable(&self, c: &Ctx<'_>, value: &Value) -> Result<bool> {
        if let Some(flag) = c.host.optional_attribute(value, "_iterable")? {
            return c.truthy(&flag);
        }
        if c.host.iterator(value).is_err() {
            return Ok(false);
        }
        Ok(!(kind(c, value, "str")? || kind(c, value, "dict")?))
    }
    fn sequence(&self, c: &Ctx<'_>, value: &Value) -> Result<bool> {
        Ok(
            (attr::has(c, value, "__getitem__")? && self.iterable(c, value)?)
                || kind(c, value, "set")?,
        )
    }
    pub fn flatten(&self, c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
        let it = c.host.iterator(value)?;
        let mut out = vec![];
        while let Some(value) = c.host.next_object(&it)? {
            if self.sequence(c, &value)? {
                let inner = c.host.optional_attribute(&value, "args")?.unwrap_or(value);
                out.extend(self.flatten(c, &inner)?);
            } else {
                out.push(value);
            }
        }
        Ok(out)
    }
    pub fn basic(&self, c: &Ctx<'_>, value: &Value) -> Result<bool> {
        c.host.instance_of(value, &self.basic)
    }
    pub fn dummy(&self, c: &Ctx<'_>) -> Result<Value> {
        if !c.host.exports_containers()
            && matches!(&self.dummy, Value::Class(name) if name.as_ref()=="Dummy")
        {
            return Ok(Value::Expr(c.core.dummy(None, &[], None)?));
        }
        c.call_value(&self.dummy, vec![])
    }
    pub fn sympify(&self, c: &Ctx<'_>, value: &Value) -> Result<Value> {
        if self.sympify.is_none() {
            c.host.sympify(c.core, value)
        } else {
            c.call_value(&self.sympify, vec![value.clone()])
        }
    }
}

pub enum Printer {
    Lambda,
    Runtime(Value),
}
impl Printer {
    pub fn print(&self, c: &Ctx<'_>, value: &Value) -> Result<String> {
        let result = match self {
            Self::Runtime(printer) => c.call_value(printer, vec![value.clone()])?,
            Self::Lambda => LAMBDAREPR.run(
                c,
                &crate::bind(
                    &LAMBDAREPR,
                    vec![value.clone()],
                    Vec::<(String, Value)>::new(),
                )?,
            )?,
        };
        string(c, &result)
    }
}
pub fn inspect(c: &Ctx<'_>, name: &str, value: &Value) -> Result<bool> {
    let function = c.host.module_value("inspect", name, Value::None)?;
    if !function.is_none() {
        let result = c.call_value(&function, vec![value.clone()])?;
        return c.truthy(&result);
    }
    Ok(if name == "isfunction" {
        c.host.is_function(value)
    } else {
        c.host.is_type(value)
    })
}
pub fn recursive(c: &Ctx<'_>, n: &Names, printer: &Printer, value: &Value) -> Result<String> {
    if n.basic(c, value)? || c.host.instance_of(value, &n.matrix_base)? {
        return printer.print(c, value);
    }
    if n.iterable(c, value)? {
        let (left, right) = if kind(c, value, "list")? {
            ("[", "]")
        } else if c.host.is_tuple(value)? {
            if c.host.tuple_items(value)?.is_empty() {
                return Ok("()".into());
            }
            ("(", ",)")
        } else {
            return Err(bela_core::Error::NotImplemented(format!(
                "unhandled type: {}, {}",
                c.host.repr(&c.host.class_of(value)?)?,
                c.host.to_str(value)?
            ))
            .into());
        };
        let it = c.host.iterator(value)?;
        let mut parts = vec![];
        while let Some(value) = c.host.next_object(&it)? {
            parts.push(recursive(c, n, printer, &value)?);
        }
        return Ok(format!("{left}{}{right}", parts.join(", ")));
    }
    if let Some(s) = c.string_value(value) {
        return Ok(s);
    }
    printer.print(c, value)
}
fn nodes(c: &Ctx<'_>, n: &Names, value: &Value) -> Result<f64> {
    if let Some(e) = c.host.native_expression(value)? {
        return Ok(bela_core::order::node_count(&e));
    }
    if kind(c, value, "bool")? {
        return Ok(0.0);
    }
    if kind(c, value, "dict")? {
        let mut count = 1.0;
        let it = n.dict_iter(c, value)?.expect("dictionary storage");
        while let Some(pair) = c.host.next_object(&it)? {
            let pair = c.host.tuple_items(&pair)?;
            count += nodes(c, n, &pair[0])? + nodes(c, n, &pair[1])?;
        }
        return Ok(count);
    }
    if n.iterable(c, value)? {
        let it = c.host.iterator(value)?;
        let mut count = 1.0;
        while let Some(value) = c.host.next_object(&it)? {
            count += nodes(c, n, &value)?;
        }
        return Ok(count);
    }
    Ok(1.0)
}
pub fn ordered_indexes(c: &Ctx<'_>, n: &Names, args: &[Value]) -> Result<Vec<usize>> {
    #[derive(PartialEq, PartialOrd)]
    enum Key {
        Native(bela_core::order::Key),
        Other(String),
    }
    let mut keys = vec![];
    for (i, arg) in args.iter().enumerate() {
        let key = match c.host.native_expression(arg)? {
            Some(e) => Key::Native(bela_core::order::sort_key(&e)),
            None => Key::Other(c.host.to_str(arg)?),
        };
        keys.push((nodes(c, n, arg)? + 2.0, key, i));
    }
    keys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Ok(keys.into_iter().map(|(_, _, i)| i).collect())
}
