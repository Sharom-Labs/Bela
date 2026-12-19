//! Exact-layout Vector component projection and basis text fast paths.
use super::kinematics::{item, same};
use crate::object::{attr, base, iter};
use crate::{Ctx, Result, Value};
use bela_core::{Expr, Node, Number, matrix_node};
use bela_physics::prelude::VectorOpsContext;

pub struct Term {
    pub col: Vec<Expr>,
    pub frame: Value,
    pub original: Option<Value>,
}

fn class(c: &Ctx<'_>, spec: &'static crate::object::class::ClassSpec) -> Result<Value> {
    match c.host.native_class_object(spec)? {
        Some(class) => Ok(class),
        None => Ok(Value::ClassIdentity(spec.identity())),
    }
}

pub fn immutable_entries(
    c: &Ctx<'_>,
    column: &Value,
    rows: usize,
    cols: usize,
) -> Result<Option<Vec<Expr>>> {
    let actual = c.host.class_of(column)?;
    if !c
        .host
        .same_object(&actual, &Value::Class("ImmutableDenseMatrix".into()))
    {
        return Ok(None);
    }
    let matrix = matrix_node::to_matrix(&c.convert(column)?)?;
    Ok((matrix.rows == rows && matrix.cols == cols).then_some(matrix.data))
}

pub fn terms(c: &Ctx<'_>, value: &Value) -> Result<Option<Vec<Term>>> {
    let actual = c.host.class_of(value)?;
    let canonical = class(c, &crate::ops::physics_vector_owner108::CLASS)?;
    if !c.host.same_object(&actual, &canonical) {
        return Ok(None);
    }
    let args = attr::get(c, value, "args")?;
    if !c.host.builtin_type_is(&args, "list", false)? {
        return Ok(None);
    }
    let cursor = base::call_on_class(
        c,
        base::Base::Named("builtins", "list"),
        "__iter__",
        vec![args],
        vec![],
    )?;
    let mut out = Vec::new();
    for pair in iter::items(c, &cursor)? {
        if !c.host.builtin_type_is(&pair, "tuple", false)? {
            return Ok(None);
        }
        let pair = c.host.tuple_items(&pair)?;
        if pair.len() != 2 {
            return Ok(None);
        }
        let matrix = &pair[0];
        let frame = &pair[1];
        let frame_class = class(c, &super::frame::CLASS)?;
        let actual = c.host.class_of(frame)?;
        if !c.host.same_object(&actual, &frame_class) {
            return Ok(None);
        }
        let Some(col) = immutable_entries(c, matrix, 3, 1)? else {
            return Ok(None);
        };
        out.push(Term {
            col,
            frame: frame.clone(),
            original: Some(matrix.clone()),
        });
    }
    Ok(Some(out))
}

pub fn unit_str(c: &Ctx<'_>, value: &Value) -> Result<Option<String>> {
    let Some(terms) = terms(c, value)? else {
        return Ok(None);
    };
    if terms.is_empty() {
        return Ok(Some("0".into()));
    }
    let mut signs = Vec::with_capacity(terms.len());
    for term in &terms {
        let mut sign = [0i8; 3];
        for (index, expression) in term.col.iter().enumerate() {
            let Node::Number(Number::Integer(integer)) = expression.node() else {
                return Ok(None);
            };
            sign[index] = match integer.to_i64() {
                Some(value @ -1..=1) => value as i8,
                _ => return Ok(None),
            };
        }
        signs.push(sign);
    }
    let mut order: Vec<usize> = (0..terms.len()).collect();
    if terms.len() > 1 {
        let mut firsts: Vec<usize> = Vec::new();
        for index in 0..terms.len() {
            match firsts
                .iter_mut()
                .find(|old| same(c, &terms[**old].frame, &terms[index].frame))
            {
                Some(old) => *old = index,
                None => firsts.push(index),
            }
        }
        let mut keyed = Vec::with_capacity(firsts.len());
        for index in firsts {
            let key = c.index(&attr::get(c, &terms[index].frame, "index")?, "index")?;
            keyed.push((key, index));
        }
        keyed.sort_by_key(|(key, _)| *key);
        order = keyed.into_iter().map(|(_, index)| index).collect();
    }
    let mut text = String::new();
    for index in order {
        let labels = attr::get(c, &terms[index].frame, "str_vecs")?;
        for (axis, sign) in signs[index].iter().enumerate() {
            let prefix = match *sign {
                1 => " + ",
                -1 => " - ",
                _ => continue,
            };
            text.push_str(prefix);
            text.push_str(&c.string(&item(c, &labels, axis)?, "basis label")?);
        }
    }
    Ok(Some(
        text.strip_prefix(" + ")
            .or_else(|| text.strip_prefix(' '))
            .unwrap_or(&text)
            .to_owned(),
    ))
}

