use super::{GAP, LAST, checkpoint};
use crate::generate::lehmer;

#[test]
#[ignore = "slow independent checkpoint and Lehmer counts"]
fn checkpoints_match_independent_counts() {
    // Published inclusive counts pi(10^k), e.g. OEIS A006880.
    for (x, count) in [
        (1_000_000, 78_498),
        (10_000_000, 664_579),
        (100_000_000, 5_761_455),
        (1_000_000_000, 50_847_534),
        (10_000_000_000, 455_052_511),
    ] {
        assert_eq!(checkpoint((x / GAP) as usize), count);
    }
    let mut state = 0xc6c3_75b8_7899_4099u64;
    for _ in 0..24 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let index = (state % LAST as u64 + 1) as usize;
        assert_eq!(checkpoint(index), lehmer::count(index as u64 * GAP));
    }
    for (x, count) in [
        (100_000_000_000, 4_118_054_813),
        (1_000_000_000_000, 37_607_912_018),
        (10_000_000_000_000, 346_065_536_839),
    ] {
        assert_eq!(lehmer::count(x), count);
    }
}
