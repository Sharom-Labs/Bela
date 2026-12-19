//! Native elementwise arithmetic shared by host adapters.
use super::expr::{dense, entries};
use super::{Array, Storage, size};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
pub enum Operation {
    Add,
    Subtract,
    Multiply,
    ReverseMultiply,
    Divide,
}
#[derive(Clone, Copy)]
pub enum CellKind {
    Symbolic,
    Primitive,
    Boolean(bool),
    Float(f64),
    Complex(num_complex::Complex64),
}

pub enum Operand<'a> {
    Array(&'a Array),
    Scalar(&'a Expr),
}

fn real(kind: CellKind, value: &Expr) -> Result<f64> {
    match kind {
        CellKind::Boolean(value) => Ok(f64::from(u8::from(value))),
        CellKind::Float(value) => Ok(value),
        _ => match value.as_number() {
            Some(crate::Number::Integer(value)) => {
                crate::number::python_float::from_integer(&value.to_big())
            }
            Some(value) => Ok(value.to_f64()),
            None => match value.node() {
                crate::Node::Special(crate::Special::NaN) => Ok(f64::NAN),
                crate::Node::Special(crate::Special::Infinity) => Ok(f64::INFINITY),
                crate::Node::Special(crate::Special::NegativeInfinity) => Ok(f64::NEG_INFINITY),
                _ => Err(Error::Type("primitive cell is not a real number".into())),
            },
        },
    }
}

fn primitive_binary(
    c: &Context,
    a: &Expr,
    b: &Expr,
    left: CellKind,
    right: CellKind,
    subtract: bool,
) -> Result<Option<Expr>> {
    if matches!(left, CellKind::Symbolic) || matches!(right, CellKind::Symbolic) {
        return Ok(None);
    }
    use crate::number::python_complex_scalar as complex;
    let result = match (left, right) {
        (CellKind::Complex(a), CellKind::Complex(b)) => complex::add_sub(a, b, subtract),
        (CellKind::Complex(a), right) => complex::add_sub_real(a, real(right, b)?, subtract, false),
        (left, CellKind::Complex(b)) => complex::add_sub_real(b, real(left, a)?, subtract, true),
        _ => {
            if !matches!(left, CellKind::Float(_)) && !matches!(right, CellKind::Float(_)) {
                return Ok(None);
            }
            use crate::number::python_float::{self, Operation, Output};
            let Output::Scalar(result) = python_float::binary(
                if subtract {
                    Operation::Sub
                } else {
                    Operation::Add
                },
                real(left, a)?,
                real(right, b)?,
            )?
            else {
                unreachable!("scalar operation")
            };
            // Sparse list construction drops builtin numeric zero, unlike
            // symbolic Float(0). Dense callers retain raw result provenance.
            return Ok(Some(if result == 0.0 {
                c.zero()
            } else {
                c.float(result)
            }));
        }
    };
    complex::expression(c, result).map(Some)
}

fn get(c: &Context, array: &Array, index: usize) -> Expr {
    match &array.storage {
        Storage::Dense(values) => values[index].clone(),
        Storage::Sparse(values) => values.get(&index).cloned().unwrap_or_else(|| c.zero()),
    }
}

/// The host adapter classifies operands and preserves result class identity;
/// storage traversal, scalar arithmetic and zero handling live here.
pub fn elementwise(c: &Context, a: &Array, other: Operand<'_>, op: Operation) -> Result<Array> {
    elementwise_typed(c, a, other, op, |_| CellKind::Symbolic)
}

/// Retain primitive-versus-symbolic cells without dense provenance allocation.
/// The callback only classifies a stored coordinate; it does not perform math.
pub fn elementwise_typed(
    c: &Context,
    a: &Array,
    other: Operand<'_>,
    op: Operation,
    cell_kind: impl Fn(usize) -> CellKind,
) -> Result<Array> {
    elementwise_binary_typed(c, a, other, op, cell_kind, |_| CellKind::Symbolic)
}

/// Binary array operations classify both inputs from the same snapshots used
/// for arithmetic; no dense provenance vector is required.
pub fn elementwise_binary_typed(
    c: &Context,
    a: &Array,
    other: Operand<'_>,
    op: Operation,
    cell_kind: impl Fn(usize) -> CellKind,
    other_kind: impl Fn(usize) -> CellKind,
) -> Result<Array> {
    let (b, scalar) = match other {
        Operand::Array(b) => (Some(b), None),
        Operand::Scalar(s) => (None, Some(s)),
    };
    match op {
        Operation::Add | Operation::Subtract => {
            let b = b.ok_or_else(|| Error::Type("array expected".into()))?;
            if a.shape != b.shape {
                return Err(Error::InvalidArgument("array shape mismatch".into()));
            }
        }
        _ => {
            if b.is_some() {
                return Err(Error::InvalidArgument(
                    if matches!(op, Operation::Divide) {
                        "scalar expected"
                    } else {
                        "scalar expected, use tensorproduct(...) for tensorial product"
                    }
                    .into(),
                ));
            }
        }
    }
    let sparse = matches!(a.storage, Storage::Sparse(_));
    if sparse
        && matches!(op, Operation::Multiply | Operation::ReverseMultiply)
        && scalar.is_some_and(|s| crate::assume::ask(s, crate::assume::Fact::Zero) == Some(true))
    {
        return Ok(Array {
            shape: a.shape.clone(),
            storage: Storage::Sparse(Default::default()),
        });
    }
    let calc = |index: usize, e: Expr| -> Result<Expr> {
        let f = if let Some(b) = b {
            get(c, b, index)
        } else {
            scalar.expect("validated scalar operand").clone()
        };
        // Flatten(SparseNDimArray) yields builtin 0 for absent coordinates,
        // even though scalar indexing and tolist expose symbolic Zero.
        let kind = if matches!(&a.storage, Storage::Sparse(v) if !v.contains_key(&index)) {
            CellKind::Primitive
        } else {
            cell_kind(index)
        };
        if matches!(op, Operation::Add | Operation::Subtract) {
            let right_kind = if b.is_some_and(
                |b| matches!(&b.storage, Storage::Sparse(v) if !v.contains_key(&index)),
            ) {
                CellKind::Primitive
            } else {
                other_kind(index)
            };
            if let Some(result) = primitive_binary(
                c,
                &e,
                &f,
                kind,
                right_kind,
                matches!(op, Operation::Subtract),
            )? {
                return Ok(result);
            }
            // NaN's own left slot runs before the other operand's Boolean
            // protocol; a builtin float NaN does not have that symbolic slot.
            if e == c.nan() && matches!(kind, CellKind::Symbolic) {
                return Ok(e);
            }
            for (value, kind) in [(&e, kind), (&f, right_kind)] {
                if matches!(kind, CellKind::Symbolic)
                    && matches!(value.node(), crate::Node::Special(s) if s.is_boolean())
                {
                    return Err(Error::Type(
                        "BooleanAtom not allowed in this context.".into(),
                    ));
                }
            }
            let operator = if matches!(op, Operation::Add) {
                "+"
            } else {
                "-"
            };
            for (boolean, other, other_kind, reflected) in
                [(kind, &f, right_kind, false), (right_kind, &e, kind, true)]
            {
                if matches!(boolean, CellKind::Boolean(_))
                    && matches!(other_kind, CellKind::Symbolic)
                    && !matches!(other.as_number(), Some(crate::Number::Integer(_)))
                {
                    let class = crate::order::class_name(other);
                    let (left, right) = if reflected {
                        (class, "bool")
                    } else {
                        ("bool", class)
                    };
                    return Err(Error::Type(format!(
                        "unsupported operand type(s) for {operator}: '{left}' and '{right}'"
                    )));
                }
            }
            let e = if let CellKind::Boolean(value) = kind {
                c.int(i64::from(value))
            } else {
                e
            };
            let f = if let CellKind::Boolean(value) = right_kind {
                c.int(i64::from(value))
            } else {
                f
            };
            if matches!(kind, CellKind::Primitive | CellKind::Complex(_))
                && matches!(right_kind, CellKind::Symbolic)
                && matches!(e.as_number(), Some(crate::Number::Integer(_)))
                && matches!(f.as_number(), Some(crate::Number::Float(_)))
            {
                // Float's reflected slots construct Add for a sympified
                // integer (including builtin 0j), preserving Float(0).
                return if matches!(op, Operation::Add) {
                    c.add([e, f])
                } else {
                    let negated = c.number(f.as_number().expect("Float checked above").neg());
                    c.add([e, negated])
                };
            }
            return if matches!(op, Operation::Add) {
                c.py_add(&e, &f)
            } else {
                c.py_sub(&e, &f)
            };
        }
        if let CellKind::Boolean(value) = kind {
            if scalar.is_some() {
                if matches!(f.node(), crate::Node::Special(s) if s.is_boolean()) {
                    return Err(Error::Type(
                        "BooleanAtom not allowed in this context.".into(),
                    ));
                }
                if matches!(op, Operation::Divide) {
                    return Err(Error::Type(format!(
                        "unsupported operand type(s) for /: 'bool' and '{}'",
                        crate::order::class_name(&f)
                    )));
                }
                if matches!(op, Operation::Multiply | Operation::ReverseMultiply) {
                    if matches!(f.as_number(), Some(crate::Number::Integer(_))) {
                        return c.py_mul(&f, &c.int(i64::from(value)));
                    }
                    let scalar_first = sparse || matches!(op, Operation::ReverseMultiply);
                    if scalar_first && f == c.nan() {
                        return Ok(f);
                    }
                    let class = crate::order::class_name(&f);
                    let (left, right) = if scalar_first {
                        (class, "bool")
                    } else {
                        ("bool", class)
                    };
                    return Err(Error::Type(format!(
                        "unsupported operand type(s) for *: '{left}' and '{right}'"
                    )));
                }
            }
        }
        let primitive = !matches!(kind, CellKind::Symbolic);
        match op {
            // Array cells use Python operators, not Add's flattening rules.
            // In particular Float(0) + Integer(1) differs from Add(0.0, 1).
            Operation::Add => c.py_add(&e, &f),
            Operation::Subtract => c.py_sub(&e, &f),
            Operation::Divide => {
                if [&e, &f]
                    .iter()
                    .any(|v| matches!(v.node(), crate::Node::Special(s) if s.is_boolean()))
                {
                    return Err(Error::Type(
                        "BooleanAtom not allowed in this context.".into(),
                    ));
                }
                if primitive {
                    // Expr.__rtruediv__ constructs other*Pow(self, -1),
                    // rather than invoking the numerator's own division slot.
                    let inverse = c.pow(&f, &c.int(-1))?;
                    if matches!(e.as_number(), Some(crate::Number::Float(_)))
                        && matches!(
                            f.as_number(),
                            Some(crate::Number::Integer(_) | crate::Number::Rational(_))
                        )
                    {
                        // Rational.__rtruediv__ uses other*(1/self) for a
                        // sympified Float numerator, invoking Float.__mul__.
                        c.py_mul(&e, &inverse)
                    } else {
                        c.mul([e, inverse])
                    }
                } else {
                    c.div(&e, &f).map_err(|error| match error {
                        Error::ZeroDivision(message) if message == "float division by zero" => {
                            Error::ZeroDivision(String::new())
                        }
                        error => error,
                    })
                }
            }
            // Sparse scalar multiplication uses other*v in both directions.
            Operation::Multiply if sparse => c.py_mul(&f, &e),
            Operation::Multiply if primitive => {
                if matches!(f.node(), crate::Node::Special(s) if s.is_boolean()) {
                    return Err(Error::Type(
                        "BooleanAtom not allowed in this context.".into(),
                    ));
                }
                if matches!(f.as_number(), Some(crate::Number::Integer(_))) {
                    c.py_mul(&e, &f)
                } else {
                    c.mul([e, f])
                }
            }
            Operation::Multiply => c.py_mul(&e, &f),
            Operation::ReverseMultiply => c.py_mul(&f, &e),
        }
    };
    let zero = c.zero();
    // Sparse scalar operations map stored coordinates, without evaluating an
    // implicit zero. Only division by Integer(0) takes the dense Flatten path;
    // Float(0) compares unequal to Integer(0), as in the source implementation.
    let zero_preserved = b.is_some() || !matches!(op, Operation::Divide) || scalar != Some(&zero);
    let storage = if sparse && zero_preserved {
        let mut ids = entries(a)
            .into_iter()
            .map(|(i, _)| i)
            .collect::<BTreeSet<_>>();
        if let Some(b) = b {
            ids.extend(entries(b).into_iter().map(|(i, _)| i));
        }
        Storage::Sparse(
            ids.into_iter()
                .map(|i| Ok((i, calc(i, get(c, a, i))?)))
                .collect::<Result<std::collections::BTreeMap<_, _>>>()?
                .into_iter()
                .filter(|(_, e)| b.is_none() || *e != zero)
                .collect(),
        )
    } else {
        // Validate before requesting a potentially dense traversal.
        size(&a.shape).map_err(Error::InvalidArgument)?;
        Storage::Dense(
            dense(c, a)?
                .into_iter()
                .enumerate()
                .map(|(i, e)| calc(i, e))
                .collect::<Result<_>>()?,
        )
    };
    Ok(Array {
        shape: a.shape.clone(),
        storage,
    })
}

#[cfg(test)]
#[path = "arithmetic/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "arithmetic/division_regressions.rs"]
mod division_regressions;

#[cfg(test)]
#[path = "arithmetic/float_dispatch_tests.rs"]
mod float_dispatch_tests;

#[cfg(test)]
#[path = "arithmetic/scalar_protocol_tests.rs"]
mod scalar_protocol_tests;

#[cfg(test)]
#[path = "arithmetic/sparse_provenance_tests.rs"]
mod sparse_provenance_tests;

#[cfg(test)]
#[path = "arithmetic/dense_boolean_tests.rs"]
mod dense_boolean_tests;

#[cfg(test)]
#[path = "arithmetic/boolean_binary_tests.rs"]
mod boolean_binary_tests;

#[cfg(test)]
#[path = "arithmetic/primitive_binary_tests.rs"]
mod primitive_binary_tests;
