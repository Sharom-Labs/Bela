//! Evaluation context for shared kernels.
//!
//! A [`Ctx`] combines the engine [`Context`], per-thread [`Params`] and the
//! adapter's [`Host`]. The complete host contract lives in `context/host.rs`;
//! native conversion and value protocols live alongside it. Re-exports retain
//! the existing `context::` API for adapters and kernels.

use crate::error::{NativeError, Result};
use crate::value::Value;
use bela_core::{Context, Error, Expr, Number};

pub mod conversion;
pub mod hashing;
pub mod host;
pub mod options;
pub mod predicate;
pub mod protocols;
// prep-n3: generic iterable/scalar readers shared with the kernel owner.
pub mod readers;

pub use conversion::{native_convert, native_float, native_sympify, native_truthy};
pub use host::native_node_class;
pub use host::{Host, IMAGESET_NARGS_MESSAGE, IndexRng, Items, NativeHost, ParamSpec};
pub use options::{Params, SympifyOptions};
pub use predicate::call_predicate;
pub use protocols::{native_compare, native_eq, native_items};

/// The context a kernel runs in.
pub struct Ctx<'a> {
    pub core: &'a Context,
    pub host: &'a dyn Host,
    // Projection ownership is call-scoped. The persistent registry keeps only
    // weak edges; publication needs these source leases until the call ends.
    source_leases: std::sync::Mutex<Vec<crate::shared::SharedObject>>,
}

impl<'a> Ctx<'a> {
    /// `f` with the engine's factorizations reading and filling the
    /// host's `factor_cache` ([`Host::factor_hooks`]).
    pub fn with_factor_cache<T>(&self, f: impl FnOnce() -> T) -> T {
        match self.host.factor_hooks() {
            Some(h) => crate::owned_scope::run(h, f),
            None => f(),
        }
    }

    pub fn new(core: &'a Context, host: &'a dyn Host) -> Self {
        Ctx {
            core,
            host,
            source_leases: std::sync::Mutex::new(Vec::new()),
        }
    }

    pub fn retain_source(&self, source: crate::shared::SharedObject) {
        self.source_leases
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(source);
    }

    pub fn params(&self) -> Params {
        Params::current()
    }

    /// `f(*args)`: a class value of a built-in function (C's
    /// `bela_val_class("sin")`) applied natively, anything else called by
    /// the host.
    pub fn call_value(&self, f: &Value, args: Vec<Value>) -> Result<Value> {
        if let Value::ClassIdentity(class) = f {
            return crate::class_identity::Identity::construct(class, self, &args, &[]);
        }
        if let Value::Function(function) = f {
            let xs = args
                .iter()
                .map(|v| self.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(function.apply(self.core, &xs)?));
        }
        if let Value::Class(name) = f
            && let Some(func) = bela_core::Func::from_name(name)
        {
            let xs = args
                .iter()
                .map(|v| self.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(self.core.func(func, &xs)?));
        }
        // `Add(*args)`, `Mul(*args)`, `Pow(b, e)` of the class values.
        if let Value::Class(name) = f
            && matches!(&**name, "Add" | "Mul")
        {
            let xs = args
                .iter()
                .map(|v| self.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(if &**name == "Add" {
                self.core.add(xs)?
            } else {
                self.core.mul(xs)?
            }));
        }
        if let Value::Class(name) = f
            && &**name == "Pow"
            && args.len() == 2
        {
            let (b, e) = (self.sympify_expr(&args[0])?, self.sympify_expr(&args[1])?);
            return Ok(Value::Expr(self.core.pow(&b, &e)?));
        }
        // Host code runs under SymPy's construction rules (see
        // `bela_core::build::memo::profile`), as do the conversions here.
        let _profile = bela_core::build::memo::profile::sympy();
        self.host.call(f, args)
    }

    /// SymPy's `sympify(v)`, as an expression (a non-`Basic` result is
    /// converted strictly, failing as SymPy's later use of it would).
    pub fn sympify_expr(&self, v: &Value) -> Result<Expr> {
        if let Value::Expr(e) = v {
            return Ok(self.core.import(e)?);
        }
        let converted = {
            let _profile = bela_core::build::memo::profile::sympy();
            self.host.sympify(self.core, v)?
        };
        match converted {
            Value::Expr(e) => Ok(self.core.import(&e)?),
            other => self.convert(&other),
        }
    }

