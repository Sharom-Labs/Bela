//! Shared-table operations of `sympy.polys.matrices.ddm` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, base, dict, generator, iter, list, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_bigint::BigInt;
use num_traits::{Signed, Zero};
use bela_core::Error;

/// `extract_slice(self, slice1, slice2)`
pub static DDM_EXTRACT_SLICE: Op = Op::method(
    "DDM.extract_slice",
    "sympy.polys.matrices.ddm.DDM.extract_slice",
    "DDM",
    &[
        pos("self", Ty::Any),
        pos("slice1", Ty::Any),
        pos("slice2", Ty::Any),
    ],
    Ty::Any,
    ddm_extract_slice,
)
.borrow_objects();

pub fn ddm_extract_slice(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    dense_slice(c, a)
}

/// `flatiter(self)`
pub static DDM_FLATITER: Op = Op::method(
    "DDM.flatiter",
    "sympy.polys.matrices.ddm.DDM.flatiter",
    "DDM",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ddm_flatiter,
)
.borrow_objects();

pub fn ddm_flatiter(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let chain = base::global_value(c, DENSE, "chain", Value::Builtin("itertools.chain"))?;
    if !matches!(chain, Value::Builtin("itertools.chain")) {
        return attr::call(c, &chain, "from_iterable", vec![a.value(0)]);
    }
    dense_iterator(c, a.value(0), Mode::Flat)
}

/// `iter_items(self)`
pub static DDM_ITER_ITEMS: Op = Op::method(
    "DDM.iter_items",
    "sympy.polys.matrices.ddm.DDM.iter_items",
    "DDM",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ddm_iter_items,
)
.borrow_objects();

pub fn ddm_iter_items(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    dense_iterator(c, a.value(0), Mode::Items)
}

/// `iter_values(self)`
pub static DDM_ITER_VALUES: Op = Op::method(
    "DDM.iter_values",
    "sympy.polys.matrices.ddm.DDM.iter_values",
    "DDM",
    &[pos("self", Ty::Any)],
    Ty::Any,
    ddm_iter_values,
)
.borrow_objects();

pub fn ddm_iter_values(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    dense_iterator(c, a.value(0), Mode::Values)
}

crate::register_ops! {
    DDM_EXTRACT_SLICE,
    DDM_FLATITER,
    DDM_ITER_ITEMS,
    DDM_ITER_VALUES,
    SDM_EXTRACT_SLICE,
    SDM_ITER_ITEMS,
    SDM_ITER_VALUES,
}

/// `extract_slice(self, slice1, slice2)`
pub static SDM_EXTRACT_SLICE: Op = Op::method(
    "SDM.extract_slice",
    "sympy.polys.matrices.sdm.SDM.extract_slice",
    "SDM",
    &[
        pos("self", Ty::Any),
        pos("slice1", Ty::Any),
        pos("slice2", Ty::Any),
    ],
    Ty::Any,
    sdm_extract_slice,
)
.borrow_objects();

pub fn sdm_extract_slice(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    sparse_slice(c, a)
}

/// `iter_items(M)`
pub static SDM_ITER_ITEMS: Op = Op::method(
    "SDM.iter_items",
    "sympy.polys.matrices.sdm.SDM.iter_items",
    "SDM",
    &[pos("M", Ty::Any)],
    Ty::Any,
    sdm_iter_items,
)
.borrow_objects();

pub fn sdm_iter_items(_c: &Ctx<'_>, a: &Args) -> Result<Value> {
    sparse_iterator(a.value(0), true)
}

/// `iter_values(M)`
pub static SDM_ITER_VALUES: Op = Op::method(
    "SDM.iter_values",
    "sympy.polys.matrices.sdm.SDM.iter_values",
    "SDM",
    &[pos("M", Ty::Any)],
    Ty::Any,
    sdm_iter_values,
)
.borrow_objects();

pub fn sdm_iter_values(_c: &Ctx<'_>, a: &Args) -> Result<Value> {
    sparse_iterator(a.value(0), false)
}

