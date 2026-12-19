use super::*;

#[test]
fn partial_taylor_matches_full_integer_horner() {
    let mut checked = 0;
    for wp in [80, 170, 350, 700, 1100, 1700] {
        let mut proposals = vec![];
        for distance in [16, 32, 80, wp - 1] {
            if distance >= wp {
                continue;
            }
            let x: Int = shl(&Int::one(), wp - distance) + 17;
            for x in [x.clone(), -x] {
                if let Some(p) = gamma_small_taylor(&x, wp) {
                    proposals.push((x, p));
                }
            }
        }
        if let Some(p) = gamma_small_taylor(&Int::zero(), wp) {
            proposals.push((Int::zero(), p));
        }
        let (coefficients, cwp) = gamma_taylor_coefficients(wp);
        for (x, proposed) in proposals {
            let mut full = Int::zero();
            for c in &coefficients {
                full = c + shr(&(&x * full), wp);
            }
            assert_eq!(proposed, shr(&full, cwp - wp), "wp={wp}, x={x}");
            checked += 1;
        }
    }
    assert!(
        checked >= 10,
        "exercise both signs and multiple precision buckets"
    );
}
