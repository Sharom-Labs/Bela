//! One error type for every operation, and its SymPy exception class.
//!
//! [`NativeError`] wraps the engine's errors without loss: SymPy's exact
//! message stays in the payload, and a host exception raised in a
//! callback stays an [`Error::Foreign`] so the Python adapter re-raises
//! the original exception object. [`exception_class`] is the single table
//! from an error to SymPy's (or Python's) exception class name: the C
//! adapter reports it through `bela_last_error_type()`, the Python
//! adapter raises that class (a test checks the two agree).

use bela_core::Error;
use bela_core::matrix_data::MatrixError;

use crate::value::Value;

/// Translate an evalf failure, preserving a pending host exception first.
pub fn evalf_error(e: bela_core::EvalfError) -> NativeError {
    use bela_core::EvalfError;

    if let Some(e) = bela_core::take_pending_error() {
        return e.into();
    }
    match e {
        EvalfError::PrecisionExhausted(m) => Error::PrecisionExhausted(m),
        EvalfError::Value(m) => Error::InvalidArgument(m),
        EvalfError::Type(m) => Error::Type(m),
        EvalfError::Unsupported(m) => Error::NotImplemented(format!("not supported: {m}")),
        EvalfError::NotImplemented(m) => Error::NotImplemented(m),
    }
    .into()
}
/// An operation's error.
#[derive(Clone, Debug)]
pub enum NativeError {
    /// A recoverable allocation failure, without aborting the C process.
    Memory,
    /// Invalid LaTeX input, with the parser-specific exception class.
    LatexParsing(String),
    /// An engine error (SymPy's exception and message).
    Core(Error),
    /// An owner packet retaining opaque diagnostic state and deferred restore policy.
    Transport(std::sync::Arc<DeferredException>),
    /// Source text that does not parse (SymPy raises `SympifyError`).
    Parse(String),
    /// Bare CoercionFailed, with no fabricated empty-string argument.
    CoercionFailed,
    /// A key error retaining its actual argument type, not a stringified key.
    Key { key: Value, message: String },
    /// A failed sympification retaining its actual operand (including None).
    Sympify { value: Value, message: String },
    /// A source exception class raised with its own arguments (contract
    /// A6.6, G6): `raise ODEMatchError(msg)`,
    /// `raise InconsistentAssumptions(kb, k, v)`. `module`/`class` name the
    /// class as SymPy defines it; the arguments are retained (a runtime
    /// constructs the real class with them, so its `__str__` reads them
    /// live). `message` is `str(exc)` for a native caller.
    Raised {
        module: &'static str,
        class: &'static str,
        args: Vec<Value>,
        message: String,
    },
}

impl NativeError {
    /// `raise module.class(*args)`, its C message `BaseException.__str__`'s
    /// (the one argument's text, else the tuple's repr).
    pub fn raised(
        c: &crate::Ctx<'_>,
        module: &'static str,
        class: &'static str,
        args: Vec<Value>,
    ) -> NativeError {
        let message = match args.as_slice() {
            [] => String::new(),
            [Value::Str(s)] => s.to_string(),
            [one] => c.host.to_str(one).unwrap_or_default(),
            many => c
                .host
                .repr(&Value::Tuple(many.to_vec()))
                .unwrap_or_default(),
        };
        NativeError::Raised {
            module,
            class,
            args,
            message,
        }
    }
}

pub type Result<T> = std::result::Result<T, NativeError>;

impl From<Error> for NativeError {
    fn from(e: Error) -> Self {
        if let Error::Foreign(error) = &e
            && let Some(error) = error.payload().downcast_ref::<NativeError>()
        {
            return error.clone();
        }
        NativeError::Core(e)
    }
}

impl NativeError {
    /// Retain every native error payload through a typed core protocol hook.
    pub fn into_core(self) -> Error {
        match self {
            Self::Core(error) => error,
            error => Error::Foreign(bela_core::foreign::ForeignError::new(error)),
        }
    }
}

