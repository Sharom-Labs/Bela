//! Exact exponent arithmetic. Small operations never allocate unless they overflow.

use super::{Exponent, Repr};
use std::ops::*;

macro_rules! binary {
    ($trait:ident, $method:ident, $op:tt, $checked:ident) => {
        impl $trait<&Exponent> for &Exponent {
            type Output = Exponent;
            fn $method(self, rhs: &Exponent) -> Exponent {
                if let (Repr::Small(a), Repr::Small(b)) = (&self.0, &rhs.0) {
                    if let Some(n) = a.$checked(*b) {
                        return n.into();
                    }
                }
                Exponent::from(self.to_big() $op rhs.to_big())
            }
        }
        impl $trait<Exponent> for Exponent {
            type Output = Exponent;
            fn $method(self, rhs: Exponent) -> Exponent { (&self).$method(&rhs) }
        }
        impl $trait<&Exponent> for Exponent {
            type Output = Exponent;
            fn $method(self, rhs: &Exponent) -> Exponent { (&self).$method(rhs) }
        }
        impl $trait<Exponent> for &Exponent {
            type Output = Exponent;
            fn $method(self, rhs: Exponent) -> Exponent { self.$method(&rhs) }
        }
        impl $trait<i64> for Exponent {
            type Output = Exponent;
            fn $method(self, rhs: i64) -> Exponent { (&self).$method(&Exponent::from(rhs)) }
        }
        impl $trait<i64> for &Exponent {
            type Output = Exponent;
            fn $method(self, rhs: i64) -> Exponent { self.$method(&Exponent::from(rhs)) }
        }
        impl $trait<Exponent> for i64 {
            type Output = Exponent;
            fn $method(self, rhs: Exponent) -> Exponent { Exponent::from(self).$method(&rhs) }
        }
        impl $trait<&Exponent> for i64 {
            type Output = Exponent;
            fn $method(self, rhs: &Exponent) -> Exponent { Exponent::from(self).$method(rhs) }
        }
    };
}

binary!(Add, add, +, checked_add);
binary!(Sub, sub, -, checked_sub);
binary!(Mul, mul, *, checked_mul);
binary!(Div, div, /, checked_div);
binary!(Rem, rem, %, checked_rem);

impl Neg for &Exponent {
    type Output = Exponent;
    fn neg(self) -> Exponent {
        if let Repr::Small(n) = &self.0 {
            if let Some(n) = n.checked_neg() {
                return n.into();
            }
        }
        Exponent::from(-self.to_big())
    }
}
impl Neg for Exponent {
    type Output = Exponent;
    fn neg(self) -> Exponent {
        -&self
    }
}

macro_rules! assign {
    ($trait:ident, $method:ident, $op:tt) => {
        impl $trait<Exponent> for Exponent {
            fn $method(&mut self, rhs: Exponent) { *self = &*self $op &rhs; }
        }
        impl $trait<&Exponent> for Exponent {
            fn $method(&mut self, rhs: &Exponent) { *self = &*self $op rhs; }
        }
        impl $trait<i64> for Exponent {
            fn $method(&mut self, rhs: i64) { *self = &*self $op rhs; }
        }
    };
}
assign!(AddAssign, add_assign, +);
assign!(SubAssign, sub_assign, -);
assign!(MulAssign, mul_assign, *);
assign!(DivAssign, div_assign, /);
assign!(RemAssign, rem_assign, %);
