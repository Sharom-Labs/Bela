//! The `Compound` heads of the second quantization classes (`crate::ext`): each
//! [`SqClass`] as an extension head of family `SECOND_QUANT`, its index the
//! class's discriminant.
#[allow(unused_imports)]
use crate::prelude::*;

use super::SqClass;
use crate::ext::{ExtHead, families::SECOND_QUANT, flags::*};
use crate::{Compound, Expr, Node};

const fn h(c: SqClass, flags: u32) -> Compound {
    Compound::Ext(ExtHead::new(SECOND_QUANT, c as u16, flags))
}

pub const DAGGER: Compound = h(SqClass::Dagger, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const ANTI_SYMMETRIC_TENSOR: Compound =
    h(SqClass::AntiSymmetricTensor, DOIT | FIXED_COMMUTATIVITY);
pub const SQ_OPERATOR: Compound = h(SqClass::SqOperator, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const BOSONIC_OPERATOR: Compound = h(
    SqClass::BosonicOperator,
    DOIT | FIXED_COMMUTATIVITY | MAYBE_NC,
);
pub const ANNIHILATOR: Compound = h(SqClass::Annihilator, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const CREATOR: Compound = h(SqClass::Creator, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const FERMIONIC_OPERATOR: Compound = h(
    SqClass::FermionicOperator,
    DOIT | FIXED_COMMUTATIVITY | MAYBE_NC,
);
pub const ANNIHILATE_BOSON: Compound = h(
    SqClass::AnnihilateBoson,
    DOIT | FIXED_COMMUTATIVITY | MAYBE_NC,
);
pub const CREATE_BOSON: Compound = h(SqClass::CreateBoson, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const ANNIHILATE_FERMION: Compound = h(
    SqClass::AnnihilateFermion,
    DOIT | FIXED_COMMUTATIVITY | MAYBE_NC,
);
pub const CREATE_FERMION: Compound = h(
    SqClass::CreateFermion,
    DOIT | FIXED_COMMUTATIVITY | MAYBE_NC,
);
pub const FOCK_STATE: Compound = h(SqClass::FockState, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const BOSON_STATE: Compound = h(SqClass::BosonState, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const FERMION_STATE: Compound = h(SqClass::FermionState, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const FOCK_STATE_KET: Compound =
    h(SqClass::FockStateKet, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const FOCK_STATE_BRA: Compound =
    h(SqClass::FockStateBra, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const FOCK_STATE_BOSON_KET: Compound = h(
    SqClass::FockStateBosonKet,
    DOIT | FIXED_COMMUTATIVITY | MAYBE_NC,
);
pub const FOCK_STATE_BOSON_BRA: Compound = h(
    SqClass::FockStateBosonBra,
    DOIT | FIXED_COMMUTATIVITY | MAYBE_NC,
);
pub const FOCK_STATE_FERMION_KET: Compound = h(
    SqClass::FockStateFermionKet,
    DOIT | FIXED_COMMUTATIVITY | MAYBE_NC,
);
pub const FOCK_STATE_FERMION_BRA: Compound = h(
    SqClass::FockStateFermionBra,
    DOIT | FIXED_COMMUTATIVITY | MAYBE_NC,
);
pub const COMMUTATOR: Compound = h(SqClass::Commutator, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const NO: Compound = h(SqClass::NO, DOIT | FIXED_COMMUTATIVITY | MAYBE_NC);
pub const PERMUTATION_OPERATOR: Compound =
    h(SqClass::PermutationOperator, DOIT | FIXED_COMMUTATIVITY);

impl SqClass {
    /// Every class, by discriminant.
    pub const ALL_CLASSES: [SqClass; 23] = [
        SqClass::Dagger,
        SqClass::AntiSymmetricTensor,
        SqClass::SqOperator,
        SqClass::BosonicOperator,
        SqClass::Annihilator,
        SqClass::Creator,
        SqClass::FermionicOperator,
        SqClass::AnnihilateBoson,
        SqClass::CreateBoson,
        SqClass::AnnihilateFermion,
        SqClass::CreateFermion,
        SqClass::FockState,
        SqClass::BosonState,
        SqClass::FermionState,
        SqClass::FockStateKet,
        SqClass::FockStateBra,
        SqClass::FockStateBosonKet,
        SqClass::FockStateBosonBra,
        SqClass::FockStateFermionKet,
        SqClass::FockStateFermionBra,
        SqClass::Commutator,
        SqClass::NO,
        SqClass::PermutationOperator,
    ];

    /// The class's `Compound` head.
    pub const fn head(self) -> Compound {
        match self {
            SqClass::Dagger => DAGGER,
            SqClass::AntiSymmetricTensor => ANTI_SYMMETRIC_TENSOR,
            SqClass::SqOperator => SQ_OPERATOR,
            SqClass::BosonicOperator => BOSONIC_OPERATOR,
            SqClass::Annihilator => ANNIHILATOR,
            SqClass::Creator => CREATOR,
            SqClass::FermionicOperator => FERMIONIC_OPERATOR,
            SqClass::AnnihilateBoson => ANNIHILATE_BOSON,
            SqClass::CreateBoson => CREATE_BOSON,
            SqClass::AnnihilateFermion => ANNIHILATE_FERMION,
            SqClass::CreateFermion => CREATE_FERMION,
            SqClass::FockState => FOCK_STATE,
            SqClass::BosonState => BOSON_STATE,
            SqClass::FermionState => FERMION_STATE,
            SqClass::FockStateKet => FOCK_STATE_KET,
            SqClass::FockStateBra => FOCK_STATE_BRA,
            SqClass::FockStateBosonKet => FOCK_STATE_BOSON_KET,
            SqClass::FockStateBosonBra => FOCK_STATE_BOSON_BRA,
            SqClass::FockStateFermionKet => FOCK_STATE_FERMION_KET,
            SqClass::FockStateFermionBra => FOCK_STATE_FERMION_BRA,
            SqClass::Commutator => COMMUTATOR,
            SqClass::NO => NO,
            SqClass::PermutationOperator => PERMUTATION_OPERATOR,
        }
    }

    /// The class of a head of this family.
    pub fn of(k: Compound) -> Option<SqClass> {
        match k {
            Compound::Ext(h) if h.family == SECOND_QUANT => {
                Self::ALL_CLASSES.get(usize::from(h.index)).copied()
            }
            _ => None,
        }
    }

    /// The class of `e`'s head, if it is of this family.
    pub fn of_expr(e: &Expr) -> Option<SqClass> {
        match e.node() {
            Node::Compound(k, _) => Self::of(*k),
            _ => None,
        }
    }
}