pub enum FrameError {
    Native(crate::NativeError),
    Fallback,
}
impl From<bela_core::Error> for FrameError {
    fn from(error: bela_core::Error) -> Self {
        Self::Native(error.into())
    }
}
impl From<crate::NativeError> for FrameError {
    fn from(error: crate::NativeError) -> Self {
        Self::Native(error)
    }
}

pub struct Frames<'a, 'host> {
    pub c: &'a Ctx<'host>,
}
impl bela_physics::vector::Frames for Frames<'_, '_> {
    type Frame = Value;
    type Err = FrameError;
    fn same(&self, a: &Value, b: &Value) -> bool {
        same(self.c, a, b)
    }
    fn dcm(&mut self, a: &Value, b: &Value) -> std::result::Result<(Vec<Expr>, bool), FrameError> {
        let matrix = attr::call(self.c, a, "dcm", vec![b.clone()])?;
        if let Some(entries) = immutable_entries(self.c, &matrix, 3, 3)? {
            return Ok((entries, true));
        }
        let entries = super::kinematics::NativeKin { c: self.c }.dense_entries(&matrix, 3, 3)?;
        entries
            .map(|entries| (entries, false))
            .ok_or(FrameError::Fallback)
    }
    fn is_zero(&mut self, expression: &Expr) -> std::result::Result<bool, FrameError> {
        Ok(match expression.node() {
            Node::Number(Number::Integer(integer)) => integer.is_zero(),
            Node::Opaque(..) => {
                let zero = Value::Expr(self.c.core.integer(0));
                self.c.truthy(&self.c.host.rich_compare(
                    "==",
                    &Value::Expr(expression.clone()),
                    &zero,
                )?)?
            }
            _ => {
                let zero = self.c.core.integer(0);
                *expression == zero || bela_polytools::pure_eq(expression, &zero)
            }
        })
    }
}

pub fn settle<T>(result: std::result::Result<Option<T>, FrameError>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(value),
        Err(FrameError::Fallback) => Ok(None),
        Err(FrameError::Native(error)) => Err(error),
    }
}

pub fn from_args(c: &Ctx<'_>, args: Value) -> Result<Value> {
    let class = class(c, &crate::ops::physics_vector_owner108::CLASS)?;
    let new = attr::get(c, &class, "__new__")?;
    let object = base::construct(c, &new, vec![class], vec![])?;
    attr::set(c, &object, "args", args)?;
    Ok(object)
}

pub fn engine_terms(terms: &[Term]) -> Vec<bela_physics::vector::Term<Value>> {
    terms
        .iter()
        .map(|term| bela_physics::vector::Term {
            col: term.col.clone(),
            frame: term.frame.clone(),
        })
        .collect()
}

pub fn build(c: &Ctx<'_>, terms: Vec<Term>) -> Result<Value> {
    let merged = settle(
        c.core
            .pv_build(&mut Frames { c }, engine_terms(&terms))
            .map(Some),
    )?
    .expect("building never falls back");
    let mut args = Vec::with_capacity(merged.len());
    for (term, fresh) in merged {
        let original = if fresh {
            None
        } else {
            terms
                .iter()
                .find(|old| same(c, &old.frame, &term.frame))
                .and_then(|old| old.original.clone())
        };
        let matrix = match original {
            Some(matrix) => matrix,
            None => Value::Expr(matrix_node::new(c.core, 3, 1, term.col)?),
        };
        args.push(Value::Tuple(vec![matrix, term.frame]));
    }
    from_args(c, Value::Shared(crate::object::list::new(args).object()))
}

