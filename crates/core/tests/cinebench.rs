mod common;
use common::*;
use pcbs_core::cinebench::{estimate, score, Cinebench, Target};
use pcbs_core::types::*;

fn cpu(id: &str) -> Cpu {
    catalog().cpus.into_iter().find(|p| p.id == id).unwrap()
}

fn toughram() -> Ram {
    catalog().rams.into_iter().find(|p| p.id == "RAM_ThermalTake_02").unwrap()
}

/// The four results measured in the game on 2026-11-27.
#[test]
fn matches_the_game() {
    for (id, mhz, ram_mhz, multi, single) in [
        ("CPU_AMD_10", 3400.0, 3600.0, 1724.0, 432.0),
        ("CPU_AMD_10", 3400.0, 2666.0, 1690.0, 424.0),
        ("CPU_AMD_10", 4000.0, 3600.0, 2028.0, 509.0),
        ("CPU_AMD_59", 4600.0, 3600.0, 5103.0, 669.0),
    ] {
        assert_eq!(
            score(&cpu(id), &toughram(), mhz, ram_mhz),
            Some(Cinebench { multi, single }),
            "{id} {mhz} {ram_mhz}"
        );
    }
}

#[test]
fn nothing_is_made_up_without_data() {
    let (c, r) = (cpu("CPU_AMD_10"), toughram());
    let mut unknown = c.clone();
    unknown.id = "nope".into();
    assert_eq!(score(&unknown, &r, 3400.0, 3600.0), None);
    assert_eq!(score(&c, &r, 0.0, 3600.0), None);
    assert_eq!(score(&c, &r, 3400.0, 0.0), None);
}

#[test]
fn estimates_use_the_default_memory_speed_and_the_overclock_limit() {
    let (c, r) = (cpu("CPU_AMD_10"), toughram());
    // The R5 1400 runs memory at 2666 by default and reaches 4000 MHz.
    assert_eq!(estimate(&c, &r, false), score(&c, &r, 3400.0, 2666.0));
    assert_eq!(estimate(&c, &r, true), score(&c, &r, 4000.0, 2666.0));
}

#[test]
fn targets_are_named_and_picked_from_a_score() {
    for target in [Target::ThreeDMark, Target::Multi, Target::Single] {
        assert_eq!(Target::parse(target.as_str()), target);
    }
    assert_eq!(Target::parse(""), Target::ThreeDMark);
    let s = Cinebench { multi: 10.0, single: 2.0 };
    assert_eq!((s.of(Target::Multi), s.of(Target::Single)), (10.0, 2.0));
}
