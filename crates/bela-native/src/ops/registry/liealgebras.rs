//! Legacy liealgebras registrations, in their original contiguous groups.

use crate::op::Op;
use crate::ops::{lie5, lie7, lie8, lie9, lie10, lie11, lie12, lie13};

pub(super) const GROUP_0: &[&Op] = &[
    &lie5::NEW,
    &lie5::CARTAN,
    &lie5::DYNKIN,
    &lie5::TYPEA_CARTAN_MATRIX,
    &lie5::TYPEB_CARTAN_MATRIX,
    &lie5::TYPEC_CARTAN_MATRIX,
    &lie5::TYPED_CARTAN_MATRIX,
    &lie5::TYPEE_CARTAN_MATRIX,
    &lie5::TYPEF_CARTAN_MATRIX,
    &lie5::TYPEG_CARTAN_MATRIX,
    &lie5::TYPEA_DYNKIN_DIAGRAM,
    &lie5::TYPEB_DYNKIN_DIAGRAM,
    &lie5::TYPEC_DYNKIN_DIAGRAM,
    &lie5::TYPED_DYNKIN_DIAGRAM,
    &lie5::TYPEE_DYNKIN_DIAGRAM,
    &lie5::TYPEF_DYNKIN_DIAGRAM,
];

pub(super) const GROUP_1: &[&Op] = &[
    &lie11::ROOT_SPACE,
    &lie11::GENERATORS,
    &lie12::SIMPLE_ROOTS,
    &lie12::ADD_SIMPLE,
    &lie13::A_POSITIVE,
    &lie13::B_POSITIVE,
    &lie13::C_POSITIVE,
    &lie13::D_POSITIVE,
];

pub(super) const GROUP_2: &[&Op] = &[
    &lie10::CARTAN_MATRIX,
    &lie10::DYNKIN_DIAGRAM,
    &lie10::DELETE_DOUBLES,
    &lie9::A_SIMPLE,
    &lie9::B_SIMPLE,
    &lie9::C_SIMPLE,
    &lie9::D_SIMPLE,
    &lie9::E_SIMPLE,
    &lie9::F_SIMPLE,
    &lie9::A_HIGHEST,
    &lie8::A_BASIC,
    &lie8::B_BASIC,
    &lie8::C_BASIC,
    &lie8::D_BASIC,
    &lie8::E_BASIC,
    &lie8::F_BASIC,
    &lie7::RANK,
    &lie7::SERIES,
    &lie7::B_DIMENSION,
    &lie7::C_DIMENSION,
    &lie7::D_DIMENSION,
    &lie7::E_DIMENSION,
    &lie7::F_DIMENSION,
    &lie7::G_DIMENSION,
    &lie7::E_BASIS,
    &lie7::E_ROOTS,
];

pub(super) const GROUP_3: &[&Op] = &[
    &lie5::TYPEG_DYNKIN_DIAGRAM,
    &lie7::G_SIMPLE_ROOT,
    &lie7::A_BASIS,
    &lie7::B_BASIS,
    &lie7::D_BASIS,
    &lie7::B_ROOTS,
    &lie7::C_ROOTS,
    &lie7::G_POSITIVE_ROOTS,
];

pub(super) const GROUP_4: &[&Op] = &[
    &lie7::A_DIMENSION,
    &lie7::A_ROOTS,
    &lie7::D_ROOTS,
    &lie7::C_BASIS,
    &lie7::A_LIE_ALGEBRA,
    &lie7::B_LIE_ALGEBRA,
    &lie7::C_LIE_ALGEBRA,
    &lie7::D_LIE_ALGEBRA,
    &lie7::F_BASIS,
    &lie7::F_ROOTS,
    &lie7::G_BASIS,
    &lie7::G_ROOTS,
];
