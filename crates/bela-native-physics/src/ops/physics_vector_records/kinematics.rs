//! Shared frame/point storage and virtual kinematics capabilities.
use crate::object::{attr, base, dict, iter, list, slot};
use crate::{Arith, Ctx, NativeError, Result, Value, raw_ops};
use bela_core::{Context, Error, Expr, Node};
use bela_native_matrix_support::MatrixHost as _;
use bela_physics::prelude::VectorOrientContext;
use bela_physics::vector::{Arith as ScalarArith, Kinematics, Points, Relation};

pub struct KinematicsAdapter<'a, 'host, const CANONICAL_ZERO: bool> {
    pub c: &'a Ctx<'host>,
}

pub type NativeKin<'a, 'host> = KinematicsAdapter<'a, 'host, false>;
pub type SourceKin<'a, 'host> = KinematicsAdapter<'a, 'host, true>;

pub fn same(c: &Ctx<'_>, a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Shared(a), Value::Shared(b)) => a.is(b),
        _ => c.host.same_object(a, b),
    }
}

pub fn item(c: &Ctx<'_>, value: &Value, i: usize) -> Result<Value> {
    slot::get_item(c, value, &Value::int(i as i64))
}

pub fn call(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    let function = base::global_value(c, "sympy", name, Value::Builtin(name))?;
    base::construct(c, &function, args, vec![])
}

pub fn vector(c: &Ctx<'_>, value: Value) -> Result<Value> {
    let class = match c
        .host
        .native_class_object(&crate::ops::physics_vector_owner108::CLASS)?
    {
        Some(class) => class,
        None => Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
    };
    base::construct(c, &class, vec![value], vec![])
}

impl<const CANONICAL_ZERO: bool> KinematicsAdapter<'_, '_, CANONICAL_ZERO> {
    fn native_diff(&self, expression: &Expr, variable: &Expr) -> Result<Option<Expr>> {
        if matches!(
            expression.node(),
            Node::Opaque(..) | Node::Compound(bela_core::Compound::Tuple, _)
        ) || bela_matrices::is_matrix(expression)
            || !matches!(variable.node(), Node::Symbol(_))
        {
            return Ok(None);
        }
        let counts = [(variable.clone(), self.c.core.integer(1))];
        Ok(Some(self.c.detached(|| {
            expression
                .context()
                .derivative_simplify(expression, &counts, true, true)
        })?))
    }

    fn immutable_entries(
        &self,
        column: &Value,
        rows: usize,
        cols: usize,
    ) -> Result<Option<Vec<Expr>>> {
        let actual = self.c.host.class_of(column)?;
        if !self
            .c
            .host
            .same_object(&actual, &Value::Class("ImmutableDenseMatrix".into()))
        {
            return Ok(None);
        }
        let matrix = bela_core::matrix_node::to_matrix(&self.c.convert(column)?)?;
        Ok((matrix.rows == rows && matrix.cols == cols).then_some(matrix.data))
    }

    pub(super) fn dense_entries(
        &self,
        value: &Value,
        rows: usize,
        cols: usize,
    ) -> Result<Option<Vec<Expr>>> {
        let actual = self.c.host.class_of(value)?;
        if self
            .c
            .host
            .same_object(&actual, &Value::Class("MutableDenseMatrix".into()))
        {
            // Native carriers already are the matrix transport; only runtime
            // Matrix views need their `_storage` codec unwrapped first.
            if bela_native_matrix_support::get(value).is_some()
                || matches!(value, Value::Shared(owner)
                    if owner.typed::<bela_core::matrix_data::MatrixStorage>().is_some())
            {
                let matrix = self.c.host.matrix(value)?;
                return Ok((matrix.rows == rows && matrix.cols == cols).then_some(matrix.data));
            }
            let rep = attr::get(self.c, value, "_storage")?;
            let Some(owner) = self.c.host.shared_object(&rep)? else {
                return Ok(None);
            };
            let Some(storage) = owner.typed::<bela_core::matrix_data::MatrixStorage>() else {
                return Ok(None);
            };
            let matrix = storage
                .lock()
                .map_err(|_| Error::Runtime("shared matrix state poisoned".into()))?;
            return Ok((matrix.rows == rows && matrix.cols == cols).then(|| matrix.data.clone()));
        }
        self.immutable_entries(value, rows, cols)
    }

