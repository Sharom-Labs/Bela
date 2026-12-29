//! Host-neutral MatrixBase constructor reader. State remains MatrixStorage.
use super::protocol::{global, items, map_items};
use crate::object::{attr, slot};
use crate::{Ctx, Result, Value};
use bela_core::{Compound, Error, Node};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub type Inputs = (usize, usize, Vec<Value>);

fn value_error(message: impl Into<String>) -> crate::NativeError {
    Error::InvalidArgument(message.into()).into()
}
fn not_understood() -> crate::NativeError {
    Error::Type("\nData type not understood; expecting list of lists or lists of values.".into())
        .into()
}
fn mismatch() -> crate::NativeError {
    value_error("mismatched dimensions")
}

/// Whether `value` is indexable and iterable, `str` and `dict` aside. A Python
/// object need not have `__iter__` for that, so its host decides.
pub fn is_sequence(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    match value {
        Value::List(_) | Value::Tuple(_) => return Ok(true),
        Value::None | Value::Bool(_) | Value::Int(_) | Value::Float(_) => return Ok(false),
        _ if c.host.exports_containers() => return c.host.is_sequence(value),
        _ => {}
    }
    Ok(attr::has(c, value, "__getitem__")?
        && attr::has(c, value, "__iter__")?
        && !super::protocol::instance(c, value, "builtins", "str")?
        && !super::protocol::instance(c, value, "builtins", "dict")?)
}

pub fn as_int(c: &Ctx<'_>, value: &Value) -> Result<i64> {
    let error = || {
        value_error(format!(
            "{} is not an integer",
            c.host.to_str(value).unwrap_or_default()
        ))
    };
    if matches!(value, Value::Bool(_))
        || matches!(c.host.primitive_value(value)?, Some(Value::Bool(_)))
    {
        return Err(error());
    }
    c.host
        .index_integer(value)
        .and_then(|i| i.to_i64().ok_or_else(error))
        .map_err(|_| error())
}