pub const DENSE: &str = "sympy.polys.matrices.ddm";
#[derive(Clone, Copy)]
pub enum Mode {
    Flat,
    Values,
    Items,
}
pub fn fresh(values: Vec<Value>) -> Value {
    Value::Shared(list::new(values).object())
}
pub fn mapping() -> Value {
    Value::Shared(dict::new(dict::Flavor::Dict).object())
}
pub fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, DENSE, name, Value::Builtin(name))
}
pub fn enumerate(c: &Ctx<'_>, value: Value) -> Result<Value> {
    let function = global(c, "enumerate")?;
    if !matches!(function, Value::Builtin("enumerate")) {
        return iter::of(c, &base::construct(c, &function, vec![value], vec![])?);
    }
    let iterator = iter::of(c, &value)?;
    let mut index = BigInt::zero();
    Ok(generator::generator(vec![iterator], move |c, locals| {
        let Some(value) = c.host.next_object(&locals[0])? else {
            return Ok(None);
        };
        let pair = Value::Tuple(vec![Value::Int(index.clone().into()), value]);
        index += 1;
        Ok(Some(pair))
    }))
}
pub fn filtered(c: &Ctx<'_>, row: Value) -> Result<Value> {
    let function = global(c, "filter")?;
    if !matches!(function, Value::Builtin("filter")) {
        return iter::of(
            c,
            &base::construct(c, &function, vec![Value::None, row], vec![])?,
        );
    }
    let iterator = iter::of(c, &row)?;
    Ok(generator::generator(vec![iterator], |c, locals| {
        while let Some(value) = c.host.next_object(&locals[0])? {
            if c.host.truthy(&value)? {
                return Ok(Some(value));
            }
        }
        Ok(None)
    }))
}
pub fn dense_iterator(c: &Ctx<'_>, owner: Value, mode: Mode) -> Result<Value> {
    // Generator functions initialize the outer iterator only on first next().
    // chain.from_iterable instead obtains it at construction.
    let outer = if matches!(mode, Mode::Flat) {
        iter::of(c, &owner)?
    } else {
        Value::None
    };
    Ok(generator::generator(
        vec![owner, outer, Value::None, Value::None],
        move |c, locals| {
            if locals[1].is_none() {
                locals[1] = if matches!(mode, Mode::Items) {
                    enumerate(c, locals[0].clone())?
                } else {
                    iter::of(c, &locals[0])?
                };
            }
            loop {
                if !locals[2].is_none() {
                    if let Some(value) = c.host.next_object(&locals[2])? {
                        if matches!(mode, Mode::Items) {
                            let [j, element] = super::ddm_object10::unpack_shape(c, &value)?;
                            if !c.host.truthy(&element)? {
                                continue;
                            }
                            return Ok(Some(Value::Tuple(vec![
                                Value::Tuple(vec![locals[3].clone(), j]),
                                element,
                            ])));
                        }
                        return Ok(Some(value));
                    }
                    locals[2] = Value::None;
                }
                let Some(mut row) = c.host.next_object(&locals[1])? else {
                    return Ok(None);
                };
                locals[2] = match mode {
                    Mode::Items => {
                        let [i, data] = super::ddm_object10::unpack_shape(c, &row)?;
                        locals[3] = i;
                        row = data;
                        enumerate(c, row)?
                    }
                    Mode::Values => filtered(c, row)?,
                    Mode::Flat => iter::of(c, &row)?,
                };
            }
        },
    ))
}
pub fn sparse_iterator(owner: Value, items: bool) -> Result<Value> {
    Ok(generator::generator(
        vec![owner, Value::None, Value::None, Value::None],
        move |c, locals| {
            if locals[1].is_none() {
                let rows = attr::call(
                    c,
                    &locals[0],
                    if items { "items" } else { "values" },
                    vec![],
                )?;
                locals[1] = iter::of(c, &rows)?;
            }
            loop {
                if !locals[2].is_none() {
                    if let Some(value) = c.host.next_object(&locals[2])? {
                        if items {
                            let [j, e] = super::ddm_object10::unpack_shape(c, &value)?;
                            return Ok(Some(Value::Tuple(vec![
                                Value::Tuple(vec![locals[3].clone(), j]),
                                e,
                            ])));
                        }
                        return Ok(Some(value));
                    }
                    locals[2] = Value::None;
                }
                let Some(mut row) = c.host.next_object(&locals[1])? else {
                    return Ok(None);
                };
                if items {
                    let [i, data] = super::ddm_object10::unpack_shape(c, &row)?;
                    locals[3] = i;
                    row = data;
                }
                let entries = attr::call(c, &row, if items { "items" } else { "values" }, vec![])?;
                locals[2] = iter::of(c, &entries)?;
            }
        },
    ))
}
// Native list projection is only for the native builtin list part. Runtime
// subscription always retains the caller's actual __getitem__ slot.
pub fn subscription(c: &Ctx<'_>, value: &Value, index: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        if let Some(state) = crate::object::instance::of(value)
            && crate::object::class::find_method(
                crate::object::instance::spec(&state)?,
                "__getitem__",
            )
            .is_some()
        {
            return slot::get_item(c, value, index);
        }
        let data = if let Some(base) = crate::object::instance::base(value)? {
            base
        } else {
            value.clone()
        };
        if let Some(state) = list::of(&data) {
            return c
                .host
                .item_object(c, &Value::List(list::items(&state)?), index);
        }
    }
    c.host.item_object(c, value, index)
}
pub fn source_len(c: &Ctx<'_>, module: &str, value: Value) -> Result<Value> {
    let function = base::global_value(c, module, "len", Value::Builtin("len"))?;
    if matches!(function, Value::Builtin("len")) {
        Ok(Value::Int(BigInt::from(slot::len(c, &value)?).into()))
    } else {
        base::construct(c, &function, vec![value], vec![])
    }
}
pub fn dense_slice(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let selected = subscription(c, &owner, &a.value(1))?;
    let mut rows = vec![];
    let iterator = iter::of(c, &selected)?;
    while let Some(row) = c.host.next_object(&iterator)? {
        rows.push(subscription(c, &row, &a.value(2))?);
    }
    let data = fresh(rows.clone());
    let count = source_len(c, DENSE, data.clone())?;
    let cols = if let Some(row) = rows.first() {
        source_len(c, DENSE, row.clone())?
    } else {
        let shape = attr::get(c, &owner, "shape")?;
        let n = subscription(c, &shape, &Value::int(1))?;
        selection(c, DENSE, n, a.value(2))?.length(c, DENSE)?
    };
    let class = base::global_value(
        c,
        DENSE,
        "DDM",
        Value::ClassIdentity(super::ddm_object10::CLASS.identity()),
    )?;
    base::construct(
        c,
        &class,
        vec![
            data,
            Value::Tuple(vec![count, cols]),
            attr::get(c, &owner, "domain")?,
        ],
        vec![],
    )
}

