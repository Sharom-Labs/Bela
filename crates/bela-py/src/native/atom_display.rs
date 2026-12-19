//! Runtime metadata for forwarding Basic's text slots to the engine atom
//! printer. The normal sstr call remains the fallback for live customization.
use std::{ffi::c_void, sync::Mutex};

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyModule, PyString, PyTuple, PyType};
use pyo3::{ffi, intern};
use bela_core::Expr;
use bela_core::display::{StrSettings, str};

use super::{dict_watch, method, type_watch};
use crate::PyExpr;

struct Proof {
    epoch: u64,
    namespace: dict_watch::Ticket,
    dependencies: [dict_watch::Ticket; 4],
    classes: Vec<Py<PyType>>,
}

static PROOF: Mutex<Option<Proof>> = Mutex::new(None);

fn watch_mro(class: &Bound<'_, PyType>) -> Option<()> {
    let bases = class
        .getattr(intern!(class.py(), "__mro__"))
        .ok()?
        .cast_into::<PyTuple>()
        .ok()?;
    bases
        .iter()
        .all(|base| base.cast::<PyType>().is_ok_and(type_watch::watch))
        .then_some(())
}

fn registry(py: Python<'_>) -> Bound<'_, PyAny> {
    // SAFETY: the attached interpreter owns its live sys.modules dict.
    unsafe { Bound::from_borrowed_ptr(py, ffi::PyImport_GetModuleDict()) }
}

fn string_keys(dict: &Bound<'_, PyDict>) -> bool {
    dict.iter()
        .all(|(key, _)| key.is_exact_instance_of::<PyString>())
}

fn capture(py: Python<'_>) -> Option<Proof> {
    let registry = registry(py);
    let namespace = dict_watch::ticket(&registry)?;
    let registry = registry.cast_exact::<PyDict>().ok()?;
    if !string_keys(registry) {
        return None;
    }
    let strings = registry
        .get_item(intern!(py, "sympy_bela.printing.str"))
        .ok()??
        .cast_into_exact::<PyModule>()
        .ok()?;
    let printers = registry
        .get_item(intern!(py, "sympy_bela.printing.printer"))
        .ok()??
        .cast_into_exact::<PyModule>()
        .ok()?;
    if !string_keys(&strings.dict()) || !string_keys(&printers.dict()) {
        return None;
    }
    let printer = printers
        .getattr(intern!(py, "Printer"))
        .ok()?
        .cast_into::<PyType>()
        .ok()?;
    let cls = strings
        .getattr(intern!(py, "StrPrinter"))
        .ok()?
        .cast_into::<PyType>()
        .ok()?;
    let sstr = strings.getattr(intern!(py, "sstr")).ok()?;
    if method::function_operation(&sstr)?.sympy != "sympy.printing.str.sstr"
        || unsafe { ffi::PyType_GetSlot(sstr.get_type().as_type_ptr(), ffi::Py_tp_call) }
            != ffi::PyVectorcall_Call as *mut c_void
        || !cls.get_type().is(py.get_type::<PyType>())
        || !printer.get_type().is(py.get_type::<PyType>())
        || !cls
            .getattr(intern!(py, "printmethod"))
            .ok()?
            .is(intern!(py, "_sympystr"))
    {
        return None;
    }
    watch_mro(&sstr.get_type())?;
    watch_mro(&cls)?;
    watch_mro(&printer)?;
    let defaults = cls
        .getattr(intern!(py, "_default_settings"))
        .ok()?
        .cast_into_exact::<PyDict>()
        .ok()?;
    let globals = printer
        .getattr(intern!(py, "_global_settings"))
        .ok()?
        .cast_into_exact::<PyDict>()
        .ok()?;
    if !globals.is_empty() || !crate::printing::stock_str_defaults(&defaults) {
        return None;
    }
    let dependencies = [
        dict_watch::ticket(strings.dict().as_any())?,
        dict_watch::ticket(printers.dict().as_any())?,
        dict_watch::ticket(defaults.as_any())?,
        dict_watch::ticket(globals.as_any())?,
    ];
    Some(Proof {
        epoch: type_watch::epoch(),
        namespace,
        dependencies,
        classes: Vec::new(),
    })
}

impl Proof {
    fn current(&self, modules: *mut ffi::PyObject) -> bool {
        self.epoch == type_watch::epoch()
            && self.namespace.matches_pointer(modules)
            && self.dependencies.iter().all(dict_watch::Ticket::unchanged)
    }
}

fn stock_for(py: Python<'_>, node: &Expr, class: &Bound<'_, PyType>) -> bool {
    // SAFETY: the interpreter is attached. No Python call takes place while
    // the cache is locked; slow capture and class checks can be reentrant.
    let modules = unsafe { ffi::PyImport_GetModuleDict() };
    let warm = {
        let cache = PROOF.lock().expect("atom display proof");
        if let Some(proof) = cache.as_ref().filter(|p| p.current(modules)) {
            if proof.classes.iter().any(|ty| ty.bind(py).is(class)) {
                return true;
            }
            true
        } else {
            false
        }
    };
    if !warm {
        let fresh = capture(py);
        let available = fresh.is_some();
        let old = std::mem::replace(&mut *PROOF.lock().expect("atom display proof"), fresh);
        // A replaced class may be deallocated. Never run Python finalizers
        // while holding the metadata lock.
        drop(old);
        if !available {
            return false;
        }
    }
    let epoch = type_watch::epoch();
    if !class.get_type().is(py.get_type::<PyType>())
        || !crate::wrappers::class_of(py, node).is(class)
        || watch_mro(class).is_none()
        || !class
            .hasattr(intern!(py, "_sympystr"))
            .is_ok_and(|has| !has)
    {
        return false;
    }
    let mut cache = PROOF.lock().expect("atom display proof");
    let Some(proof) = cache
        .as_mut()
        .filter(|p| p.epoch == epoch && p.current(modules))
    else {
        return false;
    };
    if proof.classes.len() == 16 {
        return false;
    }
    proof.classes.push(class.clone().unbind());
    true
}

pub(crate) fn text<'py>(object: &Bound<'py, PyExpr>) -> Option<Bound<'py, PyString>> {
    let py = object.py();
    let node = object.get().inner.get()?;
    if !str::plain_atom(node) || !stock_for(py, node, &object.get_type()) {
        return None;
    }
    let text = str::atom_text(node, &StrSettings::default(), 1)?;
    Some(match &*text {
        "-1" => intern!(py, "-1").clone(),
        "0" => intern!(py, "0").clone(),
        "1" => intern!(py, "1").clone(),
        text => PyString::new(py, text),
    })
}
