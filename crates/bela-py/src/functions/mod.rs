//! The bindings of `sympy_bela.functions` (`sympy.functions`): the extension
//! submodules `sympy_bela._sympy_bela.functions.elementary` and `.special`, which
//! the glue modules `python/sympy_bela/functions/**.py` bind to the classes.

use pyo3::prelude::*;

mod doit;
mod elementary;
mod miscellaneous;
mod special;
mod trigonometric;

use crate::submodule::add;

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let pkg = add(m, "functions", |_| Ok(()))?;
    add(&pkg, "functions.elementary", |m| {
        elementary::register(m)?;
        miscellaneous::register(m)?;
        trigonometric::register(m)
    })?;
    add(&pkg, "functions.special", |m| {
        special::register(m)?;
        doit::register(m)
    })?;
    Ok(())
}
