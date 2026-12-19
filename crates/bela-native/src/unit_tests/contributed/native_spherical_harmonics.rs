use super::op_native_function_support::{call, call_error, context, parse};

#[test]
fn test_native_spherical_harmonic() {
    let c = context();
    let (theta, phi) = (c.symbol("theta"), c.symbol("phi"));
    let y = |l: i64, m: i64| {
        let value = call(
            "spherical_harmonic",
            &[],
            &[
                ("degree", c.integer(l)),
                ("order", c.integer(m)),
                ("polar", theta.clone()),
                ("azimuth", phi.clone()),
            ],
        )
        .unwrap();
        c.expand_func(&value, true).unwrap()
    };
    // Condon-Shortley phase: Y_1^1 = -sqrt(3/(8*pi)) sin(theta) exp(i*phi).
    assert_eq!(
        y(1, 1),
        parse("-sqrt(6)*exp(I*phi)*sin(theta)/(4*sqrt(pi))")
    );
    assert_eq!(y(1, 0), parse("sqrt(3)*cos(theta)/(2*sqrt(pi))"));
    let message = call_error("spherical_harmonic", &[c.one(), c.zero()], &[]);
    assert!(message.contains("polar=theta, azimuth=phi"), "{message}");
}
