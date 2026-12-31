//! Elementary functions beyond [`crate::Unary`], for programs of any
//! expression ([`crate::Program::compile_any`]).
use crate::complex;
use bela_core::Func;
use num_complex::Complex64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Elementary {
    Sqrt,
    Asin,
    Acos,
    Atan,
    Asinh,
    Acosh,
    Atanh,
    Abs,
    Sign,
    Floor,
    Ceiling,
    Re,
    Im,
    Conjugate,
    Arg,
    /// The opposite of a truth value.
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Binary {
    Atan2,
    Min,
    Max,
    /// The value at zero is the second argument.
    Heaviside,
    /// The first argument, or NaN if the second is NaN.
    IfKnown,
    // The ones below give truth values: 1, 0, or NaN for undefined, which only
    // an order of numbers that aren't real is. A comparison with NaN is false.
    Less,
    LessEqual,
    Equal,
    Unequal,
    And,
    Or,
    Xor,
}

/// How a function of one argument is computed from others.
pub(crate) enum Form {
    Of(Elementary),
    /// One over the function.
    OneOver(crate::Unary),
    /// The function of one over the argument.
    OfInverse(Elementary),
}

pub(crate) fn form(f: Func) -> Option<Form> {
    use crate::Unary::{Cos, Cosh, Sin, Sinh, Tan, Tanh};
    use Elementary::*;
    Some(match f {
        Func::Asin => Form::Of(Asin),
        Func::Acos => Form::Of(Acos),
        Func::Atan => Form::Of(Atan),
        Func::Asinh => Form::Of(Asinh),
        Func::Acosh => Form::Of(Acosh),
        Func::Atanh => Form::Of(Atanh),
        Func::Abs => Form::Of(Abs),
        Func::Sign => Form::Of(Sign),
        Func::Floor => Form::Of(Floor),
        Func::Ceiling => Form::Of(Ceiling),
        Func::Re => Form::Of(Re),
        Func::Im => Form::Of(Im),
        Func::Conjugate => Form::Of(Conjugate),
        Func::Arg => Form::Of(Arg),
        Func::Cot => Form::OneOver(Tan),
        Func::Sec => Form::OneOver(Cos),
        Func::Csc => Form::OneOver(Sin),
        Func::Coth => Form::OneOver(Tanh),
        Func::Sech => Form::OneOver(Cosh),
        Func::Csch => Form::OneOver(Sinh),
        Func::Acot => Form::OfInverse(Atan),
        Func::Asec => Form::OfInverse(Acos),
        Func::Acsc => Form::OfInverse(Asin),
        Func::Acoth => Form::OfInverse(Atanh),
        Func::Asech => Form::OfInverse(Acosh),
        Func::Acsch => Form::OfInverse(Asinh),
        _ => return None,
    })
}

pub(crate) fn binary(f: Func) -> Option<Binary> {
    Some(match f {
        Func::Atan2 => Binary::Atan2,
        Func::Min => Binary::Min,
        Func::Max => Binary::Max,
        Func::Heaviside => Binary::Heaviside,
        _ => return None,
    })
}

fn truth(value: bool) -> f64 {
    f64::from(u8::from(value))
}

impl Elementary {
    /// Whether the value is real for any argument.
    pub(crate) fn is_real(self) -> bool {
        matches!(
            self,
            Self::Abs | Self::Re | Self::Im | Self::Arg | Self::Not
        )
    }

    /// Whether the value is real for every real argument.
    pub(crate) fn keeps_real(self) -> bool {
        !matches!(
            self,
            Self::Sqrt | Self::Asin | Self::Acos | Self::Acosh | Self::Atanh
        )
    }

    pub(crate) fn real(self, x: f64) -> f64 {
        match self {
            Self::Sqrt => x.sqrt(),
            Self::Asin => x.asin(),
            Self::Acos => x.acos(),
            Self::Atan => x.atan(),
            Self::Asinh => x.asinh(),
            Self::Acosh => x.acosh(),
            Self::Atanh => x.atanh(),
            Self::Abs => x.abs(),
            Self::Sign if x == 0.0 => 0.0,
            Self::Sign if x.is_nan() => x,
            Self::Sign => x.signum(),
            Self::Floor => x.floor(),
            Self::Ceiling => x.ceil(),
            Self::Re | Self::Conjugate => x,
            // NaN can stand for a number that isn't real.
            Self::Im if x.is_nan() => x,
            Self::Im => 0.0,
            Self::Arg if x.is_nan() => x,
            Self::Arg if x < 0.0 => std::f64::consts::PI,
            Self::Arg => 0.0,
            Self::Not if x.is_nan() => x,
            Self::Not => truth(x == 0.0),
        }
    }

    pub(crate) fn complex(self, z: Complex64) -> Complex64 {
        let z = complex::unsigned_zeros(z);
        match self {
            Self::Sqrt => complex::sqrt(z),
            Self::Asin => complex::asin(z),
            Self::Acos => complex::acos(z),
            Self::Atan => complex::atan(z),
            Self::Asinh => complex::asinh(z),
            Self::Acosh => complex::acosh(z),
            Self::Atanh => complex::atanh(z),
            Self::Abs => z.norm().into(),
            Self::Sign if z == Complex64::ZERO => z,
            Self::Sign => z / z.norm(),
            Self::Floor => Complex64::new(z.re.floor(), z.im.floor()),
            Self::Ceiling => Complex64::new(z.re.ceil(), z.im.ceil()),
            Self::Re => z.re.into(),
            Self::Im => z.im.into(),
            Self::Conjugate => z.conj(),
            Self::Arg => z.arg().into(),
            Self::Not if z.is_nan() => z,
            Self::Not => truth(z == Complex64::ZERO).into(),
        }
    }
}

impl Binary {
    pub(crate) fn real(self, a: f64, b: f64) -> f64 {
        match self {
            Self::Atan2 => (a + 0.0).atan2(b + 0.0),
            Self::Less => truth(a < b),
            Self::LessEqual => truth(a <= b),
            Self::Equal => truth(a == b),
            Self::Unequal => truth(a != b),
            Self::And if a == 0.0 || b == 0.0 => 0.0,
            Self::Or if a.abs() > 0.0 || b.abs() > 0.0 => 1.0,
            Self::IfKnown if b.is_nan() => b,
            Self::IfKnown => a,
            Self::Heaviside if a < 0.0 => 0.0,
            Self::Heaviside if a > 0.0 => 1.0,
            _ if a.is_nan() || b.is_nan() => f64::NAN,
            Self::Min => a.min(b),
            Self::Max => a.max(b),
            Self::Heaviside => b,
            Self::And => 1.0,
            Self::Or => 0.0,
            Self::Xor => truth((a == 0.0) != (b == 0.0)),
        }
    }

    /// Orders, `Min`, `Max`, and `Heaviside` have no value for arguments that
    /// aren't real.
    pub(crate) fn complex(self, a: Complex64, b: Complex64) -> Complex64 {
        match self {
            Self::Equal => return truth(a == b).into(),
            Self::Unequal => return truth(a != b).into(),
            Self::Less | Self::LessEqual if a.is_nan() || b.is_nan() => return 0.0.into(),
            Self::IfKnown => return if b.is_nan() { f64::NAN.into() } else { a },
            Self::Atan2 if a.im != 0.0 || b.im != 0.0 => return complex::atan2(a, b),
            _ => {}
        }
        if a.im == 0.0 && b.im == 0.0 {
            self.real(a.re, b.re).into()
        } else {
            f64::NAN.into()
        }
    }
}
