//! Typed borrowed fast kernels belong to their mathematical owner. The base
//! keeps only a static opaque token, selected by its unchanged fast-kind tag.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{Result, Value};
pub type PolyExprFn =
    fn(&bela_core::Context, &bela_polytools::poly::Poly, &bela_core::Expr) -> Result<Value>;
#[macro_export]
macro_rules! poly_expr_fast {
    ($function:expr) => {
        $crate::Fast::PolyExpr(&($function as $crate::runtime::fast::PolyExprFn))
    };
}
#[macro_export]
macro_rules! series_fast {
    ($borrowed:expr) => {
        $crate::Fast::Series(&$borrowed)
    };
}
pub fn poly_expr(token: &'static (dyn std::any::Any + Send + Sync)) -> PolyExprFn {
    *token
        .downcast_ref::<PolyExprFn>()
        .expect("explicit PolyExpr fast token")
}
pub fn series(
    token: &'static (dyn std::any::Any + Send + Sync),
) -> crate::ops::polys::ring_series::Borrowed {
    *token
        .downcast_ref::<crate::ops::polys::ring_series::Borrowed>()
        .expect("explicit Series fast token")
}
