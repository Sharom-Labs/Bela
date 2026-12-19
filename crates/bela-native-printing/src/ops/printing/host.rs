//! The existing selective printing Host view, owned with its renderer.
use crate::{Host, Result, Value};
use bela_core::Context;
// Forward exactly the services native_doprint and its pretty helper read.
// dense_fraction is the existing transitional N16 Host signature, not a new one.
pub(super) struct PrintHost<'a, H: Host + ?Sized>(pub(super) &'a H);
impl<H: Host + ?Sized> Host for PrintHost<'_, H> {
    fn doprint(
        &self,
        core: &Context,
        printer: &str,
        settings: &[(String, Value)],
        value: &Value,
        assign_to: Option<&Value>,
    ) -> Result<Value> {
        // Same default path, with type erasure to stop recursively growing
        // PrintHost<PrintHost<...>> vtables during monomorphization.
        bela_native_base::printing_service::doprint::<dyn Host>(
            self, core, printer, settings, value, assign_to,
        )
    }
    fn to_str(&self, value: &Value) -> Result<String> {
        self.0.to_str(value)
    }
    fn truthy(&self, value: &Value) -> Result<bool> {
        self.0.truthy(value)
    }
    fn terminal_width(&self) -> Result<i64> {
        self.0.terminal_width()
    }
    fn global_wrap_line(&self) -> Result<Option<bool>> {
        self.0.global_wrap_line()
    }
    fn owner_service(
        &self,
        spec: &'static crate::payload::CapabilitySpec,
        arguments: &[Value],
    ) -> Option<Result<Value>> {
        if std::ptr::eq(
            spec,
            &bela_native_polys::runtime::host_polynomials::DENSE_FRACTION,
        ) {
            self.0.owner_service(spec, arguments)
        } else {
            None
        }
    }
}
