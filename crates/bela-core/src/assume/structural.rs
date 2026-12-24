//! Context-free structural queries in the SymPy dialect.
use super::rules::PREREQ;
use super::*;

// The reference queues each row in discriminant order. Prove that property
// when making the masks, rather than silently sorting a future table change.
const PREREQ_MASKS: [u32; NUM_FACTS] = {
    let mut masks = [0; NUM_FACTS];
    let mut i = 0;
    while i < NUM_FACTS {
        let row = PREREQ[i];
        let mut j = 0;
        while j < row.len() {
            assert!(j == 0 || (row[j - 1] as u32) < row[j] as u32);
            masks[i] |= 1u32 << row[j] as u32;
            j += 1;
        }
        i += 1;
    }
    masks
};

pub(super) fn cold(e: &Expr, target: Fact) -> Option<bool> {
    let trips = crate::recursion::trips();
    let kb = Kb(e.fact_cell());
    if kb.load() & SEEDED == 0 {
        retain_queried(e);
        kb.seed(e);
    }
    if let Some(result) = get(kb.load(), target) {
        return result;
    }
    if let Some(crate::Number::Integer(n)) = e.as_number()
        && !matches!(target, Fact::Prime | Fact::Composite)
    {
        // The queue below comes to the test for a prime first, which takes
        // minutes for a large number.
        kb.deduce(&[
            (Fact::Positive, *n > crate::Integer::ZERO),
            (Fact::Zero, n.is_zero()),
            (Fact::Odd, !n.is_even()),
        ]);
        if let Some(result) = kb.known(target) {
            return Some(result);
        }
    }
    if matches!(e.node(), crate::Node::Add(_) | crate::Node::Mul(_))
        && e.args().iter().all(|a| {
            matches!(a.as_number(), Some(crate::Number::Integer(_)))
                || get(a.fact_cell().load(Ordering::Acquire), Fact::Integer) == Some(Some(true))
        })
    {
        kb.deduce(&[(Fact::Integer, true)]);
        if let Some(result) = kb.known(target) {
            return Some(result);
        }
    }

    // A bit per admitted prerequisite. FIFO order is observable through
    // user hooks. Append each new batch in its original row order.
    let mut seen = 1u32 << target as u32;
    let mut queue = [target; NUM_FACTS];
    let (mut head, mut tail) = (0, 1);
    while head < tail {
        let fact = queue[head];
        head += 1;
        if get(kb.load(), fact).is_some() {
            continue;
        }
        let result = handlers::handler(e, fact);
        if trips != crate::recursion::trips()
            || crate::build::deferred_error_pending()
            || crate::build::func::eval_error_pending()
        {
            return None;
        }
        if let Some(Some(value)) = result {
            kb.deduce(&[(fact, value)]);
        }
        if let Some(result) = kb.known(target) {
            return Some(result);
        }
        let mut pending = PREREQ_MASKS[fact as usize] & !seen;
        seen |= pending;
        while pending != 0 {
            queue[tail] = Fact::ALL[pending.trailing_zeros() as usize];
            tail += 1;
            pending &= pending - 1;
        }
    }
    if let Some(result) = get(kb.load(), target) {
        return result;
    }
    kb.tell(target, None);
    None
}
