//! Registration of the integration subsystem with the kernel.

#[allow(unused_imports)]
use crate::prelude::*;

use crate::decimals::KEPT;
use crate::integral::exceptional;
use crate::integration::{is_density, set_density};
use crate::rule_based::special_cases::NESTED;
use crate::rule_based::{COMPARED, SUSPENDED, WITHOUT_OTHERS, verify};

/// Register the integration subsystem with the kernel: `Integral.doit`
/// (`bela_core::integration::doit`) and the memos `clear_cache` empties.
/// Idempotent; the bindings call it at start-up, and `integral_doit` and
/// the memoized meijerint tables call it too.
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        crate::integration::register_doit(|c, e, hints| {
            crate::stated(c, c.integral_doit(e, hints)?, hints, false)
        });
        crate::integration::register_singular_points(crate::integral::singular_points::find);
        crate::ext::lifecycle::register(&Lifecycle);
        crate::par::register_runtime_state(
            "bela-integrals",
            || Some(Box::new(Methods::current())),
            || {},
        );
    });
}

/// Which methods the integrals inside an integral may use. A part that is
/// computed on another thread must follow the same rules.
struct Methods {
    keeps_floats: bool,
    rules_suspended: bool,
    only_compared: bool,
    without_others: bool,
    range: Option<[crate::expr::Expr; 3]>,
    special_cases: usize,
    single_values_suspended: bool,
    density: bool,
}

impl Methods {
    fn current() -> Methods {
        Methods {
            keeps_floats: KEPT.get(),
            rules_suspended: SUSPENDED.get(),
            only_compared: COMPARED.get(),
            without_others: WITHOUT_OTHERS.get(),
            range: verify::range(),
            special_cases: NESTED.get(),
            single_values_suspended: exceptional::SUSPENDED.get(),
            density: is_density(),
        }
    }

    fn set(&self) {
        KEPT.set(self.keeps_floats);
        SUSPENDED.set(self.rules_suspended);
        COMPARED.set(self.only_compared);
        WITHOUT_OTHERS.set(self.without_others);
        verify::set_range(self.range.clone());
        NESTED.set(self.special_cases);
        exceptional::SUSPENDED.set(self.single_values_suspended);
        set_density(self.density);
    }
}

impl crate::par::Captured for Methods {
    fn install(&self) -> Box<dyn std::any::Any> {
        struct Restore(Methods);
        impl Drop for Restore {
            fn drop(&mut self) {
                self.0.set();
            }
        }
        let restore = Restore(Methods::current());
        self.set();
        Box::new(restore)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::par::Captured;

    #[test]
    fn another_thread_follows_the_methods_of_the_caller() {
        KEPT.set(true);
        SUSPENDED.set(true);
        COMPARED.set(true);
        WITHOUT_OTHERS.set(true);
        NESTED.set(2);
        set_density(true);
        let methods = Methods::current();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let guard = methods.install();
                assert!(KEPT.get() && SUSPENDED.get() && NESTED.get() == 2);
                assert!(COMPARED.get() && WITHOUT_OTHERS.get() && is_density());
                drop(guard);
                assert!(!KEPT.get() && !SUSPENDED.get() && NESTED.get() == 0);
                assert!(!COMPARED.get() && !WITHOUT_OTHERS.get() && !is_density());
            });
        });
        KEPT.set(false);
        SUSPENDED.set(false);
        COMPARED.set(false);
        WITHOUT_OTHERS.set(false);
        NESTED.set(0);
        set_density(false);
    }
}

/// The integration memos, emptied with the kernel's thread memos.
struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    fn clear_thread_memos(&self) {
        super::meijer::clear_memo();
        super::risch::proof::clear_memo();
        super::integral::rest::clear();
    }
}
