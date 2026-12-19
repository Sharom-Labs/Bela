//! Insert genuine circuit choices through live constructor and random services.
use crate::object::{attr, base, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use num_bigint::BigInt;
use num_traits::ToPrimitive;
use std::sync::Arc;
const HOME: &str = "sympy.physics.quantum.circuitutils";
pub enum Draw {
    Runtime(Value),
    Closed(Option<Vec<Value>>),
}
impl Draw {
    pub fn new(c: &Ctx<'_>, factory: Value, seed: Value) -> Result<Self> {
        if !matches!(factory, Value::Builtin("_insert_rng99")) {
            return Ok(Self::Runtime(base::construct(
                c,
                &factory,
                vec![seed],
                vec![],
            )?));
        }
        match &seed {
            Value::None => Ok(Self::Closed(None)),
            Value::Int(n) => {
                c.host.random_set_state(
                    &Value::Builtin("_sympy_random"),
                    &bela_ntheory::rng::PyRandom::new(&n.to_big()),
                )?;
                Ok(Self::Closed(None))
            }
            Value::Bool(b) => {
                c.host.random_set_state(
                    &Value::Builtin("_sympy_random"),
                    &bela_ntheory::rng::PyRandom::new(&BigInt::from(u8::from(*b))),
                )?;
                Ok(Self::Closed(None))
            }
            _ if c.host.is_sequence(&seed)? => {
                let mut values = Vec::new();
                let it = iter::of(c, &seed)?;
                while let Some(value) = c.host.next_object(&it)? {
                    values.push(value);
                }
                values.reverse();
                Ok(Self::Closed(Some(values)))
            }
            _ => Err(bela_core::Error::InvalidArgument(
                "_randrange got an unexpected seed".into(),
            )
            .into()),
        }
    }
    pub fn call(&mut self, c: &Ctx<'_>, bound: Value) -> Result<Value> {
        match self {
            Self::Runtime(function) => base::construct(c, function, vec![bound], vec![]),
            Self::Closed(sequence) => {
                let n = c.host.index_integer(&bound)?.to_big();
                if let Some(sequence) = sequence {
                    if n <= BigInt::from(0) {
                        return Err(bela_core::Error::InvalidArgument(
                            "_randrange got empty range".into(),
                        )
                        .into());
                    }
                    loop {
                        let value = sequence.pop().ok_or_else(|| {
                            bela_core::Error::InvalidArgument(
                                "_randrange sequence was too short".into(),
                            )
                        })?;
                        if c.truthy(&c.host.rich_compare("<=", &Value::int(0), &value)?)?
                            && c.truthy(&c.host.rich_compare("<", &value, &bound)?)?
                        {
                            return Ok(value);
                        }
                    }
                }
                Ok(Value::Int(c.host.randrange(&n)?.into()))
            }
        }
    }
}
pub fn length(c: &Ctx<'_>, value: Value) -> Result<Value> {
    let function = base::global_value(c, HOME, "len", Value::Builtin("_insert_len99"))?;
    if matches!(function, Value::Builtin("_insert_len99")) {
        Ok(Value::Int(BigInt::from(slot::len(c, &value)?).into()))
    } else {
        base::construct(c, &function, vec![value], vec![])
    }
}
fn random_insert(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let factory = base::global_value(
        c,
        "sympy.core.random",
        "_randrange",
        Value::Builtin("_insert_rng99"),
    )?;
    let mut circuit = a.value(0);
    let choices = a.value(1);
    if !c.truthy(&choices)? {
        return Ok(circuit);
    }
    let check = base::global_value(
        c,
        HOME,
        "isinstance",
        Value::Builtin("_insert_isinstance99"),
    )?;
    let mul = base::global_value(c, HOME, "Mul", Value::Class("Mul".into()))?;
    let is_mul = if matches!(check, Value::Builtin("_insert_isinstance99")) {
        c.host
            .basic_expr(&circuit)?
            .is_some_and(|expr| matches!(expr.node(), bela_core::Node::Mul(_)))
    } else {
        c.truthy(&base::construct(
            c,
            &check,
            vec![circuit.clone(), mul],
            vec![],
        )?)?
    };
    if is_mul {
        circuit = attr::get(c, &circuit, "args")?;
    }
    let mut draw = Draw::new(c, factory, a.value(2))?;
    let bound = crate::raw_ops::binary(
        c,
        crate::Arith::Add,
        &length(c, circuit.clone())?,
        &Value::int(1),
    )?;
    let location = draw.call(c, bound)?;
    let index = draw.call(c, length(c, choices.clone())?)?;
    let choice = slot::get_item(c, &choices, &index)?;
    let constructor = base::global_value(c, HOME, "list", Value::Builtin("_insert_list99"))?;
    let mut list = if matches!(constructor, Value::Builtin("_insert_list99")) {
        let mut values = Vec::new();
        let it = iter::of(c, &circuit)?;
        while let Some(value) = c.host.next_object(&it)? {
            values.push(value);
        }
        Value::List(values)
    } else {
        base::construct(c, &constructor, vec![circuit], vec![])?
    };
    let slice = crate::slice::Slice {
        start: location.clone(),
        stop: location,
        step: Value::None,
        original: None,
    };
    if let Value::List(values) = &mut list {
        let (start, stop, _) = slice.indices(c, &BigInt::from(values.len()))?;
        let mut inserted = Vec::new();
        let it = iter::of(c, &choice)?;
        while let Some(value) = c.host.next_object(&it)? {
            inserted.push(value);
        }
        let start = start.to_usize().expect("normalized insertion index");
        let stop = stop
            .to_usize()
            .expect("normalized insertion index")
            .max(start);
        values.splice(start..stop, inserted);
    } else {
        c.host
            .set_item_object(c, &mut list, &Value::Slice(Arc::new(slice)), choice)?;
    }
    let tuple = base::global_value(c, HOME, "tuple", Value::Builtin("_insert_tuple99"))?;
    if matches!(tuple, Value::Builtin("_insert_tuple99")) {
        let it = iter::of(c, &list)?;
        let mut values = Vec::new();
        while let Some(value) = c.host.next_object(&it)? {
            values.push(value);
        }
        Ok(Value::Tuple(values))
    } else {
        base::construct(c, &tuple, vec![list], vec![])
    }
}
pub static RANDOM_INSERT: Op = Op::function(
    "random_insert",
    "sympy.physics.quantum.circuitutils.random_insert",
    &[
        pos("circuit", Ty::Any),
        pos("choices", Ty::Any),
        opt("seed", Ty::Any, Lit::None),
    ],
    Ty::Any,
    random_insert,
)
.borrow_objects();
crate::register_ops! { RANDOM_INSERT }
