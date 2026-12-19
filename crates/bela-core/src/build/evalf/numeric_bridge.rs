//! Generic MP value conversion and stamped numeric error translation.
use super::*;
use bela_mp::special::{self as sp, Num};

pub fn to_num(v: MpNum) -> Num {
    match v {
        MpNum::R(m) => Num::R(m),
        MpNum::C(z) => Num::C(z),
    }
}

pub fn from_num(v: Num) -> MpNum {
    match v {
        Num::R(m) => MpNum::R(m),
        Num::C(z) => MpNum::C(z),
    }
}

impl Context {
    pub fn sp_arg(&self, x: &Expr, prec: i64) -> Option<Num> {
        self.to_mpmath(x, prec, true).map(to_num)
    }

    pub fn sp_args(&self, xs: &[Expr], prec: i64) -> Option<Vec<Num>> {
        xs.iter().map(|x| self.sp_arg(x, prec)).collect()
    }

    pub fn sp_function_args(&self, xs: &[Expr], prec: i64) -> Option<Vec<Num>> {
        self.function_mpmath_args(xs, prec)
            .map(|args| args.into_iter().map(to_num).collect())
    }

    pub fn sp_value(&self, v: bela_mp::MpResult<Num>, prec: i64) -> Option<Expr> {
        if v.as_ref().err() == Some(&sp::MEMORY_ERROR) {
            crate::build::defer_error(crate::Error::Memory);
            return None;
        }
        let value = match v {
            Ok(value) => value,
            Err(error) => {
                use bela_mp::mpf::MpError;
                let error = match error {
                    // These legacy sentinels still denote unavailable native
                    // paths, not concrete argument-check failures.
                    MpError::Value("NotImplementedError" | "OverflowError" | "TypeError")
                    | MpError::ComplexResult => return None,
                    MpError::Value("RecursionError") => {
                        crate::Error::Unsupported(crate::recursion::RECURSION_MSG.into())
                    }
                    MpError::Value(message) => crate::Error::InvalidArgument(message.into()),
                    MpError::Memory => crate::Error::Memory,
                    MpError::Overflow => {
                        crate::Error::Overflow("too many digits in integer".into())
                    }
                    MpError::OverflowMessage(message) => crate::Error::Overflow(message.into()),
                    MpError::ShiftOverflow => crate::Error::ShiftOverflow,
                    MpError::ZeroDivision => crate::Error::ZeroDivision(String::new()),
                    MpError::ZeroDivisionMessage(message) => {
                        crate::Error::ZeroDivision(message.into())
                    }
                    MpError::Type(message) => crate::Error::Type(message.into()),
                    MpError::UnboundLocal(message) => crate::Error::UnboundLocal(message.into()),
                    MpError::NoConvergence(message) => crate::Error::NoConvergence(message.into()),
                };
                crate::build::defer_error(error);
                return None;
            }
        };
        Some(self.mpmath_expr(from_num(value), prec))
    }
}
