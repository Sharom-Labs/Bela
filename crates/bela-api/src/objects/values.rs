//! Owned API values. Stateful wrappers are distinct from immutable expression DAGs.
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};
use std::sync::{Arc, Mutex, MutexGuard};
use bela_geometry::GVal;
use bela_geometry::GeomClass;

#[derive(Clone, Debug)]
pub enum Value {
    None,
    NotImplemented,
    Callable(Arc<CallableValue>),
    Bool(bool),
    Int(i64),
    BigInt(num_bigint::BigInt),
    /// A builtin Python float, distinct from a symbolic Float expression.
    Float(f64),
    /// A builtin Python complex, retaining both IEEE-754 components.
    Complex(num_complex::Complex64),
    Str(String),
    Slice(Box<[Value; 3]>),
    Expr(Expr),
    List(Vec<Value>),
    Tuple(Vec<Value>),
    /// Symbolic Tuple with non-expression children (e.g. a retained raw list).
    SymbolicTuple(Vec<Value>),
    Dict(Vec<(Value, Value)>),
    /// Snapshot of a defaultdict whose default factory is the builtin int.
    DefaultIntDict(Vec<(Value, Value)>),
    Set(Vec<Value>),
    FrozenSet(Vec<Value>),
    Matrix(Arc<MatrixValue>),
    Array(Arc<ArrayValue>),
    Iterator(Arc<IteratorValue>),
    Object(Arc<Object>),
    KnowledgeBase(Arc<KnowledgeBaseValue>),
}

/// Native propositional knowledge-base identity, independent of expression DAGs.
#[derive(Debug)]
pub struct KnowledgeBaseValue {
    pub(in crate::objects) owner: Expr,
    pub(in crate::objects) propositional: bool,
    pub(in crate::objects) clauses: Mutex<Vec<Option<Expr>>>,
}
impl KnowledgeBaseValue {
    pub(in crate::objects) fn lock(&self) -> Result<MutexGuard<'_, Vec<Option<Expr>>>> {
        self.clauses
            .lock()
            .map_err(|_| Error::Runtime("native knowledge-base state is poisoned".into()))
    }
}

/// A host callback. Implementations must support reentrant and concurrent calls.
/// Mathematical algorithms remain in engine kernels, not callback adapters.
pub trait NativeCallable: std::fmt::Debug + Send + Sync {
    fn invoke(
        &self,
        c: &crate::Context,
        args: &[Value],
        keywords: &[(String, Value)],
    ) -> Result<Value>;
}
#[derive(Debug)]
pub struct CallableValue {
    pub(in crate::objects) owner: Expr,
    pub(in crate::objects) function: Arc<dyn NativeCallable>,
}

/// Stateful native iterator. Retained handles share the cursor and source lifetime.
#[derive(Debug)]
pub struct IteratorValue {
    pub(in crate::objects) state: Mutex<IteratorState>,
    pub(in crate::objects) name: &'static str,
    pub(in crate::objects) owner: Expr,
}
#[derive(Clone, Debug)]
pub(in crate::objects) struct IteratorState {
    pub source: Value,
    pub index: usize,
    pub done: bool,
    pub started: bool,
    pub array: Option<bela_tensor::array::Array>,
    pub matrix_entries: Option<(crate::matrix_data::StoredIterator, bool)>,
    pub sat_models: Option<Arc<Mutex<crate::inference_sat::Models>>>,
    pub number_stream: Option<Arc<Mutex<crate::objects::number_theory::NumberStream>>>,
}
impl IteratorState {
    pub(in crate::objects) fn new(
        source: Value,
        array: Option<bela_tensor::array::Array>,
    ) -> Self {
        Self {
            source,
            index: 0,
            done: false,
            started: false,
            array,
            matrix_entries: None,
            sat_models: None,
            number_stream: None,
        }
    }
}
impl IteratorValue {
    pub(in crate::objects) fn lock(&self) -> Result<MutexGuard<'_, IteratorState>> {
        self.state
            .lock()
            .map_err(|_| Error::Unsupported("native iterator state is poisoned".into()))
    }
}

