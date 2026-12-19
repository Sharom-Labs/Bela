//! Supply the differential solver functions to the frozen expression API.

use crate::ode::{self, subscheck, systems};
use bela_solvers::ode_contract::{self, LegacyOde};

pub(super) fn install() {
    ode_contract::install_legacy(LegacyOde {
        order: ode::ode_order,
        homogeneous_order: ode::homogeneous_order,
        classify: |c, eq, func, prep, opts| {
            Ok(ode::classify_ode(c, eq, func, prep, opts, false)?
                .ordered
                .unwrap_or_default())
        },
        infer_function: subscheck::checkodesol_func,
        check_one: ode::checkodesol_one,
        check_system: systems::check::checksysodesol,
    });
}
