//! Small shared object programs, executable on native values or runtime objects.
//! Policy belongs to the owner which supplies the program. Runtime executors
//! implement only ordinary language operations and may decline altogether.
use super::{attr, base, iter, list, slot};
use crate::{Ctx, Result, Value};

pub enum Expr {
    Argument(usize),
    Local(usize),
    Attribute(&'static Expr, &'static str),
    Global(&'static str, &'static str, &'static str),
    GlobalClass(&'static str, &'static str, &'static super::class::ClassSpec),
    Tuple(&'static [Expr]),
    Hash(&'static Expr),
    Call(&'static Expr, &'static [Expr]),
    /// Invoke a method protocol, including inherited native builtin methods.
    CallMethod(&'static Expr, &'static str, &'static [Expr]),
    List(&'static [Expr]),
    Integer(i64),
    /// Builtin list repetition by an index-sized count, not general __mul__.
    RepeatList(&'static [Expr], &'static Expr),
}
pub enum Statement {
    Assign(usize, Expr),
    SetItem(Expr, Expr, Expr),
    SetAttribute(Expr, &'static str, Expr),
    /// Call a lexically scoped super method on argument values. Restricting
    /// operands to already-bound arguments avoids changing evaluation order
    /// around descriptor lookup (arbitrary expressions need separate nodes).
    CallSuper {
        defined_in: &'static super::class::ClassSpec,
        receiver: usize,
        method: &'static str,
        arguments: &'static [usize],
    },
    /// Append to a program-created builtin list, never a user method lookup.
    ListAppend(Expr, Expr),
    For {
        local: usize,
        iterable: Expr,
        body: &'static [Statement],
    },
    /// Return the selected object unless it is the language's None singleton.
    ReturnIfNotNone(Expr),
    Return(Expr),
}
pub struct Program {
    /// Optional whole owner operation. None may be returned only before any
    /// observable side effect, to request the source body unchanged.
    pub native_body: Option<fn(&Ctx<'_>, &[Value]) -> Result<Option<Value>>>,
    /// Optional direct-runtime transport guard. Explicit run() calls still
    /// execute this body normally on their supplied native or hosted values.
    pub runtime_owner: Option<&'static super::class::ClassSpec>,
    pub parameters: usize,
    pub locals: usize,
    pub body: &'static [Statement],
}
impl Program {
    pub fn run(&'static self, c: &Ctx<'_>, args: &[Value]) -> Result<Value> {
        if let Some(value) = c.host.execute_object_program(c, self, args)? {
            return Ok(value);
        }
        let mut frame = Frame {
            c,
            args,
            locals: vec![Value::None; self.locals],
        };
        Ok(frame.block(self.body)?.unwrap_or(Value::None))
    }
}
struct Frame<'a, 'c> {
    c: &'a Ctx<'c>,
    args: &'a [Value],
    locals: Vec<Value>,
}
impl Frame<'_, '_> {
    fn expression(&mut self, expression: &Expr) -> Result<Value> {
        Ok(match expression {
            Expr::Argument(i) => self.args[*i].clone(),
            Expr::Local(i) => self.locals[*i].clone(),
            Expr::Attribute(object, name) => {
                let object = self.expression(object)?;
                attr::get(self.c, &object, name)?
            }
            Expr::Global(module, name, builtin) => {
                base::global_value(self.c, module, name, Value::Builtin(builtin))?
            }
            Expr::GlobalClass(module, name, class) => {
                base::global_value(self.c, module, name, Value::ClassIdentity(class.identity()))?
            }
            Expr::Tuple(items) => Value::Tuple(
                items
                    .iter()
                    .map(|item| self.expression(item))
                    .collect::<Result<_>>()?,
            ),
            Expr::Hash(value) => {
                let value = self.expression(value)?;
                Value::int(self.c.host.hash_value(&value)?)
            }
            Expr::CallMethod(object, name, args) => {
                let object = self.expression(object)?;
                let c = self.c;
                return attr::call_lazy(c, &object, name, || {
                    args.iter().map(|arg| self.expression(arg)).collect()
                });
            }
            Expr::Call(function, args) => {
                // Selection precedes argument evaluation; neither is hoisted
                // across another expression or a caller's indexing callback.
                let function = self.expression(function)?;
                let args = args
                    .iter()
                    .map(|arg| self.expression(arg))
                    .collect::<Result<Vec<_>>>()?;
                if matches!(function, Value::Builtin("range")) && args.len() == 1 {
                    // Native one-argument range (unbounded integer endpoints).
                    let stop = self.c.host.index_integer(&args[0])?.to_big();
                    let mut index = num_bigint::BigInt::from(0);
                    Value::iter(move || {
                        if index >= stop {
                            return Ok(None);
                        }
                        let value = Value::Int(bela_core::Integer::from_big(index.clone()));
                        index += 1;
                        Ok(Some(value))
                    })
                } else if matches!(function, Value::Builtin("tuple")) {
                    super::construct::construct_like(self.c, &Value::Tuple(vec![]), args, vec![])?
                } else if matches!(function, Value::Builtin("hash")) && args.len() == 1 {
                    Value::int(super::key::hash(&args[0])?)
                } else if matches!(function, Value::Builtin("frozenset")) && args.len() == 1 {
                    Value::Shared(
                        super::set::from_iterable(self.c, super::set::Flavor::FrozenSet, &args[0])?
                            .object(),
                    )
                } else if matches!(function, Value::Builtin("set")) {
                    super::construct::construct_like(self.c, &Value::Set(vec![]), args, vec![])?
                } else {
                    base::construct(self.c, &function, args, vec![])?
                }
            }
            Expr::Integer(value) => Value::int(*value),
            Expr::RepeatList(items, count) => {
                use num_traits::ToPrimitive;
                let items = items
                    .iter()
                    .map(|item| self.expression(item))
                    .collect::<Result<Vec<_>>>()?;
                let count = self.expression(count)?;
                let index = self.c.host.index_integer(&count)?;
                let count = index
                    .to_big()
                    .to_isize()
                    .ok_or_else(|| {
                        bela_core::Error::Overflow(format!(
                            "cannot fit '{}' into an index-sized integer",
                            self.c.host.type_name(&count)
                        ))
                    })?
                    .max(0) as usize;
                let length = count
                    .checked_mul(items.len())
                    .ok_or(crate::NativeError::Memory)?;
                let mut repeated = Vec::new();
                repeated
                    .try_reserve_exact(length)
                    .map_err(|_| crate::NativeError::Memory)?;
                if !items.is_empty() {
                    for _ in 0..count {
                        repeated.extend(items.iter().cloned());
                    }
                }
                Value::Shared(list::new(repeated).object())
            }
            Expr::List(items) => {
                let items = items
                    .iter()
                    .map(|item| self.expression(item))
                    .collect::<Result<Vec<_>>>()?;
                Value::Shared(list::new(items).object())
            }
        })
    }
    fn block(&mut self, statements: &[Statement]) -> Result<Option<Value>> {
        for statement in statements {
            match statement {
                Statement::Assign(local, expression) => {
                    self.locals[*local] = self.expression(expression)?
                }
                Statement::SetItem(object, key, value) => {
                    let value = self.expression(value)?;
                    let object = self.expression(object)?;
                    let key = self.expression(key)?;
                    // Native lists support scalar indexing here. A slice with
                    // a literal non-iterable RHS still runs slice index hooks
                    // before raising the builtin assignment error.
                    if list::of(&object).is_some()
                        && matches!(value, Value::Int(_))
                        && let Value::Slice(slice) = &key
                    {
                        slice.unpack(self.c)?;
                        let message = if self.c.host.cpython_minor() >= 14 {
                            "must assign iterable to extended slice"
                        } else {
                            "can only assign an iterable"
                        };
                        return Err(bela_core::Error::Type(message.into()).into());
                    }
                    slot::set_item(self.c, &object, key, value)?;
                }
                Statement::SetAttribute(object, name, value) => {
                    let value = self.expression(value)?;
                    let object = self.expression(object)?;
                    attr::set(self.c, &object, name, value)?;
                }
                Statement::CallSuper {
                    defined_in,
                    receiver,
                    method,
                    arguments,
                } => {
                    base::call_super(
                        self.c,
                        &self.args[*receiver],
                        base::Base::Native(defined_in),
                        method,
                        arguments
                            .iter()
                            .map(|index| self.args[*index].clone())
                            .collect(),
                        vec![],
                    )?;
                }
                Statement::ListAppend(object, value) => {
                    let object = self.expression(object)?;
                    let value = self.expression(value)?;
                    let state = list::of(&object)
                        .ok_or_else(|| bela_core::Error::Type("expected a builtin list".into()))?;
                    list::append(&state, value)?;
                }
                Statement::For {
                    local,
                    iterable,
                    body,
                } => {
                    let iterable = self.expression(iterable)?;
                    let iterator = iter::of(self.c, &iterable)?;
                    while let Some(value) = self.c.host.next_object(&iterator)? {
                        self.locals[*local] = value;
                        if let Some(value) = self.block(body)? {
                            return Ok(Some(value));
                        }
                    }
                }
                Statement::ReturnIfNotNone(expression) => {
                    let value = self.expression(expression)?;
                    if !self.c.host.same_object(&value, &Value::None) {
                        return Ok(Some(value));
                    }
                }
                Statement::Return(expression) => return Ok(Some(self.expression(expression)?)),
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
#[path = "program/tests.rs"]
mod tests;
