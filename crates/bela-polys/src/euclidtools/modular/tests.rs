use super::*;
fn z(values: &[i64]) -> Dmp {
    Dmp::L(values.iter().map(|&n| Coef::Int(n.into())).collect())
}
#[test]
fn interpolation_and_unlucky_prime() {
    // f=x+y+2; g=2*x*y+x+3: resultant=-2*y^2-5*y+1.
    let f = Dmp::N(vec![z(&[1]), z(&[1, 2])]);
    let g = Dmp::N(vec![z(&[2, 1]), z(&[3])]);
    assert_eq!(
        dmp_zz_modular_resultant(&f, &g, &5.into(), 1, &Dom::ZZ).unwrap(),
        z(&[-2, 0, 1])
    );
    assert!(
        matches!(dmp_zz_modular_resultant(&f,&g,&2.into(),1,&Dom::ZZ),Err(PolyError::Other(message)) if message=="HomomorphismFailed: no luck")
    );
    assert_eq!(
        dmp_zz_modular_resultant(&z(&[1, 0, -2]), &z(&[1, -1]), &5.into(), 0, &Dom::ZZ).unwrap(),
        z(&[-1])
    );
}