pub struct Reader<'a, 'h> {
    pub c: &'a Ctx<'h>,
    base: Value,
    sym: Value,
    pub evaluate: bool,
}
impl<'a, 'h> Reader<'a, 'h> {
    pub fn new(c: &'a Ctx<'h>, cls: Option<&Value>, evaluate: bool) -> Result<Self> {
        Ok(Self {
            c,
            base: global(
                c,
                "sympy.matrices.matrixbase",
                "MatrixBase",
                Value::Class("MatrixBase".into()),
            )?,
            sym: match cls {
                Some(cls) => attr::get(c, cls, "_sympify")?,
                None => global(c, "sympy.core", "sympify", Value::Builtin("sympify"))?,
            },
            evaluate,
        })
    }
    pub fn sympify(&self, value: &Value) -> Result<Value> {
        let v = self.c.host.call_object(&self.sym, vec![value.clone()])?;
        let expression = match &v {
            Value::Payload(__n16_payload_0)
                if bela_native_polys::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = bela_native_polys::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                v.to_expr()
            }
            _ => self.c.host.native_expression(&v)?,
        };
        if let Some(e) = expression
            && matches!(
                e.node(),
                Node::Compound(Compound::Poly | Compound::PurePoly, _)
            )
            && self.c.host.eq(&v, &Value::int(0))?
        {
            return Ok(Value::Expr(self.c.core.zero()));
        }
        Ok(v)
    }
    pub fn tabulate(&self, rows: usize, cols: usize, f: &Value) -> Result<Vec<Value>> {
        let entries = bela_core::matrix_data::entry_count(rows, cols)?;
        let cols = (0..cols)
            .map(|j| {
                self.c
                    .host
                    .call_object(&self.sym, vec![Value::int_u64(j as u64)])
            })
            .collect::<Result<Vec<_>>>()?;
        let mut flat = Vec::with_capacity(entries);
        for i in 0..rows {
            let si = self
                .c
                .host
                .call_object(&self.sym, vec![Value::int_u64(i as u64)])?;
            for sj in &cols {
                let entry = self.c.host.call_object(f, vec![si.clone(), sj.clone()])?;
                flat.push(self.sympify(&entry)?);
            }
        }
        Ok(flat)
    }
    pub fn is_base(&self, value: &Value) -> Result<bool> {
        self.c.host.instance_of(value, &self.base)
    }
    fn ismat(&self, value: &Value) -> Result<bool> {
        Ok(self.evaluate && self.is_base(value)?)
    }
    fn raw(&self, value: &Value) -> Result<bool> {
        Ok(is_sequence(self.c, value)? && !self.ismat(value)?)
    }
    /// Whether `value` is a matrix of another library, like mpmath's, which
    /// iterates over its entries and not over its rows.
    fn foreign_matrix(&self, value: &Value) -> Result<bool> {
        if matches!(
            value,
            Value::List(_)
                | Value::Tuple(_)
                | Value::None
                | Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
        ) || value.to_expr().is_some()
        {
            return Ok(false);
        }
        for name in ["cols", "rows", "tolist"] {
            if !attr::has(self.c, value, name)? {
                return Ok(false);
            }
        }
        Ok(!self.is_base(value)? && self.c.host.native_expression(value)?.is_none())
    }
    fn is_matrix_attr(&self, value: &Value) -> bool {
        attr::get(self.c, value, "is_Matrix")
            .and_then(|v| self.c.truthy(&v))
            .unwrap_or(false)
    }
    pub fn call(&self, value: &Value, name: &str) -> Result<Value> {
        self.c
            .host
            .call_object(&attr::get(self.c, value, name)?, vec![])
    }
    fn entries(&self, value: &Value) -> Result<Vec<Value>> {
        let mut out = vec![];
        map_items(self.c, &self.call(value, "tolist")?, |row| {
            map_items(self.c, &row, |item| {
                out.push(item);
                Ok(())
            })?;
            Ok(())
        })?;
        Ok(out)
    }
    fn usize(&self, value: &Value) -> Result<usize> {
        usize::try_from(self.c.index_big(value, "dimension")?)
            .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()).into())
    }
    fn shape(&self, value: &Value) -> Result<Vec<usize>> {
        map_items(self.c, &attr::get(self.c, value, "shape")?, |v| {
            self.usize(&v)
        })
    }
    fn any_shape(&self, value: &Value) -> Result<bool> {
        let shape = self.shape(value)?;
        let [r, c] = shape.as_slice() else {
            return Err(Error::Type("expected a pair".into()).into());
        };
        Ok(*r != 0 || *c != 0)
    }
    fn cols(&self, value: &Value) -> Result<usize> {
        self.usize(&attr::get(self.c, value, "cols")?)
    }
    fn stacked_rows<'v>(&self, mut matrices: impl Iterator<Item = &'v Value>) -> Result<usize> {
        matrices.try_fold(0usize, |rows, matrix| {
            let height = self.usize(&attr::get(self.c, matrix, "rows")?)?;
            rows.checked_add(height).ok_or_else(|| {
                Error::Overflow("matrix row count exceeds index range".into()).into()
            })
        })
    }
    pub fn read(&self, args: &[Value]) -> Result<Inputs> {
        match args {
            [] => Ok((0, 0, vec![])),
            [one] => self.read_one(one),
            [r, cols, data] => {
                let rows = as_int(self.c, r)?;
                let cols = as_int(self.c, cols)?;
                if rows < 0 || cols < 0 {
                    return Err(value_error(format!(
                        "Cannot create a {rows} x {cols} matrix. Both dimensions must be positive"
                    )));
                }
                let (rows, cols) = (rows as usize, cols as usize);
                let callable = global(
                    self.c,
                    "collections.abc",
                    "Callable",
                    Value::Class("Callable".into()),
                )?;
                if self.c.host.instance_of(data, &callable)? {
                    return Ok((rows, cols, self.tabulate(rows, cols, data)?));
                }
                if is_sequence(self.c, data)? {
                    if slot::len(self.c, data)? != rows * cols {
                        return Err(value_error("List length should be equal to rows*columns"));
                    }
                    let flat = map_items(self.c, data, |v| self.sympify(&v))?;
                    return Ok((rows, cols, flat));
                }
                Err(not_understood())
            }
            _ => Err(not_understood()),
        }
    }
    pub fn read_one(&self, a: &Value) -> Result<Inputs> {
        if self.is_base(a)? {
            let flat = items(self.c, &self.call(a, "flat")?)?;
            return Ok((
                self.usize(&attr::get(self.c, a, "rows")?)?,
                self.cols(a)?,
                flat,
            ));
        }
        let basic = a.to_expr().is_some() || self.c.host.native_expression(a)?.is_some();
        if basic && self.is_matrix_attr(a) {
            let explicit = self.call(a, "as_explicit")?;
            let flat = items(self.c, &self.call(&explicit, "flat")?)?;
            return Ok((
                self.usize(&attr::get(self.c, a, "rows")?)?,
                self.cols(a)?,
                flat,
            ));
        }
        if attr::has(self.c, a, "__array__")? {
            let array = self.call(a, "__array__")?;
            return match self.shape(&array)?.as_slice() {
                [rows, cols] => {
                    let flat =
                        map_items(self.c, &self.call(&array, "ravel")?, |v| self.sympify(&v))?;
                    Ok((*rows, *cols, flat))
                }
                [rows] => {
                    let flat = map_items(self.c, &array, |v| self.sympify(&v))?;
                    Ok((*rows, 1, flat))
                }
                _ => {
                    Err(Error::Unsupported("SymPy supports just 1D and 2D matrices".into()).into())
                }
            };
        }
        if self.foreign_matrix(a)? {
            let flat = self.entries(a)?;
            let flat = flat
                .iter()
                .map(|v| self.sympify(v))
                .collect::<Result<_>>()?;
            return Ok((
                self.usize(&attr::get(self.c, a, "rows")?)?,
                self.cols(a)?,
                flat,
            ));
        }
        if !is_sequence(self.c, a)? {
            return Err(not_understood());
        }
        let mut dat = items(self.c, a)?;
        if self.evaluate {
            for block in &mut dat {
                if self.foreign_matrix(block)? {
                    *block = self.sympify(block)?;
                }
            }
        }
        let dat = if self.evaluate {
            super::explicit::make_explicit_rows(self.c, dat)?
        } else {
            dat
        };
        if dat.is_empty() {
            return Ok((0, 0, vec![]));
        }
        let raws = dat
            .iter()
            .map(|v| self.raw(v))
            .collect::<Result<Vec<_>>>()?;
        let mats = dat
            .iter()
            .map(|v| self.ismat(v))
            .collect::<Result<Vec<_>>>()?;
        if raws.iter().all(|r| *r) && slot::len(self.c, &dat[0])? == 0 {
            for row in &dat {
                if slot::len(self.c, row)? != 0 {
                    return Err(mismatch());
                }
            }
            return Ok((dat.len(), 0, vec![]));
        }
        if !raws.iter().zip(&mats).any(|(r, m)| *r || *m) {
            let flat = dat
                .iter()
                .map(|v| self.sympify(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok((flat.len(), usize::from(!flat.is_empty()), flat));
        }
        if self.evaluate && mats.iter().all(|m| *m) {
            let mut ncol = vec![];
            for value in &dat {
                if self.any_shape(value)? {
                    add(&mut ncol, self.cols(value)?);
                }
            }
            return match ncol.as_slice() {
                [] => Ok((0, 0, vec![])),
                // A zero-width block still contributes its height; the
                // flattened entries cannot tell us what that height is.
                [0] => Ok((self.stacked_rows(dat.iter())?, 0, vec![])),
                [cols] => {
                    let mut flat = vec![];
                    for value in &dat {
                        flat.extend(self.entries(value)?);
                    }
                    Ok((flat.len() / cols, *cols, flat))
                }
                _ => Err(mismatch()),
            };
        }
        if self.evaluate && mats.iter().any(|m| *m) {
            let mut ncol = vec![];
            let mut flat = vec![];
            for (k, value) in dat.iter().enumerate() {
                if mats[k] {
                    flat.extend(self.entries(value)?);
                    if self.any_shape(value)? {
                        add(&mut ncol, self.cols(value)?);
                    }
                } else if raws[k] {
                    if self.c.truthy(value)? {
                        add(&mut ncol, slot::len(self.c, value)?);
                        map_items(self.c, value, |item| {
                            flat.push(self.sympify(&item)?);
                            Ok(())
                        })?;
                    }
                } else {
                    add(&mut ncol, 1);
                    flat.push(value.clone());
                }
                if ncol.len() > 1 {
                    return Err(mismatch());
                }
            }
            let cols = ncol.pop().ok_or_else(|| crate::NativeError::Raised {
                module: "builtins",
                class: "KeyError",
                args: vec![Value::str("pop from an empty set")],
                message: "pop from an empty set".into(),
            })?;
            if cols == 0 {
                let blocks = dat
                    .iter()
                    .zip(&mats)
                    .filter_map(|(v, is_matrix)| is_matrix.then_some(v));
                return Ok((self.stacked_rows(blocks)?, 0, flat));
            }
            return Ok((flat.len() / cols, cols, flat));
        }
        let mut flat = vec![];
        let mut ncol = vec![];
        let mut rows = 0;
        for row in &dat {
            if !is_sequence(self.c, row)? && !self.is_matrix_attr(row) {
                return Err(value_error("expecting list of lists"));
            }
            if attr::has(self.c, row, "__array__")? && self.shape(row)?.contains(&0) {
                continue;
            }
            let values = items(self.c, row)?;
            if self.evaluate && values.is_empty() {
                // The all-empty raw-list case was handled before this
                // loop. The pinned constructor rejects this empty block
                // row when assembling a mixed-width initializer.
                return Err(Error::ZeroDivision("division by zero".into()).into());
            }
            let all_mats = values
                .iter()
                .map(|v| self.ismat(v))
                .collect::<Result<Vec<_>>>()?;
            let (r, cols, part) = if self.evaluate && all_mats.iter().all(|m| *m) {
                let ts = values
                    .iter()
                    .map(|v| attr::get(self.c, v, "T"))
                    .collect::<Result<Vec<_>>>()?;
                let (r, cols, transposed) = self.read_one(&Value::List(ts))?;
                let mut part = Vec::with_capacity(r * cols);
                for j in 0..cols {
                    for i in 0..r {
                        part.push(transposed[i * cols + j].clone());
                    }
                }
                (cols, r, part)
            } else if self.is_matrix_attr(row) {
                (1, 1, vec![row.clone()])
            } else {
                let part = values
                    .iter()
                    .map(|v| self.sympify(v))
                    .collect::<Result<Vec<_>>>()?;
                (1, part.len(), part)
            };
            add(&mut ncol, cols);
            if ncol.len() > 1 {
                return Err(mismatch());
            }
            flat.extend(part);
            rows += r;
        }
        Ok((rows, ncol.pop().unwrap_or(0), flat))
    }
}
fn add(columns: &mut Vec<usize>, value: usize) {
    if !columns.contains(&value) {
        columns.push(value);
    }
}

pub static CREATE: crate::Op = crate::Op::function(
    "_slim_ma1_creation_inputs",
    "sympy_bela._runtime._mat_creation_inputs",
    &[
        crate::op::pos("cls", crate::Ty::Any),
        crate::op::pos("args", crate::Ty::Any),
        crate::op::pos("evaluate", crate::Ty::Any),
    ],
    crate::Ty::Any,
    |c, a| {
        let evaluate = c.host.strict_bool(&a.value(2), "evaluate")?;
        let cls = a.value(0);
        let reader = Reader::new(c, Some(&cls), evaluate)?;
        let sparse = global(
            c,
            "sympy.matrices.sparse",
            "SparseRepMatrix",
            Value::Class("SparseRepMatrix".into()),
        )?;
        let args = items(c, &a.value(1))?;
        let (rows, cols, flat) = if c.host.subclass_of(&cls, &sparse)? {
            reader.read_sparse(&args)?
        } else {
            reader.read(&args)?
        };
        Ok(Value::Tuple(vec![
            Value::int_u64(rows as u64),
            Value::int_u64(cols as u64),
            Value::List(flat),
        ]))
    },
)
.borrow_objects();
// Class-body references retain the public sympify function's identity.
// These static C lookup transports do not declare separate Python methods.
pub static SYMPIFY: crate::Op = crate::Op::alias(
    &bela_native_core_ops::ops::core::SYMPIFY,
    "MatrixBase._sympify",
    "sympy_bela._runtime._ma1_matrix_sympify",
    "MatrixBase",
)
.staticmethod();
pub static SPARSE_SYMPIFY: crate::Op = crate::Op::alias(
    &bela_native_core_ops::ops::core::SYMPIFY,
    "SparseRepMatrix._sympify",
    "sympy_bela._runtime._ma1_sparse_sympify",
    "SparseRepMatrix",
)
.staticmethod();
crate::register_ops! { CREATE, SYMPIFY, SPARSE_SYMPIFY }
