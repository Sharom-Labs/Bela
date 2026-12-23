//! The extension traits holding this crate's `Context` methods.

// A crate-private trait may be used only in the file that defines it.
#![allow(unused_imports)]

pub use crate::convergence::ConvergenceContext;
pub(crate) use crate::convergence::ConvergenceContextInternal;
pub use crate::delta::DeltaContext;
pub(crate) use crate::delta::DeltaContextInternal;
pub use crate::delta::sum_product::DeltaSumProductContext;
pub use crate::delta::sum_product::DeltaSumProductContextInternal;
pub(crate) use crate::products::ProductsContextInternal;
pub use crate::summations::SummationsContext;
pub(crate) use crate::summations::SummationsContextInternal;
pub(crate) use crate::summations::definite::SummationsDefiniteContext;
pub(crate) use crate::summations::digamma::SummationsDigammaContext;
pub use crate::summations::direct::SummationsDirectContext;
pub(crate) use crate::summations::direct::SummationsDirectContextInternal;
pub(crate) use crate::summations::exceptions::SummationsExceptionsContext;
pub(crate) use crate::summations::harmonic::SummationsHarmonicContext;
pub use crate::summations::hypergeometric::SummationsHypergeometricContext;
pub(crate) use crate::summations::hypergeometric::SummationsHypergeometricContextInternal;
pub use crate::summations::residues::SummationsResiduesContext;
pub use crate::summations::symbolic::SummationsSymbolicContext;
pub(crate) use crate::summations::symbolic::SummationsSymbolicContextInternal;
pub use crate::summations::telescoping::SummationsTelescopingContext;
pub use crate::summations::telescoping::SummationsTelescopingContextInternal;
