//! Legacy sets registrations, in their original contiguous groups.

use crate::op::Op;
use crate::ops::{imageset, sets, sets_concrete4, sets_more4};

pub(super) const GROUP_0: &[&Op] = &[&sets::RANGE_BOOL];

pub(super) const GROUP_1: &[&Op] = &[
    &sets::INTERVAL_NEW,
    &sets::INTERVAL_OPEN,
    &sets::INTERVAL_LOPEN,
    &sets::INTERVAL_ROPEN,
];

pub(super) const GROUP_2: &[&Op] = &[
    &sets::SET_INTERSECT,
    &sets::SET_UNION,
    &sets::SET_INTERSECTION,
    &sets::SET_COMPLEMENT,
    &sets::SET_SYMMETRIC_DIFFERENCE,
    &sets::SET_IS_DISJOINT,
    &sets::SET_ISDISJOINT,
    &sets::SET_IS_SUBSET,
    &sets::SET_ISSUBSET,
    &sets::SET_IS_PROPER_SUBSET,
    &sets::SET_IS_SUPERSET,
    &sets::SET_ISSUPERSET,
    &sets::SET_IS_PROPER_SUPERSET,
    &sets::SET_CONTAINS,
    &sets::SET_POWERSET,
    &sets::UNION_IS_SUBSET,
    &sets::INTERVAL_AS_RELATIONAL,
    &sets::FINITESET_AS_RELATIONAL,
    &sets::UNION_AS_RELATIONAL,
    &sets::INTERSECTION_AS_RELATIONAL,
    &sets::COMPLEMENT_AS_RELATIONAL,
    &sets::SYMMETRICDIFFERENCE_AS_RELATIONAL,
    &sets::INTEGERS_AS_RELATIONAL,
    &sets::NATURALS_AS_RELATIONAL,
    &sets::RANGE_AS_RELATIONAL,
    &sets::CONDITIONSET_AS_RELATIONAL,
    &sets::EMPTYSET_AS_RELATIONAL,
    &sets::UNIVERSALSET_AS_RELATIONAL,
    &sets::PRODUCTSET_AS_RELATIONAL,
    &sets::CONTAINS_AS_SET,
    &imageset::IMAGESET,
];

pub(super) const GROUP_3: &[&Op] = &[
    &sets_concrete4::ACCUM_NEW,
    &sets_concrete4::B0,
    &sets_concrete4::B1,
    &sets_concrete4::B2,
    &sets_concrete4::B3,
    &sets_concrete4::B4,
    &sets_concrete4::B5,
    &sets_concrete4::B6,
    &sets_concrete4::B7,
    &sets_concrete4::B8,
    &sets_concrete4::B9,
    &sets_concrete4::B10,
    &sets_concrete4::B11,
    &sets_concrete4::B12,
    &sets_concrete4::B13,
    &sets_concrete4::B14,
    &sets_concrete4::B15,
    &sets_concrete4::B16,
    &sets_concrete4::B17,
    &sets_concrete4::B18,
    &sets_concrete4::B19,
    &sets_concrete4::B20,
    &sets_concrete4::B22,
    &sets_concrete4::B23,
    &sets_concrete4::B25,
    &sets_concrete4::B26,
    &sets_concrete4::B27,
    &sets_concrete4::B28,
    &sets_concrete4::B29,
];

pub(super) const GROUP_4: &[&Op] = &[&sets_more4::INVERTIBLE];
