//! Domain-neutral owned dynamic scope. Owners retain their typed hook schema.
use std::any::Any;
pub trait Scope: Any {
    fn key(&self) -> &'static str;
    fn schema(&self) -> &'static dyn Any;
    fn into_any(self: Box<Self>) -> Box<dyn Any>;
    /// Execute exactly once, restoring the scope before returning or unwinding.
    fn run(self: Box<Self>, body: &mut dyn FnMut());
}
pub fn run<T>(scope: Box<dyn Scope>, body: impl FnOnce() -> T) -> T {
    let mut body = Some(body);
    let mut result = None;
    scope.run(&mut || {
        result = Some(body.take().expect("owned scope invokes once")());
    });
    result.expect("owned scope invoked body")
}