    fn native_col_diff(&self, entries: &[Expr], variable: &Expr) -> Result<Option<Vec<Expr>>> {
        let mut output = Vec::with_capacity(entries.len());
        for entry in entries {
            let Some(derivative) = self.native_diff(entry, variable)? else {
                return Ok(None);
            };
            output.push(derivative);
        }
        Ok(Some(output))
    }
    fn field(&self, object: &Value, name: &str) -> Result<Value> {
        let fields = attr::get(self.c, object, "__dict__")?;
        slot::get_item(self.c, &fields, &Value::str(name))
            .or_else(|_| attr::get(self.c, object, name))
    }

    fn lookup(&self, object: &Value, name: &str, key: &Value) -> Result<Option<Value>> {
        let dictionary = self.field(object, name)?;
        if self.c.host.exports_containers() {
            if self.c.host.builtin_type_is(&dictionary, "dict", false)? {
                let class = self.c.host.class_of(&Value::Dict(vec![]))?;
                let sentinel = self.c.host.list_value(&Value::List(vec![]))?;
                let get = attr::get(self.c, &class, "get")?;
                let value = base::construct(
                    self.c,
                    &get,
                    vec![dictionary, key.clone(), sentinel.clone()],
                    vec![],
                )?;
                return Ok((!same(self.c, &value, &sentinel)).then_some(value));
            }
        }
        if let Some(state) = dict::of(&dictionary) {
            let sentinel = Value::Shared(list::new(vec![]).object());
            let value = dict::get(self.c, &state, key, sentinel.clone())?;
            return Ok((!same(self.c, &value, &sentinel)).then_some(value));
        }
        if slot::contains(self.c, &dictionary, key)? {
            Ok(Some(slot::get_item(self.c, &dictionary, key)?))
        } else {
            Ok(None)
        }
    }

    fn mapping(&self, pairs: &[(Expr, Expr)]) -> Result<Value> {
        let state = dict::new(dict::Flavor::Dict);
        for (key, value) in pairs {
            dict::set_item(
                self.c,
                &state,
                Value::Expr(key.clone()),
                Value::Expr(value.clone()),
            )?;
        }
        Ok(Value::Shared(state.object()))
    }

    fn scalar_call(&self, name: &'static str, args: Vec<Value>) -> Result<Expr> {
        self.c.convert(&call(self.c, name, args)?)
    }
}

impl<const CANONICAL_ZERO: bool> Kinematics for KinematicsAdapter<'_, '_, CANONICAL_ZERO> {
    type Frame = Value;
    type Vector = Value;
    type Col = Value;
    type Err = NativeError;

