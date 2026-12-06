mod common;
use common::*;
use dc_cli::bench::{run_episode, Mode};
use dc_core::Decision;
use dc_gen::Scenario;

fn run_all(s: Scenario, seeds: u64) {
    let d = tmp(&format!("m1_{}", s.name()));
    for mode in [Mode::Report, Mode::All] {
        for seed in 1..=seeds {
            let (r, v) = run_episode(&d, seed, s, mode).unwrap();
            schema_validate(&v);
            assert!(!r.wrong_repair, "WRONG REPAIR {:?}", r);
            assert!(r.ok, "{} seed {seed} mode {:?}: expected {:?} got {:?}: {}", s.name(), mode, r.expected, r.got, r.diagnosis);
            if r.got == Decision::Repair {
                assert_eq!(r.table_equal, Some(true), "repaired table != truth table: {:?}", r);
            }
            if s == Scenario::D9 {
                assert!(r.diagnosis.contains("93/100"), "D9 diagnosis must name the 0.93 factor: {}", r.diagnosis);
            }
        }
    }
}

macro_rules! scen_test {
    ($name:ident, $s:expr) => {
        #[test]
        fn $name() {
            run_all($s, 5)
        }
    };
}
scen_test!(d0_clean, Scenario::D0);
scen_test!(d1_rename, Scenario::D1);
scen_test!(d2_unit, Scenario::D2);
scen_test!(d3_ce_be, Scenario::D3);
scen_test!(d4_recode, Scenario::D4);
scen_test!(d5_sentinel, Scenario::D5);
scen_test!(d6_swap, Scenario::D6);
scen_test!(d7_drop, Scenario::D7);
scen_test!(d8_rename_unit, Scenario::D8);
scen_test!(d9_gross_net, Scenario::D9);
scen_test!(h1_price_up, Scenario::H1);
scen_test!(h2_volume_up, Scenario::H2);
// out-of-algebra and envelope cases (not part of the 12)
scen_test!(x_h1u_uniform_up8, Scenario::H1u);
scen_test!(x_o1_power, Scenario::O1);
scen_test!(x_o2_group_scale, Scenario::O2);
scen_test!(x_o3_row_tax, Scenario::O3);
scen_test!(x_o4_mixed_regime, Scenario::O4);
scen_test!(x_rv0_revisions_no_history, Scenario::RV0);
scen_test!(x_rv1_revisions_history, Scenario::RV1);
scen_test!(x_rv2_unit_and_revisions, Scenario::RV2);