impl bela_core::foreign::ForeignException for NativeError {
    fn kind(&self) -> bela_core::foreign::ExceptionKind {
        use bela_core::foreign::ExceptionKind;
        match exception_class(self) {
            Some("TypeError") => ExceptionKind::Type,
            Some("ValueError") => ExceptionKind::Value,
            Some("ZeroDivisionError") => ExceptionKind::ZeroDivision,
            _ => ExceptionKind::Other,
        }
    }

    fn class_name(&self) -> Option<&str> {
        exception_class(self)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl From<MatrixError> for NativeError {
    fn from(e: MatrixError) -> Self {
        match e {
            MatrixError::Core(e) => NativeError::Core(e),
            e => transport(e),
        }
    }
}

/// A cold, explicitly selected owner conversion; TypeId validates its schema
/// inside the owner and never chooses a family or a mathematical operation.
pub struct OwnerErrorCodec {
    pub decode: fn(Box<dyn std::any::Any>) -> NativeError,
}
pub fn owner_error<T: 'static>(key: &'static str, error: T) -> NativeError {
    let codec =
        crate::registry::service::<OwnerErrorCodec>(key).expect("owner error codec installed");
    (codec.decode)(Box::new(error))
}

impl std::fmt::Display for NativeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NativeError::Core(e) => write!(f, "{e}"),
            NativeError::Transport(packet) => std::fmt::Display::fmt(&packet.packet, f),
            NativeError::CoercionFailed | NativeError::Memory => Ok(()),
            NativeError::Key { message, .. }
            | NativeError::Sympify { message, .. }
            | NativeError::Raised { message, .. } => f.write_str(message),
            NativeError::Parse(m) | NativeError::LatexParsing(m) => f.write_str(m),
        }
    }
}

/// SymPy's message of a matrix algorithm's error (`str(exc)`).

/// SymPy's (or Python's) exception class of an error, `None` where the
/// host cannot name it. Callback names borrow
/// their storage from the retained host exception.
pub fn exception_class(e: &NativeError) -> Option<&str> {
    match e {
        NativeError::Core(e) => core_class(e),
        NativeError::Transport(packet) => exception_class(&packet.packet),
        NativeError::CoercionFailed => Some("CoercionFailed"),
        NativeError::Memory => Some("MemoryError"),
        NativeError::LatexParsing(_) => Some("LaTeXParsingError"),
        NativeError::Parse(_) | NativeError::Sympify { .. } => Some("SympifyError"),
        NativeError::Key { .. } => Some("KeyError"),
        NativeError::Raised { class, .. } => Some(class),
    }
}