    fn context(&self) -> Context {
        self.c.core.clone()
    }
    fn same(&self, a: &Value, b: &Value) -> bool {
        same(self.c, a, b)
    }
    fn frame_name(&mut self, frame: &Value) -> Result<String> {
        self.c.host.to_str(&attr::get(self.c, frame, "name")?)
    }
    fn adjacent(&mut self, frame: &Value, relation: Relation) -> Result<Vec<Value>> {
        let relations = attr::get(self.c, frame, "_dlist")?;
        let dictionary = item(self.c, &relations, relation as usize)?;
        iter::items(self.c, &attr::call(self.c, &dictionary, "keys", vec![])?)
    }
    fn ang_edge(&mut self, a: &Value, b: &Value, acc: bool) -> Result<Option<Value>> {
        self.lookup(
            a,
            if acc {
                "_ang_acc_dict"
            } else {
                "_ang_vel_dict"
            },
            b,
        )
    }
    fn set_ang_edge(&mut self, a: &Value, b: &Value, value: Value, acc: bool) -> Result<()> {
        let dictionary = attr::get(
            self.c,
            a,
            if acc {
                "_ang_acc_dict"
            } else {
                "_ang_vel_dict"
            },
        )?;
        slot::set_item(self.c, &dictionary, b.clone(), value)
    }
    fn orient_dcm(&mut self, child: &Value, parent: &Value, dcm: Expr) -> Result<()> {
        attr::call(
            self.c,
            child,
            "_dcm",
            vec![parent.clone(), Value::Expr(dcm)],
        )?;
        Ok(())
    }
    fn clear_variable_maps(&mut self, frame: &Value) -> Result<()> {
        attr::set(
            self.c,
            frame,
            "_var_dict",
            Value::Shared(dict::new(dict::Flavor::Dict).object()),
        )
    }
    fn variable_map(&mut self, a: &Value, b: &Value) -> Result<Vec<(Expr, Expr)>> {
        let mapping = attr::call(self.c, a, "variable_map", vec![b.clone()])?;
        let mut out = Vec::new();
        let cursor = iter::of(self.c, &attr::call(self.c, &mapping, "items", vec![])?)?;
        while let Some(pair) = self.c.host.next_object(&cursor)? {
            out.push((
                self.c.convert(&item(self.c, &pair, 0)?)?,
                self.c.convert(&item(self.c, &pair, 1)?)?,
            ));
        }
        Ok(out)
    }
    fn time(&mut self) -> Result<Expr> {
        self.c
            .convert(&crate::ops::physics_vector::time_symbol(self.c)?)
    }
    fn coordinate_frames(
        &mut self,
        col: Option<&Value>,
        scalar: Option<&Expr>,
        frame: &Value,
    ) -> Result<Vec<Value>> {
        let object = match (col, scalar) {
            (Some(col), _) => col.clone(),
            (None, Some(scalar)) => Value::Expr(scalar.clone()),
            _ => return Ok(vec![]),
        };
        let coordinate = base::global_value(
            self.c,
            "sympy.physics.vector",
            "CoordinateSym",
            Value::Class("CoordinateSym".into()),
        )?;
        let frames = crate::object::set::new(self.c, crate::object::set::Flavor::Set)?;
        let cursor = iter::of(self.c, &attr::get(self.c, &object, "free_symbols")?)?;
        while let Some(symbol) = self.c.host.next_object(&cursor)? {
            if self.c.host.instance_of(&symbol, &coordinate)? {
                let other = attr::get(self.c, &symbol, "frame")?;
                if !self
                    .c
                    .truthy(&self.c.host.rich_compare("==", &other, frame)?)?
                {
                    crate::object::set::add(self.c, &frames, attr::get(self.c, &symbol, "frame")?)?;
                }
            }
        }
        iter::items(self.c, &Value::Shared(frames.object()))
    }
    fn index_error(&mut self, message: &str) -> NativeError {
        Error::Index(message.into()).into()
    }
    fn v_zero(&mut self) -> Result<Value> {
        vector(self.c, Value::int(0))
    }
    fn v_axis(&mut self, frame: &Value, i: usize) -> Result<Value> {
        attr::get(self.c, frame, ["x", "y", "z"][i])
    }
    fn v_terms(&mut self, value: &Value) -> Result<Vec<(Value, Value)>> {
        let mut out = Vec::new();
        let cursor = iter::of(self.c, &attr::get(self.c, value, "args")?)?;
        while let Some(pair) = self.c.host.next_object(&cursor)? {
            out.push((item(self.c, &pair, 0)?, item(self.c, &pair, 1)?));
        }
        Ok(out)
    }
    fn v_new(&mut self, terms: Vec<(Value, Value)>) -> Result<Value> {
        vector(
            self.c,
            Value::Shared(
                list::new(
                    terms
                        .into_iter()
                        .map(|(col, frame)| Value::Tuple(vec![col, frame]))
                        .collect(),
                )
                .object(),
            ),
        )
    }
    fn v_add(&mut self, a: &Value, b: &Value) -> Result<Value> {
        raw_ops::binary(self.c, Arith::Add, a, b)
    }
    fn v_neg(&mut self, v: &Value) -> Result<Value> {
        raw_ops::negate(self.c, v)
    }
    fn v_scale(&mut self, v: &Value, s: &Expr) -> Result<Value> {
        raw_ops::binary(self.c, Arith::Mul, v, &Value::Expr(s.clone()))
    }
    fn v_cross(&mut self, a: &Value, b: &Value) -> Result<Value> {
        attr::call(self.c, a, "cross", vec![b.clone()])
    }
    fn v_express(&mut self, v: &Value, f: &Value) -> Result<Value> {
        attr::call(self.c, v, "express", vec![f.clone()])
    }
    fn v_normalize(&mut self, v: &Value) -> Result<Value> {
        attr::call(self.c, v, "normalize", vec![])
    }
    fn v_is_zero(&mut self, v: &Value) -> Result<bool> {
        if CANONICAL_ZERO {
            return super::dyadic_state::eq_zero(self.c, v);
        }
        crate::raw_ops::equal_objects(self.c, v, &Value::int(0))
    }
    fn c_new(&mut self, entries: Vec<Expr>) -> Result<Value> {
        Ok(Value::Expr(bela_core::matrix_node::new(
            self.c.core,
            entries.len(),
            1,
            entries,
        )?))
    }
    fn c_entries(&mut self, col: &Value) -> Result<Vec<Expr>> {
        if let Some(entries) = self.dense_entries(col, 3, 1)? {
            return Ok(entries);
        }
        let cursor = iter::of(self.c, col)?;
        let mut entries = Vec::new();
        while let Some(entry) = self.c.host.next_object(&cursor)? {
            entries.push(self.c.convert(&entry)?);
        }
        Ok(entries)
    }
    fn c_diff(&mut self, col: &Value, variable: &Expr) -> Result<Value> {
        if let Some(entries) = self.immutable_entries(col, 3, 1)?
            && let Some(derivatives) = self.native_col_diff(&entries, variable)?
        {
            return self.c_new(derivatives);
        }
        attr::call(self.c, col, "diff", vec![Value::Expr(variable.clone())])
    }
    fn c_subs(&mut self, col: &Value, pairs: &[(Expr, Expr)]) -> Result<Value> {
        if pairs.is_empty() && self.immutable_entries(col, 3, 1)?.is_some() {
            return Ok(col.clone());
        }
        attr::call(self.c, col, "subs", vec![self.mapping(pairs)?])
    }
    fn dcm_constant(&mut self, a: &Value, b: &Value, variable: &Expr) -> Result<bool> {
        let matrix = attr::call(self.c, a, "dcm", vec![b.clone()])?;
        if let Some(entries) = self.dense_entries(&matrix, 3, 3)?
            && let Some(derivatives) = self.native_col_diff(&entries, variable)?
        {
            return Ok(derivatives.iter().all(Expr::is_zero));
        }
        let zero = call(self.c, "zeros", vec![Value::int(3), Value::int(3)])?;
        let diff = attr::call(self.c, &matrix, "diff", vec![Value::Expr(variable.clone())])?;
        self.c
            .truthy(&self.c.host.rich_compare("==", &diff, &zero)?)
    }
    fn s_diff(&mut self, value: &Expr, variable: &Expr, order: &Expr) -> Result<Expr> {
        if order.is_one()
            && let Some(derivative) = self.native_diff(value, variable)?
        {
            return Ok(derivative);
        }
        self.scalar_call(
            "diff",
            vec![
                Value::Expr(value.clone()),
                Value::Expr(variable.clone()),
                Value::Expr(order.clone()),
            ],
        )
    }
    fn s_subs(&mut self, value: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        if pairs.is_empty() {
            return Ok(value.clone());
        }
        self.c.convert(&attr::call(
            self.c,
            &Value::Expr(value.clone()),
            "subs",
            vec![self.mapping(pairs)?],
        )?)
    }
    fn s_arith(&self, op: ScalarArith, a: &Expr, b: &Expr) -> Result<Expr> {
        if bela_core::parameters::evaluate()
            && !matches!(a.node(), Node::Opaque(..))
            && !matches!(b.node(), Node::Opaque(..))
        {
            return Ok(self.c.core.py_arith(op, a, b)?);
        }
        let left = Value::Expr(a.clone());
        let right = Value::Expr(b.clone());
        let result = match op {
            ScalarArith::Add => raw_ops::binary(self.c, Arith::Add, &left, &right)?,
            ScalarArith::Sub => raw_ops::binary(self.c, Arith::Sub, &left, &right)?,
            ScalarArith::Mul => raw_ops::binary(self.c, Arith::Mul, &left, &right)?,
            ScalarArith::Pow => match self.c.host.binary_operator("**", &left, &right)? {
                Some(value) => value,
                None => Value::Expr(self.c.core.py_arith(op, a, b)?),
            },
        };
        self.c.convert(&result)
    }
    fn s_is_zero(&mut self, value: &Expr) -> Result<bool> {
        if !matches!(value.node(), Node::Opaque(..)) {
            let zero = self.c.core.integer(0);
            return Ok(*value == zero || bela_polytools::pure_eq(value, &zero));
        }
        self.c.truthy(&self.c.host.rich_compare(
            "==",
            &Value::Expr(value.clone()),
            &Value::int(0),
        )?)
    }
    fn dcm_entries(&mut self, a: &Value, b: &Value) -> Result<(usize, usize, Vec<Expr>)> {
        let matrix = attr::call(self.c, a, "dcm", vec![b.clone()])?;
        let shape = attr::get(self.c, &matrix, "shape")?;
        let rows = self.c.index(&item(self.c, &shape, 0)?, "rows")?;
        let cols = self.c.index(&item(self.c, &shape, 1)?, "cols")?;
        let entries = iter::items(self.c, &matrix)?
            .iter()
            .map(|e| self.c.convert(e))
            .collect::<Result<_>>()?;
        Ok((rows as usize, cols as usize, entries))
    }
    fn s_expand(&mut self, value: &Expr) -> Result<Expr> {
        self.scalar_call("expand", vec![Value::Expr(value.clone())])
    }
    fn s_trigsimp(&mut self, value: &Expr) -> Result<Expr> {
        let function = base::global_value(self.c, "sympy", "trigsimp", Value::Builtin("trigsimp"))?;
        self.c.convert(&base::construct(
            self.c,
            &function,
            vec![Value::Expr(value.clone())],
            vec![("recursive".into(), Value::Bool(true))],
        )?)
    }
    fn linear_coeffs(&mut self, col: &Value, speeds: &[Expr]) -> Result<Vec<Vec<Expr>>> {
        let result = call(
            self.c,
            "linear_eq_to_matrix",
            vec![
                col.clone(),
                Value::List(speeds.iter().cloned().map(Value::Expr).collect()),
            ],
        )?;
        let matrix = item(self.c, &result, 0)?;
        let shape = attr::get(self.c, &matrix, "shape")?;
        let rows = self.c.index(&item(self.c, &shape, 0)?, "rows")?;
        let cols = self.c.index(&item(self.c, &shape, 1)?, "cols")?;
        let mut out = Vec::new();
        for i in 0..rows {
            let mut row = Vec::new();
            for j in 0..cols {
                let key = Value::Tuple(vec![Value::int(i), Value::int(j)]);
                row.push(self.c.convert(&slot::get_item(self.c, &matrix, &key)?)?);
            }
            out.push(row);
        }
        Ok(out)
    }
}