    /// `v`, or its conversion if it is an expression object of another
    /// package (SymPy's, marked by `__sympy__`), for the functions that ask
    /// an object for a method, or hand it back, before converting it.
    pub fn own_expression(&self, v: Value) -> Result<Value> {
        if matches!(v, Value::Foreign(_))
            && let Some(marked) = self.host.optional_attribute(&v, "__sympy__")?
            && self.truthy(&marked)?
        {
            return self.sympify(&v);
        }
        Ok(v)
    }

    /// SymPy's `sympify(v)`, keeping a non-`Basic` result.
    pub fn sympify(&self, v: &Value) -> Result<Value> {
        if let Value::Expr(_) = v {
            return Ok(v.clone());
        }
        let _profile = bela_core::build::memo::profile::sympy();
        self.host.sympify(self.core, v)
    }

    pub fn convert(&self, v: &Value) -> Result<Expr> {
        if let Value::Expr(e) = v {
            return Ok(self.core.import(e)?);
        }
        let _profile = bela_core::build::memo::profile::sympy();
        if let Value::Payload(payload) = v {
            let spec = payload.descriptor().spec();
            (spec.context)(payload, self.core)?;
            let expression = (spec.protocols.to_expr)(payload, self)?
                .ok_or_else(|| Error::SympifyType((spec.protocols.type_name)(payload)))?;
            return Ok(self.core.import(&expression)?);
        }
        let expression = self.host.convert(self.core, v)?;
        Ok(self.core.import(&expression)?)
    }

    pub fn truthy(&self, v: &Value) -> Result<bool> {
        match v {
            Value::Bool(b) => Ok(*b),
            Value::None => Ok(false),
            Value::Payload(payload) => {
                let spec = payload.descriptor().spec();
                (spec.context)(payload, self.core)?;
                spec.protocols
                    .truth
                    .map_or(Ok(true), |truth| truth(payload, self))
            }
            // Python's `bool()` of the builtin kinds, without a host
            // object (a list value is an exact `list`).
            Value::Int(i) => Ok(!i.is_zero()),
            Value::Float(x) => Ok(*x != 0.0),
            Value::Str(s) => Ok(!s.is_empty()),
            Value::List(xs) | Value::Tuple(xs) => Ok(!xs.is_empty()),
            _ => self.host.truthy(v),
        }
    }

    /// `operator.index(v)` as a machine integer; `name` is the parameter.
    #[inline(always)]
    pub fn index(&self, v: &Value, name: &str) -> Result<i64> {
        match v {
            Value::Int(i) => i.to_i64().ok_or_else(|| {
                NativeError::Core(Error::Overflow(
                    "Python int too large to convert to C long".into(),
                ))
            }),
            Value::Bool(b) => Ok(i64::from(*b)),
            Value::Expr(e) => match e.as_number() {
                Some(Number::Integer(i)) => i.to_i64().ok_or_else(|| {
                    NativeError::Core(Error::Overflow(
                        "Python int too large to convert to C long".into(),
                    ))
                }),
                _ => Err(self.not_an_integer(v, name)),
            },
            // A retained runtime integer (a Python int read from a runtime
            // attribute) indexes through the runtime's `__index__`.
            Value::Foreign(_) if self.host.supports_index(v)? => {
                self.host.index_integer(v)?.to_i64().ok_or_else(|| {
                    NativeError::Core(Error::Overflow(
                        "Python int too large to convert to C long".into(),
                    ))
                })
            }
            _ => Err(self.not_an_integer(v, name)),
        }
    }

    /// `operator.index(v)` as an integer of any size (Python's ints have
    /// no machine range); `name` is the parameter.
    pub fn index_big(&self, v: &Value, name: &str) -> Result<num_bigint::BigInt> {
        match v {
            Value::Int(i) => Ok(i.to_big()),
            Value::Bool(b) => Ok(num_bigint::BigInt::from(u8::from(*b))),
            Value::Expr(e) => match e.as_number() {
                Some(Number::Integer(i)) => Ok(i.to_big()),
                _ => Err(self.not_an_integer(v, name)),
            },
            Value::Foreign(_) if self.host.supports_index(v)? => {
                Ok(self.host.index_integer(v)?.to_big())
            }
            _ => Err(self.not_an_integer(v, name)),
        }
    }

