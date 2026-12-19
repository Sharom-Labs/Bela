//! The methods of the `DomainMatrix` shell
//! (`sympy.polys.matrices.domainmatrix.DomainMatrix`).

pub(crate) mod access;
mod algos;
mod arith;
mod construct;

use pyo3::prelude::*;

pub(crate) type Obj<'py> = Bound<'py, PyAny>;
pub(crate) type R<'py> = PyResult<Bound<'py, PyAny>>;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    macro_rules! add {
        ($($p:ident :: $f:ident),* $(,)?) => { $( m.add_function(wrap_pyfunction!($p::$f, m)?)?; )* };
    }
    add!(
        construct::__reduce__,
        access::__getitem__,
        access::__setitem__,
        access::to_dfm,
        access::is_zero_matrix,
        access::is_upper,
        access::is_lower,
        access::is_diagonal,
        access::is_square,
        arith::__mul__,
        arith::__rmul__,
        arith::__truediv__,
        arith::__eq__,
        algos::_solve,
    );
    crate::native::add_functions(m, &["DM"])?;
    Ok(())
}
