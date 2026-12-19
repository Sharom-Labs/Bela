//! Owned, host-independent storage for the small combinatorics classes.
//!
//! Snapshot fields are mechanical and portable (no Python handles): two
//! sequences for Subset, total/parts for IntegerPartition, blocks for
//! Partition, dimension/rank for GrayCode, and a Prufer sequence.

use std::sync::Arc;

use num_bigint::BigInt;
use bela_combinatorics::{graycode, partitions, prufer};
use bela_core::{Context, Expr};

use super::support::*;
use crate::{Ctx, NativeHost, Result, Value};

#[derive(Clone, Debug)]
pub enum Object {
    Subset { subset: Value, superset: Value },
    IntegerPartition { integer: BigInt, parts: Vec<i64> },
    Partition { blocks: Vec<Expr> },
    GrayCode { n: usize, rank: BigInt },
    Prufer { sequence: Vec<i64> },
    SymmetricPermutationGroup { degree: Expr },
}

impl Object {
    pub fn class_name(&self) -> &'static str {
        match self {
            Self::Subset { .. } => "Subset",
            Self::IntegerPartition { .. } => "IntegerPartition",
            Self::Partition { .. } => "Partition",
            Self::GrayCode { .. } => "GrayCode",
            Self::Prufer { .. } => "Prufer",
            Self::SymmetricPermutationGroup { .. } => "SymmetricPermutationGroup",
        }
    }

    /// reserved C value kinds; existing IDs are unchanged.
    pub fn kind(&self) -> u32 {
        match self {
            Self::Subset { .. } => 60,
            Self::IntegerPartition { .. } => 61,
            Self::Partition { .. } => 62,
            Self::GrayCode { .. } => 63,
            Self::Prufer { .. } => 64,
            Self::SymmetricPermutationGroup { .. } => 110,
        }
    }

    pub fn fields(&self) -> Value {
        Value::Tuple(match self {
            Self::Subset { subset, superset } => {
                vec![subset.clone(), superset.clone()]
            }
            Self::IntegerPartition { integer, parts } => vec![
                big(integer.clone()),
                Value::List(parts.iter().copied().map(Value::int).collect()),
            ],
            Self::Partition { blocks } => blocks
                .iter()
                .map(|block| Value::List(block.args().iter().cloned().map(Value::Expr).collect()))
                .collect(),
            Self::SymmetricPermutationGroup { degree } => vec![Value::Expr(degree.clone())],
            Self::GrayCode { n, rank } => vec![int(*n), big(rank.clone())],
            Self::Prufer { sequence } => vec![Value::List(
                sequence.iter().copied().map(Value::int).collect(),
            )],
        })
    }

    pub fn attr(&self, name: &str) -> Result<Value> {
        if name == "__class__" {
            return Ok(Value::Class(self.class_name().into()));
        }
        let ints = |xs: &[i64]| Value::List(xs.iter().copied().map(Value::int).collect());
        match (self, name) {
            (Self::Subset { subset, .. }, "subset") => Ok(subset.clone()),
            (Self::Subset { superset, .. }, "superset") => Ok(superset.clone()),
            (Self::IntegerPartition { integer, .. }, "integer") => Ok(big(integer.clone())),
            (Self::IntegerPartition { parts, .. }, "partition") => Ok(ints(parts)),
            (Self::SymmetricPermutationGroup { degree }, "degree" | "_deg") => {
                Ok(Value::Expr(degree.clone()))
            }
            (Self::GrayCode { n, .. }, "n") => Ok(int(*n)),
            (Self::GrayCode { rank, .. }, "rank") => Ok(big(rank.clone())),
            (Self::GrayCode { n, rank }, "current") => Ok(Value::str(&graycode::unrank(*n, rank))),
            (Self::Prufer { sequence }, "nodes") => Ok(int(sequence.len() + 2)),
            (Self::Prufer { sequence }, "rank") => {
                Ok(big(prufer::rank(sequence, sequence.len() as i64 + 2)))
            }
            (Self::Prufer { sequence }, "prufer_repr") => Ok(ints(sequence)),
            _ => Err(bela_core::Error::Attribute(format!(
                "'{}' object has no attribute '{name}'",
                self.class_name()
            ))
            .into()),
        }
    }

    pub fn py_str(&self) -> Result<String> {
        Ok(match self {
            Self::Subset { subset, superset } => {
                format!("Subset({}, {})", subset.py_repr()?, superset.py_repr()?)
            }
            Self::IntegerPartition { parts, .. } => {
                Value::List(parts.iter().copied().map(Value::int).collect()).py_repr()?
            }
            Self::Partition { blocks } => format!(
                "Partition({})",
                blocks
                    .iter()
                    .map(bela_core::display::to_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::GrayCode { n, rank } => {
                format!("GrayCode({n}, current={})", graycode::unrank(*n, rank))
            }
            Self::SymmetricPermutationGroup { degree } => format!(
                "SymmetricPermutationGroup({})",
                bela_core::display::to_str(degree)
            ),
            Self::Prufer { sequence } if sequence.is_empty() => "Prufer(())".into(),
            Self::Prufer { sequence } => format!(
                "Prufer({})",
                Value::List(sequence.iter().copied().map(Value::int).collect()).py_repr()?
            ),
        })
    }
}

fn owned(object: Object) -> Value {
    OBJECT.value(Arc::new(object))
}

/// Reconstruct a portable snapshot. Both the actual C API and the adapter
/// parity bridge use this exact path, including field validation.
pub fn from_fields(core: &Context, kind: u32, fields: &Value) -> Result<Value> {
    let ctx = Ctx::new(core, &NativeHost);
    let fields = items(&ctx, fields)?;
    let arity = match kind {
        60 | 61 | 63 => 2,
        64 | 110 => 1,
        62 => fields.len(),
        _ => return Err(value_error("unknown combinatorics snapshot kind")),
    };
    if fields.len() != arity {
        return Err(value_error("invalid combinatorics snapshot fields"));
    }
    match kind {
        60 => construct(&ctx, "Subset", fields),
        61 => construct(&ctx, "IntegerPartition", fields),
        62 => construct(&ctx, "Partition", fields),
        63 => at_rank(&ctx, fields),
        64 => construct(&ctx, "Prufer", fields),
        110 => construct(&ctx, "SymmetricPermutationGroup", fields),
        _ => unreachable!(),
    }
}

pub fn supported(name: &str) -> bool {
    matches!(
        name,
        "Subset"
            | "IntegerPartition"
            | "Partition"
            | "GrayCode"
            | "Prufer"
            | "SymmetricPermutationGroup"
    )
}

pub fn at_rank(ctx: &Ctx<'_>, args: Vec<Value>) -> Result<Value> {
    if args.len() != 2 {
        return Err(type_error("GrayCode._at_rank requires dimension and rank"));
    }
    let n = py_usize(ctx, &args[0])?;
    if n == 0 {
        return Err(value_error(
            "Gray code dimension must be a positive integer, not 0",
        ));
    }
    let selections = BigInt::from(1) << n;
    let rank = py_int(ctx, &args[1])?;
    let rank = ((rank % &selections) + &selections) % &selections;
    Ok(owned(Object::GrayCode { n, rank }))
}

/// The same class-construction service the shared kernels request from a
/// Python host, implemented using owned values when the host is C.
pub fn construct(ctx: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    match name {
        "SymmetricPermutationGroup" => {
            if args.len() != 1 {
                return Err(type_error("SymmetricPermutationGroup requires a degree"));
            }
            Ok(owned(Object::SymmetricPermutationGroup {
                degree: ctx.sympify_expr(&args[0])?,
            }))
        }
        "Subset" => {
            if args.len() != 2 {
                return Err(type_error("Subset requires subset and superset"));
            }
            let subset = items(ctx, &args[0])?;
            let superset = items(ctx, &args[1])?;
            if subset.len() > superset.len() {
                return Err(value_error(
                    "Invalid arguments have been provided. The superset must be larger than the subset.",
                ));
            }
            for elem in &subset {
                let mut found = false;
                for other in &superset {
                    if ctx.host.eq(elem, other)? {
                        found = true;
                        break;
                    }
                }
                if !found {
                    return Err(value_error(format!(
                        "The superset provided is invalid as it does not contain the element {}",
                        elem.py_str()?
                    )));
                }
            }
            Ok(owned(Object::Subset {
                subset: args[0].clone(),
                superset: args[1].clone(),
            }))
        }
        "IntegerPartition" => {
            if args.is_empty() || args.len() > 2 {
                return Err(type_error(
                    "IntegerPartition requires parts or total and parts",
                ));
            }
            let (total, parts) = if args.len() == 2 {
                (Some(py_int(ctx, &args[0])?), &args[1])
            } else {
                (None, &args[0])
            };
            let (integer, parts) =
                partitions::integer_partition(None, i64_list(ctx, parts)?, total).map_err(cerr)?;
            Ok(owned(Object::IntegerPartition { integer, parts }))
        }
        "Partition" => {
            let mut blocks = Vec::new();
            let mut seen = Vec::new();
            for arg in args {
                let values = items(ctx, &arg)?;
                let mut block = Vec::new();
                for value in values {
                    let e = ctx.sympify_expr(&value)?;
                    if seen.contains(&e) {
                        return Err(value_error("Partition contained duplicate elements."));
                    }
                    seen.push(e.clone());
                    block.push(e);
                }
                blocks.push(ctx.core.finite_set(block, true)?);
            }
            let outer = ctx.core.finite_set(blocks, true)?;
            // Partition._sympystr uses default_sort_key, not FiniteSet's
            // ordered() traversal (which first compares node counts).
            let mut blocks = outer.args().to_vec();
            blocks.sort_by_key(bela_core::order::sort_key);
            Ok(owned(Object::Partition { blocks }))
        }
        "GrayCode" => {
            if args.len() != 1 {
                return Err(type_error("GrayCode requires a dimension"));
            }
            at_rank(ctx, vec![args[0].clone(), Value::int(0)])
        }
        "Prufer" => {
            if args.len() != 1 {
                return Err(type_error("Prufer requires a sequence"));
            }
            Ok(owned(Object::Prufer {
                sequence: i64_list(ctx, &args[0])?,
            }))
        }
        _ => Err(type_error(format!("unknown combinatorics class {name}"))),
    }
}

/// Allocate in the operation's context when a value-only host names the
/// class. Object runtimes keep their class/subclass constructor protocol.
pub fn call_class(ctx: &Ctx<'_>, cls: &Value, args: Vec<Value>) -> Result<Value> {
    if let Value::Class(name) = cls
        && supported(name)
    {
        return construct(ctx, name, args);
    }
    ctx.host.call(cls, args)
}

// prep-N6: preserve the owning module's payload access path.
pub use super::object_payload::OBJECT;
