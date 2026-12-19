use super::*;

// ---------------------------------------------------------------------------
// Numbers

pub(super) fn number(n: &Number, f: Fact) -> R {
    match n {
        Number::Integer(i) => match f {
            Fact::Positive => Some(Some(n.is_positive())),
            Fact::Zero => Some(Some(i.is_zero())),
            Fact::Odd => Some(Some(!i.is_even())),
            Fact::Prime => Some(Some(is_prime(i))),
            Fact::Composite => Some(Some(*i > Integer::ONE && !is_prime(i))),
            _ => None,
        },
        Number::Rational(_) => match f {
            Fact::Positive => Some(Some(n.is_positive())),
            Fact::Zero => Some(Some(false)),
            _ => None,
        },
        Number::Float(x) => match f {
            Fact::ExtendedNegative | Fact::Negative => Some(Some(x.is_negative())),
            Fact::ExtendedPositive | Fact::Positive => Some(Some(!x.is_negative() && !x.is_zero())),
            Fact::Finite => Some(Some(true)),
            Fact::Infinite => Some(Some(false)),
            Fact::Integer => {
                if x.is_zero() {
                    Some(Some(true))
                } else if !x.is_integer_valued() {
                    Some(Some(false))
                } else {
                    Some(None)
                }
            }
            Fact::Zero => Some(Some(x.is_zero())),
            _ => None,
        },
    }
}

/// `isprime(n)`.
fn is_prime(n: &Integer) -> bool {
    bela_ntheory::isprime(&n.to_big())
}
