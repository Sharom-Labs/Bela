//! Native printing's optional immutable owner callback (prep-N8).
//! The sized borrowed view preserves an unsized Host default's object safety.
use crate::{Host, NativeError, Result, Value};
use std::sync::OnceLock;
use bela_core::{Context, Error};

pub type PrintProvider =
    fn(&dyn Host, &Context, &str, &[(String, Value)], &Value, Option<&Value>) -> Result<Value>;

pub fn doprint<H: Host + ?Sized>(
    host: &H,
    core: &Context,
    printer: &str,
    settings: &[(String, Value)],
    value: &Value,
    assign_to: Option<&Value>,
) -> Result<Value> {
    static PROVIDER: OnceLock<Option<PrintProvider>> = OnceLock::new();
    let provider = PROVIDER
        .get_or_init(|| {
            let mut providers = crate::registry::extensions()
                .iter()
                .filter_map(|x| x.printing);
            let first = providers.next();
            assert!(
                providers.next().is_none(),
                "duplicate native printing provider"
            );
            first
        })
        .ok_or_else(|| {
            NativeError::Core(Error::Unsupported(
                "native printing provider is not installed".into(),
            ))
        })?;
    provider(host.as_host(), core, printer, settings, value, assign_to)
}