    /// [`Host::items`].
    pub fn items(&self, v: &Value) -> Result<Option<Items>> {
        // Engine-owned builtin containers have the same collection category
        // as their raw-value counterparts. Read live state, never a stale
        // snapshot; subclasses still go through their own host protocols.
        if let Some(state) = crate::object::list::of(v) {
            return Ok(Some(Items::Sequence(crate::object::list::items(&state)?)));
        }
        if let Some(state) = crate::object::dict::of(v) {
            return Ok(Some(Items::Mapping(crate::object::dict::items(
                self, &state,
            )?)));
        }
        if let Some(state) = crate::object::set::of(v) {
            return Ok(Some(Items::Set(crate::object::set::items(self, &state)?)));
        }
        match v {
            Value::List(xs) | Value::Tuple(xs) => Ok(Some(Items::Sequence(xs.clone()))),
            Value::Dict(kv) => Ok(Some(Items::Mapping(kv.clone()))),
            _ => self.host.items(v),
        }
    }

    /// The text of a string value (a host `str`, subclasses included), or
    /// None.
    pub fn string_value(&self, v: &Value) -> Option<String> {
        match v {
            Value::Str(s) => Some(s.to_string()),
            Value::Foreign(_) => self.host.str_arg(v),
            _ => None,
        }
    }

    /// [`Host::basic`].
    pub fn basic(&self, v: &Value) -> Result<Expr> {
        match v {
            Value::Expr(e) => Ok(e.clone()),
            Value::Int(i) => Ok(self.core.integer(i.clone())),
            _ => self.host.basic(self.core, v),
        }
    }

    /// SymPy's `_sympify(v)`: the strict conversion, with its
    /// `SympifyError` for anything else.
    pub fn strict_sympify(&self, v: &Value) -> Result<Expr> {
        match v {
            Value::Expr(_) | Value::Int(_) => self.basic(v),
            v => {
                let opts = SympifyOptions {
                    strict: true,
                    ..Default::default()
                };
                self.basic(&self.host.sympify_with(self.core, v, &opts)?)
            }
        }
    }

    /// A `str` argument (PyO3's extraction of `&str`).
    pub fn string(&self, v: &Value, _name: &str) -> Result<String> {
        match v {
            Value::Str(s) => Ok(s.to_string()),
            other => self.host.str_arg(other).ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "'{}' object is not an instance of 'str'",
                    self.host.type_name(other)
                )))
            }),
        }
    }

    /// Run a long engine computation with the host's lock released, ended
    /// when the user stops it (Ctrl-C).
    pub fn detached<T: Send, E: From<Error> + Send>(
        &self,
        f: impl FnOnce() -> std::result::Result<T, E> + Send,
    ) -> std::result::Result<T, E> {
        self.detached_value(f)?
    }

    /// [`Self::detached`] for a computation with any value; the error is the
    /// user's stop.
    pub fn detached_value<T: Send>(
        &self,
        f: impl FnOnce() -> T + Send,
    ) -> std::result::Result<T, Error> {
        let mut f = Some(f);
        let mut out = None;
        self.host
            .detach(&mut || out = f.take().map(bela_core::interrupt::stoppable));
        out.expect("detach runs its closure")
    }

    fn not_an_integer(&self, v: &Value, name: &str) -> NativeError {
        NativeError::Core(Error::Type(format!(
            "argument '{name}': '{}' object cannot be interpreted as an integer",
            self.host.type_name(v)
        )))
    }
}

#[cfg(test)]
#[path = "context/collection_tests.rs"]
mod collection_tests;

// prep-N12/N15: generic expression argument transport, not solver policy.
pub mod expression_args;
// Existing native/caller numeric protocol selection; no owner backedge.
pub mod numeric_routing;

// prep-N15: shared iterable mechanics formerly nested in solvers.
pub mod iterable_items;

// prep-N15: old scalar primitives shared with untouched N6 range callers.
pub mod legacy_scalar;
