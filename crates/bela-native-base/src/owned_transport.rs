//! Call-local, explicitly selected owner data. Never a global classifier.
use std::any::Any;
pub struct Owned(Box<dyn Any>);
impl Owned {
    pub fn new<T: Any>(value: T) -> Self {
        Self(Box::new(value))
    }
    pub fn into_inner<T: Any>(self) -> T {
        *self
            .0
            .downcast::<T>()
            .expect("matching host owner transport schema")
    }
}
