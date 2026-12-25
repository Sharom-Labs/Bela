//! Functional explicit-array metadata, independent of adapters and live state.
//!
//! Canonical expression identity does not retain sparse insertion order or a
//! valueless mutable receiver. Snapshots retain both without introducing aliases.
use super::{Array, Storage, expr, size};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    ImmutableDense,
    ImmutableSparse,
    MutableDense,
    MutableSparse,
}

impl Class {
    /// Stable mechanical codec tags (not Rust enum discriminants).
    pub fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::ImmutableDense,
            1 => Self::ImmutableSparse,
            2 => Self::MutableDense,
            3 => Self::MutableSparse,
            _ => return None,
        })
    }

    pub fn code(self) -> u32 {
        match self {
            Self::ImmutableDense => 0,
            Self::ImmutableSparse => 1,
            Self::MutableDense => 2,
            Self::MutableSparse => 3,
        }
    }

    pub fn sparse(self) -> bool {
        matches!(self, Self::ImmutableSparse | Self::MutableSparse)
    }

    pub fn mutable(self) -> bool {
        matches!(self, Self::MutableDense | Self::MutableSparse)
    }

    pub fn immutable(self) -> Self {
        if self.sparse() {
            Self::ImmutableSparse
        } else {
            Self::ImmutableDense
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::ImmutableDense => "ImmutableDenseNDimArray",
            Self::ImmutableSparse => "ImmutableSparseNDimArray",
            Self::MutableDense => "MutableDenseNDimArray",
            Self::MutableSparse => "MutableSparseNDimArray",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub array: Array,
    pub order: Vec<usize>,
    pub class: Class,
    pub valueless: bool,
}

/// Nested lists do not depend on a host's container representation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Nested<T> {
    Scalar(T),
    List(Vec<Nested<T>>),
}

impl Snapshot {
    /// Validate codec fields without guessing missing order or class metadata.
    pub fn checked(array: Array, order: Vec<usize>, class: Class, valueless: bool) -> Result<Self> {
        let invalid = || Error::InvalidArgument("invalid array snapshot metadata".into());
        let len = match &array.storage {
            Storage::Dense(values) => {
                if class.sparse() || !order.is_empty() {
                    return Err(invalid());
                }
                values.len()
            }
            Storage::Sparse(values) => {
                if !class.sparse()
                    || order.len() != values.len()
                    || order.iter().copied().collect::<BTreeSet<_>>()
                        != values.keys().copied().collect()
                {
                    return Err(invalid());
                }
                values.len()
            }
        };
        if valueless {
            if !class.mutable() || !array.shape.is_empty() || len != 0 {
                return Err(invalid());
            }
        } else {
            match &array.storage {
                Storage::Dense(values) => {
                    let total = size(&array.shape).map_err(Error::InvalidArgument)?;
                    if values.len() != total {
                        return Err(invalid());
                    }
                }
                Storage::Sparse(values) => {
                    // Match the existing sparse-array owner's logical-size
                    // range without allocating or narrowing its full shape.
                    let total = if array.shape.contains(&0) {
                        0
                    } else {
                        array.shape.iter().try_fold(1u128, |n, &dimension| {
                            n.checked_mul(dimension as u128)
                                .ok_or_else(|| Error::InvalidArgument("array size overflow".into()))
                        })?
                    };
                    if values.keys().any(|&i| i as u128 >= total) {
                        return Err(invalid());
                    }
                }
            }
        }
        Ok(Self {
            array,
            order,
            class,
            valueless,
        })
    }

    /// Native packed expressions supply their own canonical stored order.
    pub fn from_packed(value: &Expr) -> Result<Self> {
        let array = expr::read(value)?;
        let (class, order) = match &array.storage {
            Storage::Dense(_) => (Class::ImmutableDense, vec![]),
            Storage::Sparse(values) => (Class::ImmutableSparse, values.keys().copied().collect()),
        };
        Self::checked(array, order, class, false)
    }

    pub fn rank(&self) -> usize {
        self.array.shape.len()
    }

    /// Default freezing policy. A real runtime override is dispatched by Host.
    pub fn freeze(&self) -> Result<Self> {
        if self.valueless {
            return Err(Error::InvalidArgument(
                "arrays without shape need one scalar value".into(),
            ));
        }
        let mut out = self.clone();
        out.class = out.class.immutable();
        Ok(out)
    }

    pub fn tolist(&self, ctx: &Context) -> Result<Nested<Expr>> {
        // Do not turn rank zero into a scalar: the reference indexes shape[0].
        if self.array.shape.is_empty() {
            return Err(Error::Index("tuple index out of range".into()));
        }
        fn build(
            a: &Array,
            ctx: &Context,
            shape: &[usize],
            offset: &mut usize,
        ) -> Result<Nested<Expr>> {
            let n = shape[0];
            if shape.len() == 1 {
                let mut values = Vec::new();
                for _ in 0..n {
                    let value = match &a.storage {
                        Storage::Dense(values) => values[*offset].clone(),
                        Storage::Sparse(values) => {
                            values.get(offset).cloned().unwrap_or_else(|| ctx.zero())
                        }
                    };
                    *offset += 1;
                    values.push(Nested::Scalar(value));
                }
                return Ok(Nested::List(values));
            }
            if n == 0 {
                return Err(Error::ZeroDivision(
                    "integer division or modulo by zero".into(),
                ));
            }
            Ok(Nested::List(
                (0..n)
                    .map(|_| build(a, ctx, &shape[1..], offset))
                    .collect::<Result<_>>()?,
            ))
        }
        build(&self.array, ctx, &self.array.shape, &mut 0)
    }
}

#[cfg(test)]
#[path = "snapshot/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "snapshot/wide_sparse_tests.rs"]
mod wide_sparse_tests;
