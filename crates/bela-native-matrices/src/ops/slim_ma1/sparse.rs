//! Sparse constructor policy over retained values and the existing matrix model.
use super::creation::{Inputs, Reader, as_int, is_sequence};
use super::protocol::{global, items, map_items};
use crate::object::slot;
use crate::{Ctx, Result, Value};
use bela_core::Error;
use bela_core::matrix_data::entry_count;
use std::collections::HashMap;
type Smat = HashMap<(usize, usize), Value>;
fn ve(message: impl Into<String>) -> crate::NativeError {
    Error::InvalidArgument(message.into()).into()
}
fn index(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    usize::try_from(as_int(c, value)?).map_err(|_| ve("negative matrix index"))
}
fn get(c: &Ctx<'_>, value: &Value, index: usize) -> Result<Value> {
    c.host.item_object(c, value, &Value::int_u64(index as u64))
}
fn list(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    Ok(super::protocol::instance(c, value, "builtins", "list")? || c.host.is_tuple(value)?)
}
impl Reader<'_, '_> {
    pub fn read_sparse(&self, args: &[Value]) -> Result<Inputs> {
        if args.len() == 1 && self.is_base(&args[0])? {
            return self.read(args);
        }
        let mut values = args.to_vec();
        if values.len() == 2 && self.c.host.same_object(&values[0], &Value::None) {
            values = vec![Value::None, Value::None, values[1].clone()];
        }
        if let [r, c, data] = values.as_slice() {
            return self.read_sparse3(r, c, data);
        }
        if values.len() == 1 && list(self.c, &values[0])? {
            let (rows, cols, data) = self.sparse_list(&values[0])?;
            return self.to_flat(rows, cols, data);
        }
        self.read(args)
    }
    fn read_sparse3(&self, r: &Value, col: &Value, data: &Value) -> Result<Inputs> {
        let c = self.c;
        let shape = match (
            c.host.same_object(r, &Value::None),
            c.host.same_object(col, &Value::None),
        ) {
            (true, true) => None,
            (false, false) => Some((index(c, r)?, index(c, col)?)),
            _ => return Err(ve("Pass rows=None and no cols for autosizing.")),
        };
        let mut smat = Smat::new();
        let callable = global(
            c,
            "collections.abc",
            "Callable",
            Value::Class("Callable".into()),
        )?;
        let dict = global(c, "sympy.containers", "Dict", Value::Class("Dict".into()))?;
        if c.host.instance_of(data, &callable)? {
            let Some((rows, cols)) = shape else {
                return Err(ve("None and None must be integers for this specification."));
            };
            return Ok((rows, cols, self.tabulate(rows, cols, data)?));
        } else if super::protocol::instance(c, data, "builtins", "dict")?
            || c.host.instance_of(data, &dict)?
        {
            map_items(c, &self.call(data, "items")?, |item| {
                let (key, v) = (get(c, &item, 0)?, get(c, &item, 1)?);
                let (r, col) = (index(c, &get(c, &key, 0)?)?, index(c, &get(c, &key, 1)?)?);
                if self.is_base(&v)? {
                    map_items(c, &self.call(&self.call(&v, "todok")?, "items")?, |kv| {
                        let fields = items(c, &kv)?;
                        let [ij, vv] = fields.as_slice() else {
                            return Err(Error::Type("expected pair".into()).into());
                        };
                        let ij = items(c, ij)?;
                        let [i, j] = ij.as_slice() else {
                            return Err(Error::Type("expected pair".into()).into());
                        };
                        let i = usize::try_from(c.index_big(i, "i")?)
                            .map_err(|_| ve("negative matrix index"))?;
                        let j = usize::try_from(c.index_big(j, "j")?)
                            .map_err(|_| ve("negative matrix index"))?;
                        update(c, &mut smat, r + i, col + j, vv.clone())
                    })?;
                } else if list(c, &v)? {
                    let (_, _, sub) = self.sparse_list(&v)?;
                    for ((i, j), vv) in sub {
                        update(c, &mut smat, r + i, col + j, vv)?;
                    }
                } else {
                    update(c, &mut smat, r, col, self.sympify(&v)?)?;
                }
                Ok(())
            })?;
        } else if is_sequence(c, data)? {
            let nested = map_items(c, data, |i| is_sequence(c, &i))?
                .into_iter()
                .any(|b| b);
            if nested {
                smat = self.sparse_list(data)?.2;
            } else {
                let (rows, cols) = shape.unwrap_or((0, 0));
                let n = slot::len(c, data)?;
                if shape.is_none() || n != rows * cols {
                    let show = |n: Option<usize>| n.map_or("None".into(), |n| n.to_string());
                    return Err(ve(format!(
                        "The length of the flat list ({n}) does not match the specified size ({} * {}).",
                        show(shape.map(|v| v.0)),
                        show(shape.map(|v| v.1))
                    )));
                }
                return Ok((rows, cols, map_items(c, data, |v| self.sympify(&v))?));
            }
        }
        let (rows, cols) = match shape {
            Some((rows, cols)) => {
                for &(i, j) in smat.keys() {
                    if (i != 0 && i >= rows) || (j != 0 && j >= cols) {
                        return Err(ve(format!(
                            "The location ({i}, {j}) is out of the designated range[0, {}]x[0, {}]",
                            rows as i64 - 1,
                            cols as i64 - 1
                        )));
                    }
                }
                (rows, cols)
            }
            None => (
                smat.keys().map(|k| k.0 + 1).max().unwrap_or(0),
                smat.keys().map(|k| k.1 + 1).max().unwrap_or(0),
            ),
        };
        self.to_flat(rows, cols, smat)
    }
    fn sparse_list(&self, value: &Value) -> Result<(usize, usize, Smat)> {
        let mut smat = Smat::new();
        let (mut cols, mut rows) = (0, 0);
        map_items(self.c, value, |row| {
            let i = rows;
            rows += 1;
            let values = if list(self.c, &row)? {
                items(self.c, &row)?
            } else {
                vec![row]
            };
            for (j, value) in values.iter().enumerate() {
                smat.insert((i, j), self.sympify(value)?);
            }
            cols = cols.max(values.len());
            Ok(())
        })?;
        Ok((if cols > 0 { rows } else { 0 }, cols, smat))
    }
    fn to_flat(&self, rows: usize, cols: usize, smat: Smat) -> Result<Inputs> {
        let zero = self.sympify(&Value::int(0))?;
        let mut flat = vec![zero; entry_count(rows, cols)?];
        for ((i, j), value) in smat {
            if i < rows && j < cols {
                flat[i * cols + j] = value;
            }
        }
        Ok((rows, cols, flat))
    }
}
fn update(c: &Ctx<'_>, smat: &mut Smat, i: usize, j: usize, value: Value) -> Result<()> {
    if !c.truthy(&value)? {
        return Ok(());
    }
    if let Some(old) = smat.get(&(i, j)) {
        if c.host.compare("!=", &value, old)? {
            return Err(ve(format!(
                "There is a collision at ({i}, {j}) for {} and {}.",
                c.host.to_str(&value)?,
                c.host.to_str(old)?
            )));
        }
    }
    smat.insert((i, j), value);
    Ok(())
}
