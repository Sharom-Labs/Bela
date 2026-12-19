//! Owned functional arrays. Mathematical snapshot metadata lives in the engine;
//! an optional source object supplies only runtime class/override information.
pub mod mutable;
use crate::{Result, Value};
use std::collections::BTreeMap;
use bela_tensor::array::Storage;
use bela_tensor::array::snapshot::Snapshot;

#[derive(Clone, Debug)]
pub struct ArrayValue {
    /// Lazily activated engine record; aliases of a mutable handle share it.
    pub live: mutable::Live,
    pub snapshot: Snapshot,
    pub source: Option<Value>,
    /// Authoritative unsympified cells from mutable sparse dictionary
    /// construction. Expression storage is only a cache at these indices.
    pub raw: BTreeMap<usize, Value>,
}

/// Constructor normalization is shared by mapping and freezing. None is a
/// legal array cell, and a host Basic must retain its original object owner.
pub fn normalize_cell(
    ctx: &crate::Ctx<'_>,
    value: Value,
    index: usize,
    raw: &mut BTreeMap<usize, Value>,
) -> Result<bela_core::Expr> {
    normalize_with(ctx, value, index, raw, false)
}

pub fn normalize_strict_cell(
    ctx: &crate::Ctx<'_>,
    value: Value,
    index: usize,
    raw: &mut BTreeMap<usize, Value>,
) -> Result<bela_core::Expr> {
    normalize_with(ctx, value, index, raw, true)
}

pub fn normalize_with(
    ctx: &crate::Ctx<'_>,
    value: Value,
    index: usize,
    raw: &mut BTreeMap<usize, Value>,
    strict: bool,
) -> Result<bela_core::Expr> {
    let original = if matches!(value, Value::Foreign(_)) && ctx.host.basic_expr(&value)?.is_some() {
        Some(value.clone())
    } else {
        None
    };
    let value = if strict {
        ctx.host.sympify_with(
            ctx.core,
            &value,
            &crate::context::SympifyOptions {
                strict: true,
                ..Default::default()
            },
        )?
    } else if value.is_none() {
        value
    } else {
        ctx.sympify(&value)?
    };
    if value.is_none() {
        raw.insert(index, Value::None);
        Ok(bela_core::indexed::null(ctx.core))
    } else {
        let expression = ctx.convert(&value)?;
        if let Some(original) = original {
            raw.insert(index, original);
        }
        Ok(expression)
    }
}

pub fn cell_value(e: &bela_core::Expr) -> Value {
    if bela_core::indexed::is_null(e) {
        Value::None
    } else {
        Value::Expr(e.clone())
    }
}

impl ArrayValue {
    /// Default freezing is a functional copy, not a mutable alias. Runtime
    /// overrides are invoked by the operation before selecting this helper.
    pub fn freeze(&self, ctx: &crate::Ctx<'_>) -> Result<Self> {
        if let Some(current) = mutable::current(self) {
            return current.freeze(ctx);
        }
        let mut snapshot = self.snapshot.freeze()?;
        if !self.snapshot.class.mutable() {
            return Ok(self.clone());
        }
        let mut raw = BTreeMap::new();
        match &mut snapshot.array.storage {
            Storage::Dense(values) => {
                for (i, e) in values.iter_mut().enumerate() {
                    *e = normalize_cell(ctx, self.cell(i, false), i, &mut raw)?;
                }
            }
            Storage::Sparse(values) => {
                for &i in &snapshot.order {
                    values.insert(i, normalize_cell(ctx, self.cell(i, false), i, &mut raw)?);
                }
            }
        }
        Ok(Self {
            live: Default::default(),
            snapshot,
            source: None,
            raw,
        })
    }