pub fn add(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Option<Value>> {
    let (Some(mut left), Some(right)) = (terms(c, left)?, terms(c, right)?) else {
        return Ok(None);
    };
    left.extend(right);
    build(c, left).map(Some)
}

fn engine_mul(c: &Ctx<'_>, scalar: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        return Ok(matches!(scalar, Value::Expr(_)));
    }
    let module = "sympy_bela.physics.vector.vector.native";
    let name = "scalar_mul_descriptor";
    let Some(base) = c.host.expression_root_class() else {
        return Ok(false);
    };
    let saved = if crate::object::defaults::is_captured(module, name) {
        crate::object::defaults::captured(module, name)
    } else {
        let descriptor = attr::get(c, &base, "__mul__")?;
        crate::object::defaults::capture(module, name, descriptor)
    };
    if c.host.native_expression(scalar)?.is_none() {
        return Ok(false);
    }
    let actual = c.host.class_of(scalar)?;
    let member = attr::get(c, &actual, "__mul__")?;
    Ok(c.host.same_object(&member, &saved))
}

pub fn mul(c: &Ctx<'_>, vector: &Value, scalar: &Value) -> Result<Option<Value>> {
    if !engine_mul(c, scalar)? {
        return Ok(None);
    }
    let Some(terms) = terms(c, vector)? else {
        return Ok(None);
    };
    let scalar = c.convert(scalar)?;
    let mut out = Vec::with_capacity(terms.len());
    for term in terms {
        let Some(col) = c.core.pv_scale_column(&scalar, term.col)? else {
            return Ok(None);
        };
        out.push(Term {
            col,
            frame: term.frame,
            original: None,
        });
    }
    build(c, out).map(Some)
}

pub fn dot(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Option<Value>> {
    if c.host.constructor_postprocessors_active() {
        return Ok(None);
    }
    let (Some(left), Some(right)) = (terms(c, left)?, terms(c, right)?) else {
        return Ok(None);
    };
    let result = c.core.pv_dot(
        &mut Frames { c },
        &engine_terms(&left),
        &engine_terms(&right),
    );
    Ok(settle(result.map(Some))?.map(Value::Expr))
}

pub fn engine_ready(c: &Ctx<'_>, groups: &[&[Term]]) -> Result<bool> {
    if !bela_core::parameters::evaluate() || c.host.constructor_postprocessors_active() {
        return Ok(false);
    }
    let class = class(c, &crate::ops::physics_vector_owner108::CLASS)?;
    if c.truthy(&attr::get(c, &class, "simp")?)? {
        return Ok(false);
    }
    Ok(groups.iter().all(|terms| {
        terms.iter().all(|term| {
            term.col.iter().all(|expression| {
                !matches!(expression.node(), Node::Opaque(..))
                    && !bela_matrices::is_matrix(expression)
            })
        })
    }))
}

fn vector_of(c: &Ctx<'_>, terms: Vec<bela_physics::vector::Term<Value>>) -> Result<Value> {
    let mut args = Vec::with_capacity(terms.len());
    for term in terms {
        let matrix = Value::Expr(matrix_node::new(c.core, 3, 1, term.col)?);
        args.push(Value::Tuple(vec![matrix, term.frame]));
    }
    from_args(c, Value::Shared(crate::object::list::new(args).object()))
}

pub fn cross(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Option<Value>> {
    let (Some(left), Some(right)) = (terms(c, left)?, terms(c, right)?) else {
        return Ok(None);
    };
    if !engine_ready(c, &[&left, &right])? {
        return Ok(None);
    }
    let result = c.core.pv_cross(
        &mut Frames { c },
        &engine_terms(&left),
        &engine_terms(&right),
    );
    settle(result)?.map(|terms| vector_of(c, terms)).transpose()
}

pub fn plain_frame(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let actual = c.host.class_of(value)?;
    Ok(c.host
        .same_object(&actual, &class(c, &super::frame::CLASS)?))
}
pub fn to_matrix(c: &Ctx<'_>, vector: &Value, frame: &Value) -> Result<Option<Value>> {
    let Some(terms) = terms(c, vector)? else {
        return Ok(None);
    };
    if !plain_frame(c, frame)? || !engine_ready(c, &[&terms])? {
        return Ok(None);
    }
    let result = c
        .core
        .pv_to_matrix(&mut Frames { c }, &engine_terms(&terms), frame);
    Ok(settle(result.map(Some))?.map(Value::Expr))
}
pub fn express(c: &Ctx<'_>, vector: &Value, frame: &Value) -> Result<Option<Value>> {
    let Some(terms) = terms(c, vector)? else {
        return Ok(None);
    };
    if !plain_frame(c, frame)? || !engine_ready(c, &[&terms])? {
        return Ok(None);
    }
    let result = c
        .core
        .pv_express(&mut Frames { c }, &engine_terms(&terms), frame);
    settle(result)?.map(|terms| vector_of(c, terms)).transpose()
}
