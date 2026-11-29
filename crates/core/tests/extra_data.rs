mod common;
use common::*;
use pcbs_core::extra::*;
use pcbs_core::types::{Case, Cooler, Cpu, Motherboard, Psu, Ram};

#[test]
fn every_listed_part_has_extra_data() {
    for c in list::<Cpu>("cpu") {
        assert!(
            cpu_extra(&c.id).is_some_and(|e| e.max_voltage > 0.0 && e.dies >= 1.0 && e.thermal_limit > 0.0),
            "{}",
            c.id
        );
    }
    for r in list::<Ram>("ram") {
        assert!(ram_timings(&r.id).is_some(), "{}", r.id);
    }
}

#[test]
fn values_come_from_the_game() {
    let e = cpu_extra("CPU_AMD_10").unwrap(); // Ryzen 5 1400
    assert_eq!((e.max_voltage, e.multiplier_step, e.dies, e.thermal_limit), (1.55, 0.25, 1.0, 95.0));
    assert_eq!(ram_timings("RAM_ThermalTake_02"), Some("17-19-19-69"));
    assert!(is_open_bench("Case_OBT_6"));
    assert!(cpu_extra("nope").is_none());
}

#[test]
fn every_part_has_what_compatibility_and_cinebench_need() {
    for c in list::<Cpu>("cpu") {
        assert!(cinebench(&c.id).is_some(), "{}", c.id);
        assert!(
            cpu_supports(&c.id, Ddr::Four) == Some(true) || cpu_supports(&c.id, Ddr::Five) == Some(true),
            "{}",
            c.id
        );
    }
    for m in list::<Motherboard>("motherboard") {
        assert!(board(&m.id).is_some_and(|b| b.ddr.is_some() && b.size_mm.is_some()), "{}", m.id);
    }
    for r in list::<Ram>("ram") {
        assert!(ram_ddr(&r.id).is_some(), "{}", r.id);
    }
    for p in list::<Psu>("psu") {
        assert!(psu_length(&p.id).is_some(), "{}", p.id);
    }
    for c in list::<Case>("cases") {
        assert!(case(&c.id).is_some(), "{}", c.id);
    }
    for c in list::<Cooler>("coolers") {
        assert!(c.kind.text() != "Water Cooling" || cooler_fans(&c.id).is_some(), "{}", c.id);
    }
}

#[test]
fn counts_match_the_game() {
    let boards = list::<Motherboard>("motherboard");
    assert_eq!(boards.iter().filter(|m| board(&m.id).unwrap().ddr == Some(Ddr::Five)).count(), 37);
    assert_eq!(boards.iter().filter(|m| !board(&m.id).unwrap().m2).count(), 5);
    assert_eq!(list::<Ram>("ram").iter().filter(|r| ram_ddr(&r.id) == Some(Ddr::Five)).count(), 67);
    assert_eq!(list::<Case>("cases").iter().filter(|c| !case(&c.id).unwrap().allows_non_modular).count(), 2);
    assert_eq!(cinebench("CPU_AMD_10"), Some((0.4520588235, 0.748843)));
}
