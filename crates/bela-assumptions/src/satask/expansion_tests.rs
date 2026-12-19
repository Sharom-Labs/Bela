use super::*;
use crate::predicate::Pred;
#[test]
fn iteration_limit_is_post_step_and_default_keeps_fixed_point() -> Result<()> {
    let c = Context::new();
    let product = c.mul([c.symbol("x"), c.symbol("y")])?;
    let prop = c.assume_cnf(&c.q(Pred::Zero, &[product]))?;
    let empty = Cnf::default();
    let bounded = |limit| c.all_relevant_facts_bounded(&prop, &empty, &empty, true, limit);
    let zero = bounded(Some(0))?;
    let one = bounded(Some(1))?;
    assert_eq!(zero.symbols, one.symbols);
    assert_eq!(zero.data, one.data);
    let two = bounded(Some(2))?;
    assert!(two.data.len() > one.data.len());
    let fixed = c.all_relevant_facts(&prop, &empty, &empty, true)?;
    assert_eq!(fixed.symbols, bounded(None)?.symbols);
    assert_eq!(fixed.data, bounded(Some(10))?.data);
    Ok(())
}
