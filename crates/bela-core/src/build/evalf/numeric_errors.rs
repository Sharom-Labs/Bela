//! The existing numeric error-to-kernel-error policy, shared by adapters.
use bela_mp::mpf::{MpError, MpResult};

pub fn numeric_result<T>(result: MpResult<T>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            let error = match error {
                MpError::Value("MemoryError") => crate::Error::Memory,
                MpError::Value("RecursionError") => {
                    crate::Error::Unsupported(crate::recursion::RECURSION_MSG.into())
                }
                MpError::Value("NotImplementedError" | "OverflowError" | "TypeError")
                | MpError::ComplexResult => return None,
                MpError::Value(message) => crate::Error::InvalidArgument(message.into()),
                MpError::Type(message) => crate::Error::Type(message.into()),
                MpError::UnboundLocal(message) => crate::Error::UnboundLocal(message.into()),
                MpError::NoConvergence(message) => crate::Error::NoConvergence(message.into()),
                MpError::Memory => crate::Error::Memory,
                MpError::Overflow => crate::Error::Overflow("too many digits in integer".into()),
                MpError::ShiftOverflow => crate::Error::ShiftOverflow,
                MpError::OverflowMessage(message) => crate::Error::Overflow(message.into()),
                MpError::ZeroDivision => crate::Error::ZeroDivision(String::new()),
                MpError::ZeroDivisionMessage(message) => crate::Error::ZeroDivision(message.into()),
            };
            crate::build::defer_error(error);
            None
        }
    }
}
