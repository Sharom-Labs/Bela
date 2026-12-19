//! Owned host exceptions. Keeping them on the Rust error, rather than in
//! host thread-local state, lets a caught trial drop its exception as well.
use std::any::Any;
use std::fmt;
use std::sync::Arc;

/// The exception bases needed by native numerical trial handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExceptionKind {
    Value,
    Type,
    ZeroDivision,
    Other,
}

/// A binding-owned exception; the engine never interprets its message.
pub trait ForeignException: Any + fmt::Debug + fmt::Display + Send + Sync {
    fn kind(&self) -> ExceptionKind;
    /// The binding's exception name, when it can report one without
    /// interpreting the message. Borrowed from the retained exception.
    fn class_name(&self) -> Option<&str> {
        None
    }
    fn as_any(&self) -> &dyn Any;

    /// Exact canonical class, when the binding can name it without inspecting
    /// the message. Unknown or user-defined classes remain binding-owned.
    fn exception_class(&self) -> Option<&'static str> {
        None
    }
}

#[derive(Clone)]
pub struct ForeignError(Arc<dyn ForeignException>);

impl ForeignError {
    pub fn new(exception: impl ForeignException) -> Self {
        Self(Arc::new(exception))
    }

    pub fn kind(&self) -> ExceptionKind {
        self.0.kind()
    }

    pub fn class_name(&self) -> Option<&str> {
        self.0.class_name()
    }

    pub fn payload(&self) -> &dyn Any {
        self.0.as_any()
    }

    pub fn exception_class(&self) -> Option<&'static str> {
        self.0.exception_class()
    }
}

impl PartialEq for ForeignError {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for ForeignError {}

impl fmt::Debug for ForeignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}
impl fmt::Display for ForeignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

#[cfg(test)]
#[path = "foreign/tests.rs"]
mod tests;