/// The message a C caller sees for an error (`bela_last_error`): SymPy's
/// `str(exc)` for the classes the table names, the engine's text
/// otherwise. A host callback's exception keeps the host's own text.
pub fn error_message(e: &NativeError) -> String {
    // prep-N13: retain pre-existing adapter-specific text, not just class text.
    if let NativeError::Core(error) = e
        && let Some(message) = crate::registry::extensions()
            .iter()
            .flat_map(|bundle| bundle.legacy_error_messages)
            .find_map(|format| format(error))
    {
        return message;
    }
    if let NativeError::Core(error) = e
        && let Some((_, message)) = owner_exception(error)
    {
        return message;
    }
    match e {
        NativeError::Transport(packet) => error_message(&packet.packet),
        NativeError::CoercionFailed | NativeError::Memory => String::new(),
        NativeError::Core(Error::Unsupported(m)) => m.clone(),
        // A polys error's message without its class, SymPy's
        // `InconsistentAssumptions` text without its marker prefix.
        NativeError::Core(e @ Error::NotImplemented(_))
            if matches!(
                core_class(e),
                Some("PrintMethodNotImplementedError" | "IntegralTransformError")
            ) =>
        {
            core_exception(e).map_or_else(|| e.to_string(), |(_, m)| m)
        }
        NativeError::Core(e @ (Error::Polynomial(_) | Error::InvalidArgument(_)))
            if matches!(e, Error::Polynomial(_))
                || matches!(
                    core_class(e),
                    Some(
                        "InconsistentAssumptions"
                            | "AssignmentError"
                            | "NonlinearError"
                            | "ODEOrderError"
                            | "ODENonlinearError"
                            | "UnboundedLPError"
                            | "InfeasibleLPError"
                            | "GeometryError"
                            | "Undecidable"
                    )
                ) =>
        {
            core_exception(e).map_or_else(|| e.to_string(), |(_, m)| m)
        }
        // Preserve the offending value/domain until the adapter picks the
        // running CPython's rendering, as for division errors below.
        NativeError::Core(Error::InvalidArgument(m)) => bela_core::cpython::value_message(m),
        NativeError::Core(Error::Type(m)) => bela_core::cpython::type_message(m),
        NativeError::Core(Error::Unpack { expected, got })
            if got > expected && bela_core::cpython::minor() < 14 =>
        {
            format!("too many values to unpack (expected {expected})")
        }
        // CPython's wording of its own division messages.
        NativeError::Core(e @ (Error::ZeroDivision(_) | Error::ShiftOverflow)) => {
            core_exception(e).map_or_else(|| e.to_string(), |(_, m)| m)
        }
        // `str(KeyError(key))` is the key's `repr`.
        NativeError::Core(Error::Key(k)) => Value::str(k).py_repr().unwrap_or_else(|_| k.clone()),
        NativeError::Core(e) => e.to_string(),
        NativeError::Parse(m) | NativeError::LatexParsing(m) => m.clone(),
        NativeError::Key { message, .. }
        | NativeError::Sympify { message, .. }
        | NativeError::Raised { message, .. } => message.clone(),
    }
}

/// SymPy's exception class of a matrix algorithm's error.

fn owner_exception(error: &Error) -> Option<(&'static str, String)> {
    crate::registry::extensions()
        .iter()
        .flat_map(|bundle| bundle.error_rules)
        .find_map(|rule| match (rule.classify)(error)? {
            NativeError::Raised { class, message, .. } => Some((class, message)),
            _ => None,
        })
}

pub fn core_class(error: &Error) -> Option<&str> {
    if let Error::Foreign(error) = error
        && let Some(class) = error.class_name()
    {
        return Some(class);
    }
    core_exception(error).map(|(class, _)| class)
}

/// The subclasses of `PolynomialError` (and other `polyerrors`) an engine
/// message names as `"<Class>: <message>"`.
const POLY_ERRORS: &[&str] = &[
    "ExactQuotientFailed",
    "CoercionFailed",
    "GeneratorsNeeded",
    "GeneratorsError",
    "MultivariatePolynomialError",
    "DomainError",
    "NotInvertible",
    "NotAlgebraic",
    "RefinementFailed",
    "UnificationFailed",
    "PolynomialDivisionFailed",
    "HeuristicGCDFailed",
    "HomomorphismFailed",
    "EvaluationFailed",
    "ExtraneousFactors",
    "NotReversible",
    "UnsolvableFactorError",
    "OptionError",
    "FlagError",
    "ComputationFailed",
    "PolificationFailed",
    "DMNonSquareMatrixError",
    "DMShapeError",
    "DMBadInputError",
    "DMDomainError",
    "DMNotAField",
    "PolyNonlinearError",
    "DMFormatError",
    "DMNonInvertibleMatrixError",
    "DMRankError",
    "DMValueError",
];

