pub mod foreign;

use std::fmt;

use crate::Func;

/// Errors from building or transforming expressions.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// An owned exception from a host callback.
    Foreign(foreign::ForeignError),
    /// Stateful protocol invalidation, e.g. a dictionary changing mid-iteration.
    Runtime(String),
    /// Bounded emulation of an upstream recursion failure.
    Recursion(String),
    /// A source global is not defined (for example an unavailable optional import).
    Name(String),
    /// A native name already has another live definition.
    NameConflict(String),
    /// An upstream numerical algorithm reads an uninitialized local.
    UnboundLocal(String),
    /// A numeric conversion exceeds practical addressable memory.
    Memory,
    /// A Python integer cannot fit the requested machine-size protocol.
    Overflow(String),
    /// A left shift whose result is too large for CPython 3.14
    /// (`OverflowError: too many digits in integer`) but that 3.12/3.13
    /// try to allocate (`MemoryError`); the binding picks per version.
    ShiftOverflow,
    /// mpmath exhausted the working precision without convergence.
    NoConvergence(String),
    /// SymPy's `PrecisionExhausted` (`evalf` could not reach the requested
    /// accuracy), raised outside `evalf` itself (as by `complex(e)`).
    PrecisionExhausted(String),
    /// An operation mixed expressions from different contexts.
    ContextMismatch,
    /// A function was given the wrong number of arguments.
    Arity {
        func: Func,
        expected: usize,
        got: usize,
    },
    /// A user-defined function was given a number of arguments it doesn't
    /// accept.
    FunctionArity {
        name: String,
        expected: Vec<usize>,
        got: usize,
    },
    /// An operation that isn't implemented for this kind of expression.
    Unsupported(String),
    /// An explicitly selected optional backend is unavailable.
    Import(String),
    /// The LRA solver cannot handle an input predicate.
    LraUnhandled(String),
    /// A rational number with a zero denominator.
    ZeroDenominator,
    /// An argument had the wrong kind, e.g. differentiating by a non-symbol.
    InvalidArgument(String),
    /// Exact-length sequence unpacking failed (a Python `ValueError`).
    Unpack { expected: usize, got: usize },
    /// SymPy raises `TypeError`, e.g. comparing a non-real number.
    Type(String),
    /// SymPy could not convert a supplied object to a symbolic value.
    Sympify(String),
    /// Recursive container conversion rejected the original object's type.
    SympifyType(&'static str),
    /// A native parser failure, retaining fields for foreign exception transport.
    SympifyParse {
        source: String,
        message: String,
        line: usize,
    },
    /// A relational truth test has a LazyExceptionMessage in TypeError.args.
    RelationalTruth(crate::Expr),
    /// An assertion in the upstream symbolic algorithm fails.
    Assertion(String),
    /// SymPy's `PolynomialError`: the expression isn't a polynomial in the
    /// required sense.
    Polynomial(String),
    /// SymPy raises `ZeroDivisionError`, e.g. "Modulo by zero".
    ZeroDivision(String),
    /// SymPy itself raises `NotImplementedError` (as `Set._inf` does);
    /// unlike [`Error::Unsupported`], this is SymPy's own answer, which
    /// ported code may catch as SymPy does.
    NotImplemented(String),
    /// `raise NotImplementedError(error)`: keep the exception argument,
    /// rather than replacing it with its display string.
    NotImplementedObject(Box<Error>),
    /// SymPy raises `IndexError`.
    Index(String),
    /// Exhaustion of a native iterator (`StopIteration` without a payload).
    StopIteration,
    /// SymPy raises `AttributeError` (a method its class lacks).
    Attribute(String),
    /// SymPy raises `KeyError` (a dict lookup of a missing key).
    Key(String),
    /// Missing expression-valued key; retain the payload, not its spelling.
    KeyExpr(crate::Expr),
    /// SymPy's `PoleError`: a series or limit hit a singularity.
    Pole(String),
    /// SymPy's `ShapeError` (`sympy.matrices.exceptions`).
    Shape(String),
    /// Indexed expression construction/differentiation error.
    TensorIndex(String),
    /// Nonconforming free indices.
    IndexConformance(String),
    /// SymPy's `NonSquareMatrixError`.
    NonSquare(String),
    /// SymPy's `NonInvertibleMatrixError`.
    NonInvertible(String),
    /// SymPy's `BadSignatureError` (a `TypeError`): a bad signature of
    /// bound symbols, as duplicate symbols.
    BadSignature(String),
    /// SymPy's `BadArgumentsError` (a `TypeError`): arguments that don't
    /// match a `Lambda`'s signature.
    BadArguments(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Foreign(error) => fmt::Display::fmt(error, f),
            Error::Runtime(message) | Error::Recursion(message) => f.write_str(message),
            Error::SympifyType(kind) => write!(
                f,
                "SympifyError: \"cannot sympify object of type <class '{kind}'>\""
            ),
            Error::SympifyParse {
                source,
                message,
                line,
            } => write!(
                f,
                "Sympify of expression 'could not parse '{source}'' failed, because of exception being raised:\nSyntaxError: {message} (<string>, line {line})"
            ),
            Error::NotImplementedObject(error) => fmt::Display::fmt(error, f),
            Error::RelationalTruth(relation) => {
                write!(f, "cannot determine truth value of Relational: {relation}")
            }
            Error::Memory => Ok(()),
            Error::ShiftOverflow => write!(f, "too many digits in integer"),
            Error::ContextMismatch => {
                write!(
                    f,
                    "expressions belong to different contexts; use Context::import to copy one across"
                )
            }
            // `Function._new_`'s message (`%(name)s takes %(qual)s
            // %(args)s argument%(plural)s (%(given)s given)`)
            Error::Arity {
                func,
                expected,
                got,
            } => {
                let qual = if func.arity() == func.max_arity() {
                    "exactly"
                } else {
                    "at least"
                };
                let plural = if *expected == 1 { "" } else { "s" };
                write!(
                    f,
                    "{} takes {qual} {expected} argument{plural} ({got} given)",
                    func.name()
                )
            }
            Error::FunctionArity {
                name,
                expected,
                got,
            } => {
                let qual = if expected.len() == 1 {
                    "exactly"
                } else {
                    "at least"
                };
                let args = expected.iter().min().copied().unwrap_or(0);
                let plural = if args == 1 { "" } else { "s" };
                write!(
                    f,
                    "{name} takes {qual} {args} argument{plural} ({got} given)"
                )
            }
            Error::Unpack { expected, got } => {
                let quantifier = if got < expected {
                    "not enough"
                } else {
                    "too many"
                };
                write!(
                    f,
                    "{quantifier} values to unpack (expected {expected}, got {got})"
                )
            }
            Error::StopIteration => Ok(()),
            Error::KeyExpr(key) => write!(f, "{key}"),
            Error::Unsupported(msg) => write!(f, "not supported: {msg}"),
            Error::Polynomial(msg) => write!(f, "{msg}"),
            Error::ZeroDenominator => write!(f, "rational with zero denominator"),
            Error::InvalidArgument(msg)
            | Error::Overflow(msg)
            | Error::NoConvergence(msg)
            | Error::PrecisionExhausted(msg)
            | Error::Name(msg)
            | Error::NameConflict(msg)
            | Error::UnboundLocal(msg)
            | Error::Type(msg)
            | Error::Import(msg)
            | Error::LraUnhandled(msg)
            | Error::Sympify(msg)
            | Error::ZeroDivision(msg)
            | Error::NotImplemented(msg)
            | Error::Index(msg)
            | Error::Attribute(msg)
            | Error::Assertion(msg)
            | Error::Key(msg)
            | Error::Pole(msg)
            | Error::TensorIndex(msg)
            | Error::IndexConformance(msg)
            | Error::Shape(msg)
            | Error::NonSquare(msg)
            | Error::NonInvertible(msg)
            | Error::BadSignature(msg)
            | Error::BadArguments(msg) => {
                write!(f, "{msg}")
            }
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl From<bela_mp::MpError> for Error {
    fn from(e: bela_mp::MpError) -> Self {
        use bela_mp::MpError as M;
        match e {
            M::Memory => Error::Memory,
            M::UnboundLocal(m) => Error::UnboundLocal(m.into()),
            M::Overflow => Error::Overflow("too many digits in integer".into()),
            M::ShiftOverflow => Error::ShiftOverflow,
            M::OverflowMessage(message) => Error::Overflow(message.into()),
            M::ZeroDivision => Error::ZeroDivision(String::new()),
            M::ZeroDivisionMessage(message) => Error::ZeroDivision(message.into()),
            M::ComplexResult => Error::InvalidArgument("complex result".into()),
            M::Value(m) => Error::InvalidArgument(m.into()),
            M::Type(m) => Error::Type(m.into()),
            M::NoConvergence(m) => Error::NoConvergence(m.into()),
        }
    }
}

impl Error {
    /// Source cacheit's TypeError handler inspects args[0].startswith to
    /// recognize unhashable cache keys. Lazy relational messages lack it.
    pub fn through_cacheit(self) -> Self {
        match self {
            Self::RelationalTruth(_) => Self::Attribute(
                "'LazyExceptionMessage' object has no attribute 'startswith'".into(),
            ),
            other => other,
        }
    }
}

impl Error {
    /// The relevant Python exception base, including host subclasses.
    pub fn exception_kind(&self) -> foreign::ExceptionKind {
        use foreign::ExceptionKind as K;
        match self {
            Self::Foreign(error) => error.kind(),
            Self::InvalidArgument(_)
            | Self::Unpack { .. }
            | Self::ContextMismatch
            | Self::Shape(_)
            | Self::NonSquare(_)
            | Self::NonInvertible(_) => K::Value,
            Self::Type(_)
            | Self::RelationalTruth(_)
            | Self::Arity { .. }
            | Self::FunctionArity { .. }
            | Self::BadSignature(_)
            | Self::BadArguments(_) => K::Type,
            Self::ZeroDivision(_) | Self::ZeroDenominator => K::ZeroDivision,
            _ => K::Other,
        }
    }
}