impl<const CANONICAL_ZERO: bool> Points for KinematicsAdapter<'_, '_, CANONICAL_ZERO> {
    type Point = Value;
    fn same_point(&self, a: &Value, b: &Value) -> bool {
        same(self.c, a, b)
    }
    fn point_name(&mut self, point: &Value) -> Result<String> {
        self.c.host.to_str(&attr::get(self.c, point, "name")?)
    }
    fn positions(&mut self, point: &Value) -> Result<Vec<(Value, Value)>> {
        let mapping = attr::get(self.c, point, "_pos_dict")?;
        let items = attr::call(self.c, &mapping, "items", vec![])?;
        iter::items(self.c, &items)?
            .iter()
            .map(|pair| Ok((item(self.c, pair, 0)?, item(self.c, pair, 1)?)))
            .collect()
    }
    fn set_position(&mut self, a: &Value, b: &Value, value: Value) -> Result<()> {
        slot::set_item(
            self.c,
            &attr::get(self.c, a, "_pos_dict")?,
            b.clone(),
            value,
        )
    }
    fn motion(&mut self, point: &Value, frame: &Value, acc: bool) -> Result<Option<Value>> {
        self.lookup(point, if acc { "_acc_dict" } else { "_vel_dict" }, frame)
    }
    fn set_motion(&mut self, point: &Value, frame: &Value, value: Value, acc: bool) -> Result<()> {
        slot::set_item(
            self.c,
            &attr::get(self.c, point, if acc { "_acc_dict" } else { "_vel_dict" })?,
            frame.clone(),
            value,
        )
    }
    fn warn(&mut self, message: &str) -> Result<()> {
        let fill = base::global_value(self.c, "sympy.utilities.misc", "filldedent", Value::None)?;
        let message = if matches!(fill, Value::None) {
            Value::str(&bela_core::error_text::filldedent(message))
        } else {
            base::construct(self.c, &fill, vec![Value::str(message)], vec![])?
        };
        let warn = self.c.host.module_value("warnings", "warn", Value::None)?;
        if matches!(warn, Value::None) {
            return self.c.host.warning(
                "builtins",
                "UserWarning",
                &self.c.host.to_str(&message)?,
                1,
            );
        }
        base::construct(self.c, &warn, vec![message], vec![])?;
        Ok(())
    }
    fn is_value_error(&mut self, error: &NativeError) -> bool {
        self.c.host.is_value_error(error)
    }
    fn no_path(&mut self, a: &Value, b: &Value) -> NativeError {
        let message = (|| -> Result<Value> {
            let prefix = raw_ops::binary(
                self.c,
                Arith::Add,
                &Value::str("No Connecting Path found between "),
                &attr::get(self.c, b, "name")?,
            )?;
            let prefix = raw_ops::binary(self.c, Arith::Add, &prefix, &Value::str(" and "))?;
            raw_ops::binary(self.c, Arith::Add, &prefix, &attr::get(self.c, a, "name")?)
        })();
        match message {
            Ok(message) => match self.c.host.to_str(&message) {
                Ok(message) => Error::InvalidArgument(message).into(),
                Err(error) => error,
            },
            Err(error) => error,
        }
    }
}