/// The exception SymPy raises for an engine error: its class (SymPy's or
/// Python's name) and its message (`str(exc)`, for the running CPython
/// version where CPython's wording changed). None where a host exception
/// has no canonical class metadata, or the exception carries an object
/// that the adapter must raise directly.
///
/// This is the one table of SymPy's exception classes: the C API reports
/// the class (`bela_last_error_type`), the Python binding raises it.
pub fn core_exception(error: &Error) -> Option<(&'static str, String)> {
    if let Some(packet) = owner_exception(error) {
        return Some(packet);
    }
    use bela_core::cpython::{type_message, value_message, zero_division_message};
    let text = || error.to_string();
    Some(match error {
        Error::Type(m) => ("TypeError", type_message(m)),
        Error::RelationalTruth(_) | Error::Arity { .. } | Error::FunctionArity { .. } => {
            ("TypeError", text())
        }
        // `Symbol(..., positive=True, negative=True)`: SymPy's
        // `InconsistentAssumptions` (a `ValueError`).
        Error::InvalidArgument(m)
            if m.starts_with(bela_core::assume::INCONSISTENT)
                || m.starts_with("inconsistent assumptions involving") =>
        {
            (
                "InconsistentAssumptions",
                m.strip_prefix(bela_core::assume::INCONSISTENT)
                    .unwrap_or(m)
                    .to_string(),
            )
        }
        Error::InvalidArgument(m) if m.starts_with(bela_core::ARGUMENT_INDEX_ERROR) => {
            ("ArgumentIndexError", m.clone())
        }
        Error::InvalidArgument(_) | Error::Unpack { .. } | Error::ContextMismatch => {
            ("ValueError", value_message(&text()))
        }
        Error::Foreign(error) if error.exception_class().is_some() => (
            error.exception_class().expect("named foreign exception"),
            text(),
        ),
        Error::Index(_) => ("IndexError", text()),
        Error::StopIteration => ("StopIteration", text()),
        Error::Runtime(_) => ("RuntimeError", text()),
        Error::Recursion(_) => ("RecursionError", text()),
        Error::Import(_) => ("ImportError", text()),
        Error::LraUnhandled(m) => ("UnhandledInput", m.clone()),
        Error::Attribute(_) => ("AttributeError", text()),
        Error::Sympify(_) | Error::SympifyType(_) | Error::SympifyParse { .. } => {
            ("SympifyError", text())
        }
        Error::Unsupported(m) if m.starts_with(bela_core::recursion::RECURSION_MSG) => {
            ("RecursionError", m.clone())
        }
        Error::NotImplemented(_) | Error::NotImplementedObject(_) | Error::Unsupported(_) => {
            ("NotImplementedError", text())
        }
        Error::Key(_) | Error::KeyExpr(_) => ("KeyError", text()),
        Error::ZeroDivision(_) | Error::ZeroDenominator => {
            ("ZeroDivisionError", zero_division_message(&text()))
        }
        Error::Assertion(_) => ("AssertionError", text()),
        Error::Overflow(m) => ("OverflowError", m.clone()),
        Error::ShiftOverflow if bela_core::cpython::minor() < 14 => ("MemoryError", String::new()),
        Error::ShiftOverflow => ("OverflowError", text()),
        Error::Name(m) => ("NameError", m.clone()),
        Error::NameConflict(m) => ("NameConflict", m.clone()),
        Error::UnboundLocal(m) => ("UnboundLocalError", m.clone()),
        Error::Polynomial(m) => match m.split_once(": ") {
            Some((k, rest)) if POLY_ERRORS.contains(&k) => {
                let k = POLY_ERRORS.iter().find(|c| **c == k).expect("listed");
                (*k, rest.to_string())
            }
            _ => ("PolynomialError", m.clone()),
        },
        Error::Pole(m) => ("PoleError", m.clone()),
        Error::Shape(m) => ("ShapeError", m.clone()),
        Error::NonSquare(m) => ("NonSquareMatrixError", m.clone()),
        Error::NonInvertible(m) => ("NonInvertibleMatrixError", m.clone()),
        Error::BadSignature(m) => ("BadSignatureError", m.clone()),
        Error::BadArguments(m) => ("BadArgumentsError", m.clone()),
        Error::PrecisionExhausted(m) => ("PrecisionExhausted", m.clone()),
        Error::NoConvergence(m) => ("NoConvergence", m.clone()),
        Error::TensorIndex(m) => ("IndexException", m.clone()),
        Error::IndexConformance(m) => ("IndexConformanceException", m.clone()),
        // Unnamed host exceptions stay opaque.
        _ => return None,
    })
}

