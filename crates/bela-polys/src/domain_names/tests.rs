use super::*;

#[test]
fn names() {
    use DomainName as D;
    assert_eq!(parse_domain_name("Z"), Ok(D::Ground("ZZ".into())));
    assert_eq!(parse_domain_name("GF(7)"), Ok(D::Finite(7.into())));
    assert_eq!(parse_domain_name("R_80"), Ok(D::Ground("RR_80".into())));
    assert_eq!(
        parse_domain_name("Q[x, y]"),
        Ok(D::Composite("QQ[]".into(), vec!["x".into(), "y".into()]))
    );
    assert_eq!(
        parse_domain_name("ZZ(x)\n"),
        Ok(D::Composite("ZZ()".into(), vec!["x".into()]))
    );
    assert!(parse_domain_name("XX[x]").is_err());
    assert_eq!(
        split_ring_name("QQ[y][f(x, y), z]"),
        Some(("QQ[y]".into(), vec!["f(x,y)".into(), "z".into()]))
    );
}
