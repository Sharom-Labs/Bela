//! Operation-local object protocols for continuum schematic preparation.
//! These are borrowed kernel values, not exported classes, profiles or frames.
use crate::object::{attr, base, slot};
use crate::{Arith, Ctx, Result, Value};
use bela_core::Error;

#[derive(Clone)]
pub(super) struct Object<'c> {
    c: &'c Ctx<'c>,
    pub(super) value: Value,
}
pub(super) trait Input {
    fn value(self) -> Value;
}
impl Input for Value {
    fn value(self) -> Value {
        self
    }
}
impl Input for Object<'_> {
    fn value(self) -> Value {
        self.value
    }
}
impl Input for &Object<'_> {
    fn value(self) -> Value {
        self.value.clone()
    }
}
impl Input for &str {
    fn value(self) -> Value {
        Value::str(self)
    }
}
impl Input for String {
    fn value(self) -> Value {
        Value::str(&self)
    }
}
impl Input for bool {
    fn value(self) -> Value {
        Value::Bool(self)
    }
}
impl Input for f64 {
    fn value(self) -> Value {
        Value::Float(self)
    }
}
macro_rules! integers { ($($ty:ty),*) => { $(impl Input for $ty {
    fn value(self) -> Value { Value::int(self as i64) }
})* }; }
integers!(i32, i64, usize);

pub(super) trait Arguments {
    fn values(self, c: &Ctx<'_>) -> Result<Vec<Value>>;
}
impl Arguments for () {
    fn values(self, _: &Ctx<'_>) -> Result<Vec<Value>> {
        Ok(vec![])
    }
}
impl Arguments for Vec<Value> {
    fn values(self, _: &Ctx<'_>) -> Result<Vec<Value>> {
        Ok(self)
    }
}
impl Arguments for Object<'_> {
    fn values(self, c: &Ctx<'_>) -> Result<Vec<Value>> {
        if !c.host.exports_containers() {
            if let Value::Shared(owner) = &self.value {
                if let Some(data) = owner.typed::<crate::physics_data::Container>() {
                    if let Value::Tuple(items) = crate::physics_data::read(&data)? {
                        return Ok(items);
                    }
                }
            }
        }
        c.host.tuple_items(&self.value)
    }
}
macro_rules! arguments { ($($name:ident),+) => {
    impl<$($name: Input),+> Arguments for ($($name,)+) {
        #[allow(non_snake_case)]
        fn values(self, _: &Ctx<'_>) -> Result<Vec<Value>> {
            let ($($name,)+) = self;
            Ok(vec![$($name.value(),)+])
        }
    }
}; }
arguments!(A);
arguments!(A, B);
arguments!(A, B, C);
arguments!(A, B, C, D);
arguments!(A, B, C, D, E);
arguments!(A, B, C, D, E, F);

