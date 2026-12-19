//! The extension traits holding this crate's `Context` methods.

// A crate-private trait may be used only in the file that defines it.
#![allow(unused_imports)]

pub use crate::collect::CollectContext;
pub(crate) use crate::collect::CollectContextInternal;
pub use crate::equals::EqualsContext;
pub(crate) use crate::equals::EqualsContextInternal;
pub use crate::equals::constant::EqualsConstantContext;
pub use crate::equals::constant::EqualsConstantContextInternal;
pub use crate::equals::full::EqualsFullContext;
pub(crate) use crate::equals::full::EqualsFullContextInternal;
pub use crate::equals::interval_witness::EqualsIntervalWitnessContext;
pub(crate) use crate::equals::interval_witness::EqualsIntervalWitnessContextInternal;
pub use crate::equals::rational_witness::EqualsRationalWitnessContext;
pub use crate::equals::surds::EqualsSurdsContextInternal;
pub use crate::factor::FactorContext;
pub(crate) use crate::factor::FactorContextInternal;
pub use crate::factor_nc::FactorNcContext;
pub(crate) use crate::factor_nc::FactorNcContextInternal;
pub use crate::fu::FuContext;
pub(crate) use crate::fu::FuContextInternal;
pub use crate::fu::angle_rules::FuAngleRulesContextInternal;
pub(crate) use crate::fu::factorization::FuFactorizationContextInternal;
pub(crate) use crate::fu::power_rules::FuPowerRulesContextInternal;
pub(crate) use crate::fu::product_rules::FuProductRulesContextInternal;
pub use crate::fu::reciprocal_rules::FuReciprocalRulesContextInternal;
pub(crate) use crate::fu::sum_rules::FuSumRulesContextInternal;
pub(crate) use crate::fu::tangent_rules::FuTangentRulesContextInternal;
pub use crate::fu::trig_matching::FuTrigMatchingContext;
pub use crate::fu::trig_matching::FuTrigMatchingContextInternal;
pub use crate::fu::trig_split_filter::FuTrigSplitFilterContextInternal;
pub use crate::gammasimp::GammasimpContext;
pub(crate) use crate::gammasimp::GammasimpContextInternal;
pub use crate::hyperexpand::HyperexpandContext;
pub(crate) use crate::hyperexpand::HyperexpandContextInternal;
pub use crate::hyperexpand::expand::HyperexpandExpandContext;
pub use crate::hyperexpand::expand::HyperexpandExpandContextInternal;
pub use crate::hyperexpand::expand_cases::HyperexpandExpandCasesContext;
pub use crate::hyperexpand::expand_cases::HyperexpandExpandCasesContextInternal;
pub use crate::hyperexpand::formulae::HyperexpandFormulaeContextInternal;
pub use crate::hyperexpand::hyperrep::HyperexpandHyperrepContext;
pub use crate::hyperexpand::hyperrep::HyperexpandHyperrepContextInternal;
pub use crate::hyperexpand::lerchphi::HyperexpandLerchphiContext;
pub use crate::hyperexpand::lookup::HyperexpandLookupContext;
pub use crate::hyperexpand::lookup::HyperexpandLookupContextInternal;
pub use crate::hyperexpand::meijer::HyperexpandMeijerContext;
pub(crate) use crate::hyperexpand::meijer::HyperexpandMeijerContextInternal;
pub use crate::hyperexpand::ops::HyperexpandOpsContext;
pub use crate::hyperexpand::ops::HyperexpandOpsContextInternal;
pub use crate::hyperexpand::plan::HyperexpandPlanContext;
pub(crate) use crate::hyperexpand::plan::HyperexpandPlanContextInternal;
pub use crate::hyperexpand::polar::HyperexpandPolarContext;
pub(crate) use crate::hyperexpand::polar::HyperexpandPolarContextInternal;
pub use crate::kroneckersimp::KroneckersimpContext;
pub(crate) use crate::kroneckersimp::KroneckersimpContextInternal;
pub use crate::logcombine::LogcombineContext;
pub(crate) use crate::logcombine::LogcombineContextInternal;
pub use crate::nc_simplify::NcSimplifyContext;
pub(crate) use crate::nc_simplify::NcSimplifyContextInternal;
pub use crate::nsimplify::NsimplifyContext;
pub(crate) use crate::nsimplify::NsimplifyContextInternal;
pub use crate::powsimp::PowsimpContext;
pub(crate) use crate::powsimp::PowsimpContextInternal;
pub use crate::pwintervals::PwintervalsContext;
pub(crate) use crate::pwintervals::PwintervalsContextInternal;
pub(crate) use crate::pwsimp::PwsimpContextInternal;
pub use crate::radsimp::RadsimpContext;
pub(crate) use crate::radsimp::RadsimpContextInternal;
pub use crate::relsimp::RelsimpContext;
pub(crate) use crate::relsimp::RelsimpContextInternal;
pub use crate::separatevars::SeparatevarsContext;
pub(crate) use crate::separatevars::SeparatevarsContextInternal;
pub use crate::simplify::SimplifyContext;
pub(crate) use crate::simplify::SimplifyContextInternal;
pub use crate::simplify::bessel::SimplifyBesselContext;
pub(crate) use crate::simplify::bessel::SimplifyBesselContextInternal;
pub use crate::simplify::floating::SimplifyFloatingContext;
pub(crate) use crate::simplify::floating::SimplifyFloatingContextInternal;
pub use crate::simplify::inverses::SimplifyInversesContext;
pub use crate::simplify::normalization::SimplifyNormalizationContext;
pub(crate) use crate::simplify::pipeline::SimplifyPipelineContextInternal;
pub use crate::sumsimp::SumsimpContext;
pub(crate) use crate::sumsimp::SumsimpContextInternal;
pub use crate::trigsimp::TrigsimpContext;
pub(crate) use crate::trigsimp::TrigsimpContextInternal;
pub use crate::trigsimp_groebner::TrigsimpGroebnerContext;
pub(crate) use crate::trigsimp_groebner::TrigsimpGroebnerContextInternal;
pub use crate::trigsimp_old::TrigsimpOldContext;
pub(crate) use crate::trigsimp_old::TrigsimpOldContextInternal;

#[allow(unused_imports)]
pub(crate) use crate::trace_dispatch::*;

#[allow(unused_imports)]
pub(crate) use crate::traces::TraceRecursion;
