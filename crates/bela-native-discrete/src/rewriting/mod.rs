//! Shared Knuth–Bendix state. Runtime conversion and callbacks stay outside
//! the state mutex; rule words are owned engine data.
use crate::{NativeError, Result, shared::Shared};
use bela_combinatorics::{
    free_groups::Word,
    rewriting::{RewritingSystem, TOO_MANY_RULES},
};
use bela_core::Error;
pub type State = Shared<RewritingSystem>;
pub fn new(rank: usize, relators: &[Word]) -> Result<State> {
    for w in relators {
        if w.0
            .iter()
            .any(|&(g, e)| g as usize >= rank || e == i64::MIN)
        {
            return Err(Error::InvalidArgument(
                "invalid rewriting relator generator or exponent".into(),
            )
            .into());
        }
    }
    Ok(Shared::with_protocols(
        "RewritingSystem",
        &PROTOCOLS,
        RewritingSystem::new(rank, relators).map_err(error)?,
    ))
}
thread_local! {
    /// The host's error that stopped a search over cosets.
    static STOPPED: std::cell::Cell<Option<Error>> = const { std::cell::Cell::new(None) };
}

/// The host's error, when that is why `e` was returned.
pub(crate) fn stopped_by(e: &bela_combinatorics::Error) -> Option<Error> {
    (e.message == bela_combinatorics::interrupt::INTERRUPTED)
        .then(|| STOPPED.take())
        .flatten()
}

/// Let the host stop the loops of `bela_combinatorics`.
pub fn install_interrupt() {
    bela_combinatorics::interrupt::install(|| match bela_core::interrupt::check() {
        Ok(()) => false,
        Err(e) => {
            STOPPED.set(Some(e));
            true
        }
    });
}

pub fn error(e: bela_combinatorics::Error) -> NativeError {
    use bela_combinatorics::ErrorKind;
    if let Some(stop) = stopped_by(&e) {
        return stop.into();
    }
    if e.message == TOO_MANY_RULES {
        return Error::Runtime(e.message).into();
    }
    if let Some(s) = e.message.strip_prefix("ZeroDivisionError: ") {
        return Error::ZeroDivision(s.into()).into();
    }
    if let Some(s) = e.message.strip_prefix("KeyError: ") {
        return Error::Key(s.into()).into();
    }
    match e.kind {
        ErrorKind::Value => Error::InvalidArgument(e.message),
        ErrorKind::Type => Error::Type(e.message),
        ErrorKind::Index => Error::Index(e.message),
        ErrorKind::NotImplemented => Error::NotImplemented(e.message),
    }
    .into()
}

// prep-N6: identical adapter view metadata, now attached by its owner.
static PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "rewriting",
    c_kind: crate::protocols::SHARED_KIND,
    ..crate::protocols::Protocols::EMPTY
};
