//! The extension traits holding this crate's `Context` methods.

// A crate-private trait may be used only in the file that defines it.
#![allow(unused_imports)]

pub use crate::RootContext;
pub(crate) use crate::RootContextInternal;
pub use crate::basis::BasisContext;
pub use crate::basis::add::BasisAddContext;
pub(crate) use crate::basis::add::BasisAddContextInternal;
pub use crate::basis::arith::BasisArithContext;
pub(crate) use crate::basis::arith::BasisArithContextInternal;
pub use crate::basis::mul::BasisMulContext;
pub(crate) use crate::conic_point::ConicPointContextInternal;
pub use crate::coordsys::CoordsysContext;
pub use crate::coordsys::curvilinear::CoordsysCurvilinearContext;
pub(crate) use crate::coordsys::curvilinear::CoordsysCurvilinearContextInternal;
pub use crate::coordsys::relations::CoordsysRelationsContext;
pub(crate) use crate::coordsys::relations::CoordsysRelationsContextInternal;
pub use crate::functions::FunctionsContext;
pub(crate) use crate::functions::FunctionsContextInternal;
pub use crate::hooks::HooksContext;
pub(crate) use crate::hooks::HooksContextInternal;
pub use crate::implicit_region::ImplicitRegionContext;
pub(crate) use crate::implicit_region::ImplicitRegionContextInternal;
pub use crate::operators::OperatorsContext;
pub(crate) use crate::operators::OperatorsContextInternal;
pub use crate::orienters::OrientersContext;
pub(crate) use crate::orienters::OrientersContextInternal;
pub use crate::point::PointContext;
pub use crate::products::ProductsContext;
pub use crate::regions::RegionsContext;
pub(crate) use crate::regions::RegionsContextInternal;