    /// Decode mechanical snapshot fields, not the overloaded SymPy constructor.
    /// Sparse indices are in insertion order; each has one expression cell.
    pub fn from_cells(
        shape: Vec<usize>,
        cells: Vec<bela_core::Expr>,
        indices: Option<Vec<usize>>,
        class: bela_tensor::array::snapshot::Class,
        valueless: bool,
    ) -> Result<Self> {
        use bela_tensor::array::Array;
        use bela_tensor::array::Storage;
        let (storage, order) = if let Some(indices) = indices {
            if !class.sparse() || indices.len() != cells.len() {
                return Err(bela_core::Error::InvalidArgument(
                    "invalid array snapshot metadata".into(),
                )
                .into());
            }
            let values = indices.iter().copied().zip(cells).collect();
            (Storage::Sparse(values), indices)
        } else {
            (Storage::Dense(cells), vec![])
        };
        Ok(Self {
            live: Default::default(),
            snapshot: Snapshot::checked(Array { shape, storage }, order, class, valueless)?,
            source: None,
            raw: BTreeMap::new(),
        })
    }

    /// `flatten` exposes implicit sparse zeros as primitive ints; indexed and
    /// tolist access instead expose symbolic S.Zero.
    pub fn cell(&self, index: usize, flatten: bool) -> Value {
        if let Some(current) = mutable::current(self) {
            return current.cell(index, flatten);
        }
        if let Some(value) = self.raw.get(&index) {
            return value.clone();
        }
        match &self.snapshot.array.storage {
            Storage::Dense(values) => cell_value(&values[index]),
            Storage::Sparse(values) => match values.get(&index) {
                Some(e) => cell_value(e),
                None if flatten => Value::int(0),
                None => Value::Expr(bela_core::Context::global().zero()),
            },
        }
    }

    /// Normalize authoritative raw cells only when mathematics asks for them.
    pub fn materialize(&self, ctx: &crate::Ctx<'_>) -> Result<bela_tensor::array::Array> {
        if let Some(current) = mutable::current(self) {
            return current.materialize(ctx);
        }
        let mut array = self.snapshot.array.clone();
        for (&i, value) in &self.raw {
            let value = if value.is_none() {
                value.clone()
            } else {
                ctx.sympify(value)?
            };
            let e = if value.is_none() {
                bela_core::indexed::null(ctx.core)
            } else {
                ctx.convert(&value)?
            };
            match &mut array.storage {
                Storage::Dense(values) => values[i] = e,
                Storage::Sparse(values) => {
                    values.insert(i, e);
                }
            }
        }
        Ok(array)
    }

    pub fn class_name(&self) -> &'static str {
        self.snapshot.class.name()
    }

    pub fn py_str(&self) -> Result<String> {
        self.format_with(&mut |value| value.py_str())
    }

    pub fn format_with(&self, scalar: &mut dyn FnMut(Value) -> Result<String>) -> Result<String> {
        if let Some(current) = mutable::current(self) {
            return current.format_with(scalar);
        }
        if self.snapshot.valueless {
            return Err(bela_core::Error::InvalidArgument(
                "Index not valid with an empty array".into(),
            )
            .into());
        }
        let shape = &self.snapshot.array.shape;
        if shape.contains(&0) {
            let shape =
                Value::Tuple(shape.iter().map(|&n| Value::int_u64(n as u64)).collect()).py_str()?;
            return Ok(format!("{}([], {shape})", self.class_name()));
        }
        fn nested(
            array: &ArrayValue,
            shape: &[usize],
            index: &mut usize,
            scalar: &mut dyn FnMut(Value) -> Result<String>,
        ) -> Result<String> {
            if shape.is_empty() {
                let value = scalar(array.cell(*index, false))?;
                *index += 1;
                return Ok(value);
            }
            let values = (0..shape[0])
                .map(|_| nested(array, &shape[1..], index, scalar))
                .collect::<Result<Vec<_>>>()?;
            Ok(format!("[{}]", values.join(", ")))
        }
        nested(self, shape, &mut 0, scalar)
    }
}
