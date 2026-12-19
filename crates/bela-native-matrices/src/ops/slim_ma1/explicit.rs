//! MatrixSymbol/BlockMatrix prepass, retaining public as_explicit overrides.
use super::protocol::{global, map_items};
use crate::object::attr;
use crate::{Ctx, Result, Value};

pub fn make_explicit_rows(c: &Ctx<'_>, dat: Vec<Value>) -> Result<Vec<Value>> {
    let block = global(
        c,
        "sympy.matrices.expressions.blockmatrix",
        "BlockMatrix",
        Value::Class("BlockMatrix".into()),
    )?;
    let symbol = global(
        c,
        "sympy.matrices.expressions.matexpr",
        "MatrixSymbol",
        Value::Class("MatrixSymbol".into()),
    )?;
    let expand = |value: Value| -> Result<Value> {
        let expand = if c.host.instance_of(&value, &block)? {
            true
        } else if c.host.instance_of(&value, &symbol)? {
            let shape = attr::get(c, &value, "shape")?;
            let iterator = c.host.iterator(&shape)?;
            let mut concrete = true;
            while let Some(dimension) = c.host.next_object(&iterator)? {
                if !c.truthy(&attr::get(c, &dimension, "is_Integer")?)? {
                    concrete = false;
                    break;
                }
            }
            concrete
        } else {
            false
        };
        if expand {
            c.host
                .call_object(&attr::get(c, &value, "as_explicit")?, vec![])
        } else {
            Ok(value)
        }
    };
    dat.into_iter()
        .map(|row| {
            if super::protocol::instance(c, &row, "builtins", "list")? || c.host.is_tuple(&row)? {
                Ok(Value::List(map_items(c, &row, expand)?))
            } else {
                expand(row)
            }
        })
        .collect()
}
