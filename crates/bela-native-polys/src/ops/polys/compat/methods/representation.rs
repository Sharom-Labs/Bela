use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

ipoly!(IP_DMP_LC, "dmp_LC", "!p", Lower, [pos("f", Ty::Any)]);
ipoly!(IP_DMP_DEGREE, "dmp_degree", "#p", Raw, [pos("f", Ty::Any)]);
ipoly!(IP_DMP_L1_NORM, "dmp_l1_norm", "p", Raw, [pos("f", Ty::Any)]);
ipoly!(
    IP_DMP_L2_NORM_SQUARED,
    "dmp_l2_norm_squared",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(IP_DMP_LIFT, "dmp_lift", "p", Ground, [pos("f", Ty::Any)]);
ipoly!(
    IP_DMP_MAX_NORM,
    "dmp_max_norm",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(IP_DUP_LC, "dup_LC", "p", Raw, [pos("f", Ty::Any)]);
ipoly!(IP_DUP_DEGREE, "dup_degree", "#p", Raw, [pos("f", Ty::Any)]);
ipoly!(IP_DUP_L1_NORM, "dup_l1_norm", "p", Raw, [pos("f", Ty::Any)]);
ipoly!(
    IP_DUP_L2_NORM_SQUARED,
    "dup_l2_norm_squared",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_MAX_NORM,
    "dup_max_norm",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(IP_DMP_TC, "dmp_TC", "!p", Lower, [pos("f", Ty::Any)]);
ipoly!(
    IP_DMP_DEGREE_IN,
    "dmp_degree_in",
    "#p-",
    Raw,
    [pos("f", Ty::Any), pos("j", Ty::Any)]
);
ipoly!(
    IP_DMP_GROUND_LC,
    "dmp_ground_LC",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_GROUND_TC,
    "dmp_ground_TC",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(IP_DMP_NORM, "dmp_norm", "p", Ground, [pos("f", Ty::Any)]);
ipoly!(IP_DUP_TC, "dup_TC", "p", Raw, [pos("f", Ty::Any)]);
