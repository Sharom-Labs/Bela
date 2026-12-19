//! Ratio diagnostics are captured at region entry, never at construction.

use std::any::Any;

struct RatioError(Option<String>);

impl bela_par::Captured for RatioError {
    fn install(&self) -> Box<dyn Any> {
        struct Installed(Option<String>);
        impl Drop for Installed {
            fn drop(&mut self) {
                super::replace_ratio_error(self.0.take());
            }
        }
        Box::new(Installed(super::replace_ratio_error(self.0.clone())))
    }
}

pub(crate) fn capture() -> Option<Box<dyn bela_par::Captured>> {
    if super::host_hooks_installed() {
        None
    } else {
        Some(Box::new(RatioError(super::ratio_error())))
    }
}