#[cfg(test)]
#[path = "error/foreign_names_tests.rs"]
mod foreign_names_tests;

#[cfg(test)]
#[path = "error/tests.rs"]
mod tests;

// Generic owner error transport appended to runtime error.rs. The kernel's
// minimal storage error bridge carries data only; policy is in owner rules.
trait Transported: std::fmt::Display + Send + Sync {
    fn as_any(&self) -> &dyn std::any::Any;
}
impl<T: std::fmt::Display + Send + Sync + 'static> Transported for T {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
struct ErasedError(Box<dyn Transported>);
impl std::fmt::Debug for ErasedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<owner error transport>")
    }
}
impl std::fmt::Display for ErasedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl bela_core::foreign::ForeignException for ErasedError {
    fn kind(&self) -> bela_core::foreign::ExceptionKind {
        bela_core::foreign::ExceptionKind::Other
    }
    fn class_name(&self) -> Option<&str> {
        None
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
/// Submit opaque data to registered owner error codecs without formatting it.
pub fn transport<E: std::fmt::Display + Send + Sync + 'static>(error: E) -> NativeError {
    let error = Error::Foreign(bela_core::foreign::ForeignError::new(ErasedError(
        Box::new(error),
    )));
    crate::registry::extensions()
        .iter()
        .flat_map(|bundle| bundle.error_rules)
        .find_map(|rule| (rule.classify)(&error))
        .unwrap_or(NativeError::Core(error))
}
pub fn transport_ref(error: &Error) -> Option<&dyn std::any::Any> {
    let Error::Foreign(error) = error else {
        return None;
    };
    Some(
        error
            .payload()
            .downcast_ref::<ErasedError>()?
            .0
            .as_ref()
            .as_any(),
    )
}
/// Retain an error with typed restoration metadata. Context and attribute
/// packets restore their retained data directly; other packets may prefer an
/// already-deferred runtime callback error. No TLS is read or changed while
/// the native operation constructs this transport.
#[derive(Clone)]
pub struct DeferredException {
    pub packet: NativeError,
    source: std::sync::Arc<dyn std::any::Any + Send + Sync>,
}
impl std::fmt::Debug for DeferredException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.packet, f)
    }
}
impl DeferredException {
    pub fn source<T: 'static>(&self) -> Option<&T> {
        self.source.downcast_ref()
    }
}
impl std::fmt::Display for DeferredException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.packet.fmt(f)
    }
}
impl bela_core::foreign::ForeignException for DeferredException {
    fn kind(&self) -> bela_core::foreign::ExceptionKind {
        bela_core::foreign::ForeignException::kind(&self.packet)
    }
    fn class_name(&self) -> Option<&str> {
        exception_class(&self.packet)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
/// A runtime-independent implicit exception chain. Adapters restore the two
/// retained exceptions without formatting either or inspecting catch labels.
#[derive(Clone, Debug)]
pub struct ExceptionContext {
    pub context: NativeError,
}

/// Structured attributes of a newly constructed exception, restored mechanically.
#[derive(Clone, Debug)]
pub struct ExceptionAttributes {
    pub attributes: Vec<(&'static str, Value)>,
}

pub fn with_attributes(packet: NativeError, attributes: Vec<(&'static str, Value)>) -> NativeError {
    deferred(packet, ExceptionAttributes { attributes })
}

/// Attach the error active while `packet` was raised, as Python's `__context__`.
pub fn with_context(packet: NativeError, context: NativeError) -> NativeError {
    deferred(packet, ExceptionContext { context })
}

pub fn deferred<S: Send + Sync + 'static>(packet: NativeError, source: S) -> NativeError {
    NativeError::Transport(std::sync::Arc::new(DeferredException {
        packet,
        source: std::sync::Arc::new(source),
    }))
}
pub fn deferred_ref(error: &NativeError) -> Option<&DeferredException> {
    let NativeError::Transport(packet) = error else {
        return None;
    };
    Some(packet)
}
