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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Binary {
    Atan2,
    Min,
    Max,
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
        _ => return None,
    })
}

impl Elementary {
    /// Whether the value is real for any argument.
    pub(crate) fn is_real(self) -> bool {
        matches!(self, Self::Abs | Self::Re | Self::Im | Self::Arg)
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
            Self::Im => 0.0,
            Self::Arg if x.is_nan() => x,
            Self::Arg if x < 0.0 => std::f64::consts::PI,
            Self::Arg => 0.0,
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
        }
    }
}

impl Binary {
    pub(crate) fn real(self, a: f64, b: f64) -> f64 {
        match self {
            Self::Atan2 => (a + 0.0).atan2(b + 0.0),
            _ if a.is_nan() || b.is_nan() => f64::NAN,
            Self::Min => a.min(b),
            Self::Max => a.max(b),
        }
    }

    /// These have no value for arguments that aren't real.
    pub(crate) fn complex(self, a: Complex64, b: Complex64) -> Complex64 {
        if a.im == 0.0 && b.im == 0.0 {
            self.real(a.re, b.re).into()
        } else {
            f64::NAN.into()
        }
    }
}