/// Mutable explicit array instance. Immutable arrays remain expression snapshots.
#[derive(Debug)]
pub struct ArrayValue {
    pub(in crate::objects) state: Mutex<ArrayState>,
}
#[derive(Clone, Debug)]
pub(in crate::objects) struct ArrayState {
    pub array: bela_tensor::array::Array,
    pub valueless: bool,
    pub raw: Option<Vec<Value>>,
    pub raw_sparse: std::collections::BTreeMap<usize, Value>,
    pub shape_value: Option<Value>,
}
impl ArrayValue {
    pub(in crate::objects) fn lock(&self) -> Result<MutexGuard<'_, ArrayState>> {
        self.state
            .lock()
            .map_err(|_| Error::Unsupported("native array state is poisoned".into()))
    }
    pub fn snapshot(&self) -> Result<bela_tensor::array::Array> {
        Ok(self.lock()?.array.clone())
    }
    pub(in crate::objects) fn parts(&self) -> Result<ArrayState> {
        Ok(self.lock()?.clone())
    }
}

/// Native explicit matrix instance; clones share identity, copies do not.
#[derive(Debug)]
pub struct MatrixValue {
    pub(in crate::objects) state: Mutex<MatrixState>,
    pub(in crate::objects) mutable: bool,
    pub(in crate::objects) sparse: bool,
    pub(in crate::objects) owner: Option<Expr>,
}
#[derive(Debug)]
pub(in crate::objects) struct MatrixState {
    pub storage: crate::matrix_data::MatrixStorage,
    pub dimensions: Option<[Value; 2]>,
}
impl std::ops::Deref for MatrixState {
    type Target = crate::matrix_data::MatrixStorage;
    fn deref(&self) -> &Self::Target {
        &self.storage
    }
}
impl std::ops::DerefMut for MatrixState {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.storage
    }
}
impl MatrixValue {
    pub(in crate::objects) fn lock(&self) -> Result<MutexGuard<'_, MatrixState>> {
        self.state
            .lock()
            .map_err(|_| Error::Unsupported("native matrix state is poisoned".into()))
    }
    pub fn snapshot(&self) -> Result<Matrix> {
        Ok(self.lock()?.matrix.clone())
    }
    pub(in crate::objects) fn parts(
        &self,
    ) -> Result<(Matrix, Option<[Value; 2]>, crate::matrix_data::EntryLayout)> {
        let state = self.lock()?;
        Ok((
            state.matrix.clone(),
            state.dimensions.clone(),
            state.layout.clone(),
        ))
    }
}

