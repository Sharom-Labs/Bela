use super::super::facts::Universe;
use super::*;
use bela_core::expr::Context;

#[test]
fn tautological_pivot_parents_cannot_fabricate_empty_clauses() {
    let expression = Context::new().symbol("x");
    let universe = Universe::new([expression.clone()]);
    let subject = universe.subject(&expression).unwrap();
    let positive = Literal::new(subject, Defined, P);
    let negative = positive.flipped();
    let tautology = BTreeSet::from([positive, negative]);
    let unit = BTreeSet::from([positive]);
    assert_eq!(
        resolve(&tautology, &unit, positive.atom),
        Err(CheckError::InvalidPivot)
    );
    assert_eq!(
        resolve(&unit, &tautology, positive.atom),
        Err(CheckError::InvalidPivot)
    );
    assert_eq!(
        resolve(&tautology, &tautology, positive.atom),
        Err(CheckError::InvalidPivot)
    );
    assert_eq!(
        resolve(&unit, &unit, positive.atom),
        Err(CheckError::InvalidPivot)
    );
}