pub struct Selection {
    pub runtime: Option<Value>,
    pub start: BigInt,
    pub stop: BigInt,
    pub step: BigInt,
    pub len: BigInt,
}
impl Selection {
    pub fn length(&self, c: &Ctx<'_>, module: &str) -> Result<Value> {
        if let Some(runtime) = &self.runtime {
            source_len(c, module, runtime.clone())
        } else {
            use num_traits::ToPrimitive;
            self.len.to_isize().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C ssize_t".into())
            })?;
            Ok(Value::Int(self.len.clone().into()))
        }
    }
    pub fn contains(&self, c: &Ctx<'_>, value: &Value) -> Result<bool> {
        if let Some(runtime) = &self.runtime {
            return slot::contains(c, runtime, value);
        }
        Ok(self.index_value(c, value)?.is_some())
    }
    pub fn index_value(&self, c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
        if let Some(runtime) = &self.runtime {
            return attr::call(c, runtime, "index", vec![value.clone()]).map(Some);
        }
        let literal = c.host.primitive_arithmetic_value(value)?;
        let integer = match literal {
            Some(Value::Int(n)) => Some(n.to_big()),
            Some(Value::Bool(n)) => Some(BigInt::from(i64::from(n))),
            Some(Value::Float(n)) if n.is_finite() && n.fract() == 0.0 => {
                use num_traits::FromPrimitive;
                BigInt::from_f64(n)
            }
            Some(Value::Expr(e)) => match e.as_number() {
                Some(bela_core::number::Number::Integer(n)) => Some(n.to_big()),
                _ => None,
            },
            _ => None,
        };
        if let Some(n) = integer {
            return Ok(self.position(n).map(|n| Value::Int(n.into())));
        }
        // range uses equality (not __index__) for noncanonical operands.
        let mut current = self.start.clone();
        let mut index = BigInt::zero();
        while index < self.len {
            if c.host.eq(&Value::Int(current.clone().into()), value)? {
                return Ok(Some(Value::Int(index.into())));
            }
            current += &self.step;
            index += 1;
        }
        Ok(None)
    }
    pub fn position(&self, value: BigInt) -> Option<BigInt> {
        let contained = if self.step.is_positive() {
            value >= self.start && value < self.stop
        } else {
            value <= self.start && value > self.stop
        };
        if !contained || (&value - &self.start) % &self.step != BigInt::zero() {
            return None;
        }
        Some((value - &self.start) / &self.step)
    }
}
pub fn selection(c: &Ctx<'_>, module: &str, length: Value, index: Value) -> Result<Selection> {
    let constructor = base::global_value(c, module, "range", Value::Builtin("range"))?;
    if !matches!(constructor, Value::Builtin("range")) {
        let range = base::construct(c, &constructor, vec![length], vec![])?;
        let selected = c.host.item_object(c, &range, &index)?;
        return Ok(Selection {
            runtime: Some(selected),
            start: BigInt::zero(),
            stop: BigInt::zero(),
            step: BigInt::from(1),
            len: BigInt::zero(),
        });
    }
    let length = c.host.index_integer(&length)?.to_big().max(BigInt::zero());
    let slice = if let Value::Slice(slice) = index {
        slice
    } else {
        if !c.host.supports_index(&index)? {
            return Err(Error::Type(format!(
                "range indices must be integers or slices, not {}",
                c.host.type_name(&index)
            ))
            .into());
        }
        let mut value = c.host.index_integer(&index)?.to_big();
        if value.is_negative() {
            value += &length;
        }
        if value < BigInt::zero() || value >= length {
            return Err(Error::Index("range object index out of range".into()).into());
        }
        return Ok(Selection {
            runtime: Some(Value::Int(value.into())),
            start: BigInt::zero(),
            stop: BigInt::zero(),
            step: BigInt::from(1),
            len: BigInt::zero(),
        });
    };
    let (start, stop, step) = slice.indices(c, &length)?;
    let span = if step.is_positive() {
        &stop - &start
    } else {
        &start - &stop
    };
    let len = if span <= BigInt::zero() {
        BigInt::zero()
    } else {
        (span - 1) / step.abs() + 1
    };
    Ok(Selection {
        runtime: None,
        start,
        stop,
        step,
        len,
    })
}
pub fn sparse_slice(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let [m, n] = super::ddm_object10::unpack_shape(c, &attr::get(c, &owner, "shape")?)?;
    let rows = selection(c, "sympy.polys.matrices.sdm", m, a.value(1))?;
    let cols = selection(c, "sympy.polys.matrices.sdm", n, a.value(2))?;
    let output = mapping();
    let entries = iter::of(c, &attr::call(c, &owner, "items", vec![])?)?;
    while let Some(pair) = c.host.next_object(&entries)? {
        let [i, row] = super::ddm_object10::unpack_shape(c, &pair)?;
        if !rows.contains(c, &i)? {
            continue;
        }
        let inner = iter::of(c, &attr::call(c, &row, "items", vec![])?)?;
        let selected = mapping();
        while let Some(pair) = c.host.next_object(&inner)? {
            let [j, e] = super::ddm_object10::unpack_shape(c, &pair)?;
            if cols.contains(c, &j)? {
                let j = cols.index_value(c, &j)?.expect("contained");
                slot::set_item(c, &selected, j, e)?;
            }
        }
        if c.host.truthy(&selected)? {
            let i = rows.index_value(c, &i)?.expect("contained");
            slot::set_item(c, &output, i, selected)?;
        }
    }
    attr::call_lazy(c, &owner, "new", || {
        Ok(vec![
            output,
            Value::Tuple(vec![
                rows.length(c, "sympy.polys.matrices.sdm")?,
                cols.length(c, "sympy.polys.matrices.sdm")?,
            ]),
            attr::get(c, &owner, "domain")?,
        ])
    })
}
