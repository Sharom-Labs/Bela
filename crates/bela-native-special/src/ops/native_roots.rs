//! Native roots: `sqrt(x)`, the principal `root(x, n)`, and the real roots
//! `cube_root(x)` and `real_root(x, n)` for odd n. SymPy's `cbrt` is the
//! principal root, which is not real for negative x; native has no `cbrt`
//! (native API design, "Functions sweep").
use bela_core::native_roots::NativeRoot;

use crate::op::{Ty, pos};
use crate::{Op, Value};

pub static SQRT: Op = Op::function(
    "native.sqrt",
    "sympy_bela.ext.native.sqrt",
    &[pos("x", Ty::Basic)],
    Ty::Basic,
    |c, a| Ok(Value::Expr(c.core.sqrt(&a.expr(c, 0)?)?)),
)
.native_construction()
.source_documentation(Some("The principal square root."));

pub static ROOT: Op = Op::function(
    "native.root",
    "sympy_bela.ext.native.root",
    &[pos("x", Ty::Basic), pos("n", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        Ok(Value::Expr(
            NativeRoot::Principal.evaluate(c.core, &[a.expr(c, 0)?, a.expr(c, 1)?])?,
        ))
    },
)
.native_construction()
.source_documentation(Some(
    "The principal n-th root, x**(1/n). For negative x and odd n use real_root(x, n) \
     for the real root.",
));

pub static CUBE_ROOT: Op = Op::function(
    "native.cube_root",
    "sympy_bela.ext.native.cube_root",
    &[pos("x", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        Ok(Value::Expr(
            NativeRoot::Cube.evaluate(c.core, &[a.expr(c, 0)?])?,
        ))
    },
)
.native_construction()
.source_documentation(Some(
    "The real cube root: cube_root(-8) == -2. Raises for non-real x; use root(x, 3) \
     for the principal complex root.",
));

pub static REAL_ROOT: Op = Op::function(
    "native.real_root",
    "sympy_bela.ext.native.real_root",
    &[pos("x", Ty::Basic), pos("n", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        Ok(Value::Expr(
            NativeRoot::Real.evaluate(c.core, &[a.expr(c, 0)?, a.expr(c, 1)?])?,
        ))
    },
)
.native_construction()
.source_documentation(Some(
    "The real n-th root of x for odd integer n: real_root(-8, 3) == -2. Raises for \
     non-real x; use root(x, n) for the principal root.",
));

crate::register_ops! { SQRT, ROOT, CUBE_ROOT, REAL_ROOT }
