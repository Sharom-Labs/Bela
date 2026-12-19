use bela_ball::{Ball, Dyadic};
use bela_physics::recognition::{Input, Outcome, recognize};

#[test]
fn exact_dyadic_ball_preserves_the_interval() {
    let center = Dyadic::new(1.into(), -1).unwrap();
    let radius = Dyadic::new(1.into(), -45).unwrap();
    let measurement = Ball::new(center, radius).unwrap();
    let Outcome::Candidates(candidates) = recognize(Input::Ball(&measurement)).unwrap() else {
        panic!("expected a candidate in the dyadic interval");
    };
    assert_eq!(candidates[0].expression, "1/2");
    assert_eq!(
        candidates[0].enclosure,
        (
            Dyadic::new(1.into(), -1).unwrap(),
            Dyadic::new(1.into(), -1).unwrap()
        )
    );
    assert!(candidates[0].residual.0.is_zero() && candidates[0].residual.1.is_zero());
}
