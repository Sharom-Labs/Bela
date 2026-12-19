//! Runtime slice data and CPython's arbitrary-precision index normalization.
use crate::{Ctx, Result, Value};
use num_bigint::BigInt;
use num_traits::{Signed, Zero};
use bela_core::Error;

#[derive(Clone, Debug)]
pub struct Slice {
    pub start: Value,
    pub stop: Value,
    pub step: Value,
    /// Optional host object, so an operation returning an input slice keeps
    /// its runtime identity. Native/C slices have no interpreter owner.
    pub original: Option<Value>,
}
impl Slice {
    /// Resolve the index protocols before a mutable sequence reads its length,
    /// as CPython's PySlice_Unpack/PySlice_AdjustIndices pair does.
    pub fn unpack(&self, ctx: &Ctx<'_>) -> Result<Self> {
        let convert = |v: &Value| -> Result<Value> {
            if v.is_none() || ctx.host.same_object(v, &Value::None) {
                return Ok(Value::None);
            }
            if !ctx.host.supports_index(v)? {
                return Err(Error::Type(
                    "slice indices must be integers or None or have an __index__ method".into(),
                )
                .into());
            }
            Ok(Value::Int(ctx.host.index_integer(v)?))
        };
        let step = convert(&self.step)?;
        if matches!(&step, Value::Int(n) if n.to_big().is_zero()) {
            return Err(Error::InvalidArgument("slice step cannot be zero".into()).into());
        }
        let start = convert(&self.start)?;
        let stop = convert(&self.stop)?;
        Ok(Self {
            start,
            stop,
            step,
            original: None,
        })
    }

    /// `slice.indices(length)`, without materializing a range. None is
    /// identity-tested, and each non-None bound uses the index protocol.
    pub fn indices(&self, ctx: &Ctx<'_>, length: &BigInt) -> Result<(BigInt, BigInt, BigInt)> {
        if length.is_negative() {
            return Err(Error::InvalidArgument("length should not be negative".into()).into());
        }
        let none = |v: &Value| v.is_none() || ctx.host.same_object(v, &Value::None);
        let index = |v: &Value| -> Result<BigInt> {
            if !ctx.host.supports_index(v)? {
                return Err(Error::Type(
                    "slice indices must be integers or None or have an __index__ method".into(),
                )
                .into());
            }
            Ok(ctx.host.index_integer(v)?.to_big())
        };
        let step = if none(&self.step) {
            BigInt::from(1)
        } else {
            index(&self.step)?
        };
        if step.is_zero() {
            return Err(Error::InvalidArgument("slice step cannot be zero".into()).into());
        }
        let (lower, upper) = if step.is_negative() {
            (BigInt::from(-1), length - 1)
        } else {
            (BigInt::zero(), length.clone())
        };
        let bound = |value: &Value, default: &BigInt| -> Result<BigInt> {
            if none(value) {
                return Ok(default.clone());
            }
            let mut value = index(value)?;
            if value.is_negative() {
                value += length;
            }
            Ok(value.max(lower.clone()).min(upper.clone()))
        };
        let start = bound(
            &self.start,
            if step.is_negative() { &upper } else { &lower },
        )?;
        let stop = bound(&self.stop, if step.is_negative() { &lower } else { &upper })?;
        Ok((start, stop, step))
    }
}
