//! Domain class names shared by transports and operation owners.
pub fn domain_class_name(d: &bela_polys::domain::Dom) -> &'static str {
    use bela_polys::{agca::AgcaRing, domain::Dom};
    match d {
        Dom::ZZ => "IntegerRing",
        Dom::QQ => "RationalField",
        Dom::Poly(_) => "PolynomialRing",
        Dom::Frac(_) => "FractionField",
        Dom::ZZ_I => "GaussianIntegerRing",
        Dom::QQ_I => "GaussianRationalField",
        Dom::RR(_) => "RealField",
        Dom::CC(_) => "ComplexField",
        Dom::FF(_) => "FiniteField",
        Dom::Alg(_) => "AlgebraicField",
        Dom::EX(_) => "ExpressionDomain",
        Dom::EXRAW(_) => "ExpressionRawDomain",
        Dom::FinExt(_) => "MonogenicFiniteExtension",
        Dom::Agca(r) => match r.as_ref() {
            AgcaRing::Global(_) => "GlobalPolynomialRing",
            AgcaRing::Local(_) => "GeneralizedPolynomialRing",
            AgcaRing::Frac(_) => "FractionField",
            AgcaRing::Quot(_) => "QuotientRing",
        },
    }
}
