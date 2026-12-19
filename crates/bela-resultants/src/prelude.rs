//! The extension traits holding this crate's `Context` methods.

// A crate-private trait may be used only in the file that defines it.
#![allow(unused_imports)]

pub(crate) use crate::multivariate_resultants::MultivariateResultantsContextInternal;
pub use crate::multivariate_resultants::dixon::MultivariateResultantsDixonContext;
pub(crate) use crate::multivariate_resultants::dixon::MultivariateResultantsDixonContextInternal;
pub use crate::multivariate_resultants::macaulay::MultivariateResultantsMacaulayContext;
pub(crate) use crate::subresultants_qq_zz::SubresultantsQqZzContextInternal;
pub use crate::subresultants_qq_zz::amv::SubresultantsQqZzAmvContext;
pub(crate) use crate::subresultants_qq_zz::amv::SubresultantsQqZzAmvContextInternal;
pub use crate::subresultants_qq_zz::matrices::SubresultantsQqZzMatricesContext;
pub(crate) use crate::subresultants_qq_zz::matrices::SubresultantsQqZzMatricesContextInternal;
pub use crate::subresultants_qq_zz::sturm::SubresultantsQqZzSturmContext;
pub(crate) use crate::subresultants_qq_zz::sturm::SubresultantsQqZzSturmContextInternal;
pub use crate::subresultants_qq_zz::vv::SubresultantsQqZzVvContext;
pub(crate) use crate::subresultants_qq_zz::vv::SubresultantsQqZzVvContextInternal;
