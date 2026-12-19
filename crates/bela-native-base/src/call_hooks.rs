//! Scoped callbacks shared by solver and simplification owners.
use crate::{Ctx, Host, NativeError, Result};
use std::cell::RefCell;
use std::rc::Rc;
/// The host, for an engine hook installed for the duration of one call.
#[derive(Clone, Copy)]
pub struct HostRef(*const (dyn Host + 'static));

impl HostRef {
    pub fn new(h: &dyn Host) -> HostRef {
        // SAFETY: only the lifetime is erased; every hook holding a
        // `HostRef` is removed (the engine's `with_*` guards) before the
        // call that installed it returns, while `h` is still borrowed.
        HostRef(unsafe { std::mem::transmute::<*const dyn Host, *const (dyn Host + 'static)>(h) })
    }

    pub fn get(&self) -> &dyn Host {
        // SAFETY: see `new`.
        unsafe { &*self.0 }
    }
}

/// The first error a hook met (hooks cannot fail; it is raised after the
/// engine returns, as SymPy raises it from the callback).
pub type Stash = Rc<RefCell<Option<NativeError>>>;

pub fn stash(s: &Stash, e: NativeError) {
    let mut s = s.borrow_mut();
    if s.is_none() {
        *s = Some(e);
    }
}

/// Run `f` with the host's unit simplifier installed as the engine's
/// quantity simplifier (`simplify`'s unit stage, which `solve` also
/// reaches), raising the first error it met afterwards.
pub fn with_units<T>(ctx: &Ctx<'_>, f: impl FnOnce() -> bela_core::Result<T>) -> Result<T> {
    if !ctx.host.has_units() {
        return Ok(f()?);
    }
    let errors: Stash = Rc::new(RefCell::new(None));
    let mut f = Some(f);
    let mut result = None;
    (crate::runtime_services::quantity_scope().run)(ctx, &errors, &mut || {
        result = Some(f.take().expect("quantity scope invokes once")());
    });
    if let Some(err) = errors.borrow_mut().take() {
        return Err(err);
    }
    Ok(result.expect("quantity scope invoked body")?)
}