/// Shared mutable instance state, not a mutation of the interned expression DAG.
#[derive(Debug)]
pub struct Object {
    state: Mutex<Expr>,
}
impl Object {
    pub(in crate::objects) fn new(expr: Expr) -> Self {
        Self {
            state: Mutex::new(expr),
        }
    }
    pub(in crate::objects) fn lock(&self) -> Result<MutexGuard<'_, Expr>> {
        self.state
            .lock()
            .map_err(|_| Error::Unsupported("native object state is poisoned".into()))
    }
    pub fn snapshot(&self) -> Result<Expr> {
        Ok(self.lock()?.clone())
    }
}
impl Value {
    pub fn integer(value: num_bigint::BigInt) -> Self {
        use num_traits::ToPrimitive;
        value
            .to_i64()
            .map_or_else(|| Self::BigInt(value), Self::Int)
    }
    pub fn array(array: bela_tensor::array::Array) -> Self {
        Self::array_state(ArrayState {
            array,
            valueless: false,
            raw_sparse: Default::default(),
            raw: None,
            shape_value: None,
        })
    }
    pub(in crate::objects) fn array_state(state: ArrayState) -> Self {
        Self::Array(Arc::new(ArrayValue {
            state: Mutex::new(state),
        }))
    }
    pub(in crate::objects) fn iterator(
        source: Value,
        name: &'static str,
        owner: Expr,
        array: Option<bela_tensor::array::Array>,
    ) -> Self {
        Self::Iterator(Arc::new(IteratorValue {
            state: Mutex::new(IteratorState::new(source, array)),
            name,
            owner,
        }))
    }
    pub fn matrix(matrix: Matrix) -> Self {
        Self::matrix_kind(matrix, true)
    }
    pub(in crate::objects) fn matrix_kind(matrix: Matrix, mutable: bool) -> Self {
        Self::matrix_dimensions(matrix, mutable, None)
    }
    pub(in crate::objects) fn matrix_dimensions(
        matrix: Matrix,
        mutable: bool,
        dimensions: Option<[Value; 2]>,
    ) -> Self {
        let layout = crate::matrix_data::EntryLayout::new(&matrix);
        Self::matrix_layout(matrix, mutable, dimensions, layout)
    }
    pub(in crate::objects) fn matrix_layout(
        matrix: Matrix,
        mutable: bool,
        dimensions: Option<[Value; 2]>,
        layout: crate::matrix_data::EntryLayout,
    ) -> Self {
        Self::matrix_layout_class(matrix, mutable, dimensions, layout, false)
    }
    pub(in crate::objects) fn matrix_layout_class(
        matrix: Matrix,
        mutable: bool,
        dimensions: Option<[Value; 2]>,
        layout: crate::matrix_data::EntryLayout,
        sparse: bool,
    ) -> Self {
        Self::matrix_storage_class(
            crate::matrix_data::MatrixStorage::with_layout(matrix, layout, mutable),
            mutable,
            dimensions,
            sparse,
        )
    }
    pub(in crate::objects) fn matrix_storage(
        storage: crate::matrix_data::MatrixStorage,
        mutable: bool,
        dimensions: Option<[Value; 2]>,
    ) -> Self {
        Self::matrix_storage_class(storage, mutable, dimensions, false)
    }
    pub(in crate::objects) fn matrix_storage_class(
        storage: crate::matrix_data::MatrixStorage,
        mutable: bool,
        dimensions: Option<[Value; 2]>,
        sparse: bool,
    ) -> Self {
        Self::Matrix(Arc::new(MatrixValue {
            state: Mutex::new(MatrixState {
                storage,
                dimensions,
            }),
            mutable,
            sparse,
            owner: None,
        }))
    }
    pub(in crate::objects) fn matrix_class(matrix: Matrix, mutable: bool, sparse: bool) -> Self {
        let Self::Matrix(mut value) = Self::matrix_kind(matrix, mutable) else {
            unreachable!()
        };
        Arc::get_mut(&mut value).expect("fresh matrix value").sparse = sparse;
        Self::Matrix(value)
    }
    pub fn callable(c: &crate::Context, function: impl NativeCallable + 'static) -> Self {
        Self::Callable(Arc::new(CallableValue {
            owner: c.zero(),
            function: Arc::new(function),
        }))
    }
    pub fn type_name(&self) -> Result<String> {
        Ok(match self {
            Self::None => "NoneType",
            Self::NotImplemented => "NotImplementedType",
            Self::Callable(_) => "function",
            Self::KnowledgeBase(kb) => {
                if kb.propositional {
                    "PropKB"
                } else {
                    "KB"
                }
            }
            Self::Bool(_) => "bool",
            Self::Int(_) | Self::BigInt(_) => "int",
            Self::Float(_) => "float",
            Self::Complex(_) => "complex",
            Self::Str(_) => "str",
            Self::Slice(_) => "slice",
            Self::List(_) => "list",
            Self::Tuple(_) => "tuple",
            Self::SymbolicTuple(_) => "Tuple",
            Self::Dict(_) => "dict",
            Self::DefaultIntDict(_) => "defaultdict",
            Self::Set(_) => "set",
            Self::FrozenSet(_) => "frozenset",
            Self::Iterator(iterator) => iterator.name,
            Self::Array(a) => {
                if matches!(
                    a.snapshot()?.storage,
                    bela_tensor::array::Storage::Sparse(_)
                ) {
                    "MutableSparseNDimArray"
                } else {
                    "MutableDenseNDimArray"
                }
            }
            Self::Matrix(m) => match (m.mutable, m.sparse) {
                (true, true) => "MutableSparseMatrix",
                (false, true) => "ImmutableSparseMatrix",
                (true, false) => "MutableDenseMatrix",
                (false, false) => "ImmutableDenseMatrix",
            },
            Self::Expr(e) => return Ok(crate::order::class_name(e).into()),
            Self::Object(o) => return Ok(crate::order::class_name(&o.snapshot()?).into()),
        }
        .into())
    }
    pub fn expression(expr: Expr) -> Self {
        if matches!(
            bela_matrices::expressions::class(&expr),
            Some(
                bela_matrices::expressions::MatClass::ImmutableDenseMatrix
                    | bela_matrices::expressions::MatClass::ImmutableSparseMatrix
            )
        ) && let Ok(matrix) = bela_core::matrix_node::to_matrix(&expr)
        {
            let sparse = bela_matrices::expressions::class(&expr)
                == Some(bela_matrices::expressions::MatClass::ImmutableSparseMatrix);
            let Self::Matrix(mut value) = Self::matrix_class(matrix, false, sparse) else {
                unreachable!()
            };
            Arc::get_mut(&mut value)
                .expect("fresh matrix expression value")
                .owner = Some(expr);
            return Self::Matrix(value);
        }
        if bela_geometry::class(&expr) == Some(GeomClass::RegularPolygon) {
            Self::Object(Arc::new(Object::new(expr)))
        } else {
            Self::Expr(expr)
        }
    }
    pub fn list(values: Vec<Expr>) -> Self {
        Self::List(values.into_iter().map(Self::expression).collect())
    }
    pub fn tuple(values: Vec<Expr>) -> Self {
        Self::Tuple(values.into_iter().map(Self::expression).collect())
    }
    pub(in crate::objects) fn frozen(&self) -> Result<Self> {
        Ok(match self {
            Self::Object(o) => Self::Expr(o.snapshot()?),
            Self::Slice(bounds) => Self::Slice(Box::new([
                bounds[0].frozen()?,
                bounds[1].frozen()?,
                bounds[2].frozen()?,
            ])),
            // Containers retain an iterator object, not a cursor snapshot.
            // In particular, startup, exhaustion and close must share state.
            Self::Iterator(_) => self.clone(),
            Self::Array(a) => {
                let mut state = a.parts()?;
                state.raw = state
                    .raw
                    .as_ref()
                    .map(|values| values.iter().map(Value::frozen).collect::<Result<Vec<_>>>())
                    .transpose()?;
                state.raw_sparse = state
                    .raw_sparse
                    .iter()
                    .map(|(&i, v)| Ok((i, v.frozen()?)))
                    .collect::<Result<_>>()?;
                state.shape_value = state.shape_value.as_ref().map(Value::frozen).transpose()?;
                Self::array_state(state)
            }
            Self::Matrix(m) => {
                let state = m.lock()?;
                let Self::Matrix(mut value) = Self::matrix_storage(
                    state.storage.copied(),
                    m.mutable,
                    state.dimensions.clone(),
                ) else {
                    unreachable!()
                };
                let state = Arc::get_mut(&mut value).expect("fresh frozen matrix");
                state.sparse = m.sparse;
                state.owner = m.owner.clone();
                Self::Matrix(value)
            }
            Self::List(v) => Self::List(v.iter().map(Self::frozen).collect::<Result<_>>()?),
            Self::Tuple(v) => Self::Tuple(v.iter().map(Self::frozen).collect::<Result<_>>()?),
            Self::SymbolicTuple(v) => {
                Self::SymbolicTuple(v.iter().map(Self::frozen).collect::<Result<_>>()?)
            }
            Self::Set(v) => Self::Set(v.iter().map(Self::frozen).collect::<Result<_>>()?),
            Self::FrozenSet(v) => {
                Self::FrozenSet(v.iter().map(Self::frozen).collect::<Result<_>>()?)
            }
            Self::DefaultIntDict(v) => Self::DefaultIntDict(
                v.iter()
                    .map(|(k, v)| Ok((k.frozen()?, v.frozen()?)))
                    .collect::<Result<_>>()?,
            ),
            Self::Dict(v) => Self::Dict(
                v.iter()
                    .map(|(k, v)| Ok((k.frozen()?, v.frozen()?)))
                    .collect::<Result<_>>()?,
            ),
            other => other.clone(),
        })
    }
    pub(in crate::objects) fn native(&self, c: &crate::Context) -> Result<GVal> {
        Ok(match self {
            Self::KnowledgeBase(_) => {
                return Err(Error::Unsupported(
                    "knowledge bases have no immutable expression projection".into(),
                ));
            }
            Self::Callable(_) => {
                return Err(Error::Unsupported(
                    "callbacks have no immutable expression projection".into(),
                ));
            }
            Self::Iterator(_) => {
                return Err(Error::Unsupported(
                    "iterators have no immutable expression projection".into(),
                ));
            }
            Self::Slice(_) => {
                return Err(Error::Unsupported(
                    "slice values have no expression projection".into(),
                ));
            }
            Self::NotImplemented => {
                return Err(Error::Unsupported(
                    "NotImplemented has no expression projection".into(),
                ));
            }
            Self::None => GVal::None,
            Self::Bool(b) => GVal::Bool(*b),
            Self::Int(n) => GVal::Int(*n),
            Self::Float(n) => GVal::Expr(c.float(*n)),
            Self::Complex(n) => GVal::Expr(crate::objects::builtin_complex::expression(c, *n)?),
            Self::BigInt(n) => GVal::Expr(c.integer(crate::Integer::from_big(n.clone()))),
            Self::Str(s) => GVal::Str(s.clone()),
            Self::Expr(e) => GVal::Expr(e.clone()),
            Self::Object(o) => GVal::Expr(o.snapshot()?),
            Self::Array(a) => {
                let state = a.parts()?;
                if state.valueless {
                    return Err(Error::Unsupported(
                        "valueless arrays have no immutable projection".into(),
                    ));
                }
                if state
                    .raw
                    .iter()
                    .flatten()
                    .chain(state.raw_sparse.values())
                    .any(|v| matches!(v, Value::None))
                {
                    return Err(Error::Unsupported(
                        "nullable array cells have no immutable projection".into(),
                    ));
                }
                GVal::Expr(bela_tensor::array::expr::pack_stored(c, state.array)?)
            }
            Self::Matrix(m) if m.sparse => GVal::Expr(bela_core::matrix_node::from_matrix_sparse(
                c,
                &m.snapshot()?,
            )),
            Self::Matrix(m) => GVal::Matrix(m.snapshot()?),
            Self::List(v) => GVal::List(v.iter().map(|v| v.native(c)).collect::<Result<_>>()?),
            Self::Tuple(v) | Self::SymbolicTuple(v) => {
                GVal::Tuple(v.iter().map(|v| v.native(c)).collect::<Result<_>>()?)
            }
            Self::Set(v) | Self::FrozenSet(v) => {
                GVal::Set(v.iter().map(|v| v.native(c)).collect::<Result<_>>()?)
            }
            Self::Dict(v) | Self::DefaultIntDict(v) => GVal::Dict(
                v.iter()
                    .map(|(k, v)| Ok((k.native(c)?, v.native(c)?)))
                    .collect::<Result<_>>()?,
            ),
        })
    }
}
impl From<GVal> for Value {
    fn from(value: GVal) -> Self {
        match value {
            GVal::None => Self::None,
            GVal::Bool(b) => Self::Bool(b),
            GVal::Int(n) => Self::Int(n),
            GVal::Str(s) => Self::Str(s),
            GVal::Expr(e) => Self::expression(e),
            GVal::Matrix(m) => Self::matrix(m),
            GVal::List(v) => Self::List(v.into_iter().map(Self::from).collect()),
            GVal::Tuple(v) => Self::Tuple(v.into_iter().map(Self::from).collect()),
            GVal::Set(v) => Self::Set(v.into_iter().map(Self::from).collect()),
            GVal::Dict(v) => Self::Dict(
                v.into_iter()
                    .map(|(k, v)| (Self::from(k), Self::from(v)))
                    .collect(),
            ),
        }
    }
}
