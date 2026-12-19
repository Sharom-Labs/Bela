//! The dense operations that run the factorization algorithms themselves,
//! over the shared dense argument conversions.

use bela_native_polys::dfn;
use bela_native_polys::ops::polys::dense::{
    IntoVal, coefs_in, dmp_in, map_items, perr, reversion, usize_arg,
};

pub mod factor;
mod factor_entry;
