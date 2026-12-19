//! Neutral class identity at subsystem boundaries. No class table lives here.
use super::FamilyId;

/// An owner's stable class index, not the representation head of an instance
/// (a token may, for example, be represented by another owner's matrix head).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClassId {
    pub family: FamilyId,
    pub index: u16,
}