impl<'c> Object<'c> {
    pub(super) fn new(c: &'c Ctx<'c>, value: Value) -> Self {
        Self { c, value }
    }
    pub(super) fn context(&self) -> &'c Ctx<'c> {
        self.c
    }
    pub(super) fn getattr(&self, name: &str) -> Result<Self> {
        attr::get(self.c, &self.value, name).map(|v| Self::new(self.c, v))
    }
    pub(super) fn setattr(&self, name: &str, value: impl Input) -> Result<()> {
        attr::set(self.c, &self.value, name, value.value())
    }
    pub(super) fn get_item(&self, key: impl Input) -> Result<Self> {
        slot::get_item(self.c, &self.value, &key.value()).map(|v| Self::new(self.c, v))
    }
    pub(super) fn set_item(&self, key: impl Input, value: impl Input) -> Result<()> {
        slot::set_item(self.c, &self.value, key.value(), value.value())
    }
    pub(super) fn contains(&self, key: impl Input) -> Result<bool> {
        slot::contains(self.c, &self.value, &key.value())
    }
    pub(super) fn len(&self) -> Result<usize> {
        slot::len(self.c, &self.value)
    }
    pub(super) fn is_truthy(&self) -> Result<bool> {
        self.c.host.truthy(&self.value)
    }
    pub(super) fn is_none(&self) -> bool {
        self.c.host.same_object(&self.value, &Value::None)
    }
    pub(super) fn call_method0(&self, name: &str) -> Result<Self> {
        self.call_method1(name, ())
    }
    pub(super) fn call_method1(&self, name: &str, args: impl Arguments) -> Result<Self> {
        attr::call(self.c, &self.value, name, args.values(self.c)?).map(|v| Self::new(self.c, v))
    }
    pub(super) fn call1(&self, args: impl Arguments) -> Result<Self> {
        self.call(args, None)
    }
    pub(super) fn call(&self, args: impl Arguments, kwargs: Option<&Self>) -> Result<Self> {
        let args = args.values(self.c)?;
        let mut keywords = vec![];
        if let Some(kwargs) = kwargs {
            let iterator = kwargs.call_method0("items")?.try_iter()?;
            for pair in iterator {
                let pair = pair?;
                let key = pair.get_item(0)?.string()?;
                keywords.push((key, pair.get_item(1)?.value));
            }
        }
        base::construct(self.c, &self.value, args, keywords).map(|v| Self::new(self.c, v))
    }
    fn binary(&self, op: &str, rhs: impl Input) -> Result<Self> {
        let rhs = rhs.value();
        if let Some(value) = self.c.host.binary_object(op, &self.value, &rhs)? {
            return Ok(Self::new(self.c, value));
        }
        let value = match op {
            "+" => crate::raw_ops::binary(self.c, Arith::Add, &self.value, &rhs)?,
            "-" => crate::raw_ops::binary(self.c, Arith::Sub, &self.value, &rhs)?,
            "*" => crate::raw_ops::binary(self.c, Arith::Mul, &self.value, &rhs)?,
            "/" => crate::raw_ops::true_divide(self.c, &self.value, &rhs)?,
            _ => return Err(Error::Unsupported(format!("continuum binary {op}")).into()),
        };
        Ok(Self::new(self.c, value))
    }
    pub(super) fn add(&self, rhs: impl Input) -> Result<Self> {
        self.binary("+", rhs)
    }
    pub(super) fn sub(&self, rhs: impl Input) -> Result<Self> {
        self.binary("-", rhs)
    }
    pub(super) fn mul(&self, rhs: impl Input) -> Result<Self> {
        self.binary("*", rhs)
    }
    pub(super) fn div(&self, rhs: impl Input) -> Result<Self> {
        self.binary("/", rhs)
    }
    pub(super) fn pow(&self, exponent: usize) -> Result<Self> {
        let exp = Value::int(exponent as i64);
        let value = if let Some(value) = self.c.host.binary_object("**", &self.value, &exp)? {
            value
        } else {
            crate::raw_ops::natural_power(self.c, &self.value, exponent)?
        };
        Ok(Self::new(self.c, value))
    }
    pub(super) fn neg(&self) -> Result<Self> {
        let value = if let Some(value) = self.c.host.unary_object("-", &self.value)? {
            value
        } else {
            crate::raw_ops::negate(self.c, &self.value)?
        };
        Ok(Self::new(self.c, value))
    }
    fn compare(&self, op: &str, rhs: impl Input) -> Result<bool> {
        self.c.host.compare(op, &self.value, &rhs.value())
    }
    pub(super) fn eq(&self, rhs: impl Input) -> Result<bool> {
        self.c.host.eq(&self.value, &rhs.value())
    }
    pub(super) fn ne(&self, rhs: impl Input) -> Result<bool> {
        let rhs = rhs.value();
        if self.c.host.same_object(&self.value, &rhs) {
            return Ok(false);
        }
        let result = self.c.host.rich_compare("!=", &self.value, &rhs)?;
        self.c.host.truthy(&result)
    }
    pub(super) fn lt(&self, rhs: impl Input) -> Result<bool> {
        self.compare("<", rhs)
    }
    pub(super) fn gt(&self, rhs: impl Input) -> Result<bool> {
        self.compare(">", rhs)
    }
    pub(super) fn ge(&self, rhs: impl Input) -> Result<bool> {
        self.compare(">=", rhs)
    }
    pub(super) fn le(&self, rhs: impl Input) -> Result<Self> {
        self.c
            .host
            .rich_compare("<=", &self.value, &rhs.value())
            .map(|v| Self::new(self.c, v))
    }
    pub(super) fn class(&self) -> Result<Self> {
        self.c
            .host
            .class_of(&self.value)
            .map(|v| Self::new(self.c, v))
    }
    pub(super) fn is(&self, rhs: &Self) -> bool {
        self.c.host.same_object(&self.value, &rhs.value)
    }
    pub(super) fn string(&self) -> Result<String> {
        self.c
            .string_value(&self.value)
            .ok_or_else(|| Error::Type("expected str".into()).into())
    }
    pub(super) fn str(&self) -> Result<String> {
        self.c.host.to_str(&self.value)
    }
    pub(super) fn try_iter(&self) -> Result<Objects<'c>> {
        Ok(Objects {
            c: self.c,
            iterator: self.c.host.iterator(&self.value)?,
        })
    }
}
pub(super) struct Objects<'c> {
    c: &'c Ctx<'c>,
    iterator: Value,
}
impl<'c> Iterator for Objects<'c> {
    type Item = Result<Object<'c>>;
    fn next(&mut self) -> Option<Self::Item> {
        self.c
            .host
            .next_slot_object(&self.iterator)
            .transpose()
            .map(|v| v.map(|v| Object::new(self.c, v)))
    }
}

pub(super) fn own<'c>(c: &'c Ctx<'c>, value: Value) -> Result<Object<'c>> {
    c.host.own_container(&value).map(|v| Object::new(c, v))
}
pub(super) fn tuple<'c>(
    c: &'c Ctx<'c>,
    items: impl IntoIterator<Item = Object<'c>>,
) -> Result<Object<'c>> {
    own(
        c,
        Value::Tuple(items.into_iter().map(|v| v.value).collect()),
    )
}
pub(super) fn new_list<'c>(c: &'c Ctx<'c>, items: Vec<Object<'c>>) -> Result<Object<'c>> {
    own(c, Value::List(items.into_iter().map(|v| v.value).collect()))
}
pub(super) fn kw<'c>(c: &'c Ctx<'c>, items: &[(&str, Object<'c>)]) -> Result<Object<'c>> {
    own(
        c,
        Value::Dict(
            items
                .iter()
                .map(|(k, v)| (Value::str(k), v.value.clone()))
                .collect(),
        ),
    )
}
pub(super) fn global<'c>(c: &'c Ctx<'c>, module: &str, name: &str) -> Result<Object<'c>> {
    let native = match (module, name) {
        ("sympy", "pi") => Value::Expr(c.core.pi()),
        ("sympy", "oo") => Value::Expr(c.core.oo()),
        _ => Value::Class(name.into()),
    };
    base::global_value(c, module, name, native).map(|v| Object::new(c, v))
}
