mod common;
use common::*;
use pcbs_core::overclock::preset::{cpu_best, gpu_best, Limit};
use pcbs_core::overclock::rules::*;
use pcbs_core::overclock::tune::*;
use pcbs_core::types::{Cpu, Gpu};

fn spec() -> CpuSpec {
    CpuSpec::from_part(list::<Cpu>("cpu").iter().find(|c| c.id == "CPU_AMD_10").unwrap()).unwrap()
}
fn gpu() -> GpuSpec {
    GpuSpec::from_part(list::<Gpu>("gpu").iter().find(|g| g.id == "GPU_AMD_5").unwrap()).unwrap()
}
fn cf() -> f64 {
    cooler_factor(105.0, false)
}

#[test]
fn free_build_starts_at_the_preset_and_steps_down_after_a_crash() {
    let mut t = Tune::new(Mode::FreeBuild);
    let first = next_cpu(&t, &spec(), cf());
    assert_eq!(first.mhz, 4175.0);
    report_cpu(&mut t, &spec(), cf(), &first, Report::Crashed);
    let second = next_cpu(&t, &spec(), cf());
    assert!(second.mhz < first.mhz);
}

#[test]
fn career_reports_narrow_the_lottery() {
    let mut t = Tune::new(Mode::Career);
    assert_eq!((t.low, t.high), (1.0, 1.081));
    let a = next_cpu(&t, &spec(), cf());
    report_cpu(&mut t, &spec(), cf(), &a, Report::Passed);
    assert_eq!(t.best.unwrap().clock, a.mhz);
    let b = next_cpu(&t, &spec(), cf());
    assert!(b.mhz > a.mhz);
    let mut passed = t.clone();
    report_cpu(&mut passed, &spec(), cf(), &b, Report::Passed);
    assert!(passed.low > 1.0);
    report_cpu(&mut t, &spec(), cf(), &b, Report::Crashed);
    let c = next_cpu(&t, &spec(), cf());
    assert!(c.mhz != b.mhz || c.voltage != b.voltage);
    assert!(t.low <= t.high);
}

#[test]
fn repeated_crashes_never_suggest_the_same_setting() {
    for mode in [Mode::FreeBuild, Mode::Career] {
        let mut t = Tune::new(mode);
        for _ in 0..6 {
            let a = next_cpu(&t, &spec(), cf());
            report_cpu(&mut t, &spec(), cf(), &a, Report::Crashed);
            let b = next_cpu(&t, &spec(), cf());
            assert!((a.mhz, a.voltage) != (b.mhz, b.voltage), "{mode:?} {a:?}");
            let g = next_gpu(&t, &gpu());
            let mut other = t.clone();
            report_gpu(&mut other, &gpu(), &g, Report::Crashed);
            let h = next_gpu(&other, &gpu());
            assert!((g.core, g.mem, g.voltage) != (h.core, h.mem, h.voltage), "{mode:?} {g:?}");
        }
    }
}

#[test]
fn reported_temperature_corrects_the_prediction() {
    let mut t = Tune::new(Mode::FreeBuild);
    let a = next_cpu(&t, &spec(), cf());
    report_cpu(&mut t, &spec(), cf(), &a, Report::TooHot(Some(a.temp + 5.0)));
    assert!((t.temp_offset - 5.0).abs() < 1e-9);
    assert!(next_cpu(&t, &spec(), cf()).mhz < a.mhz);
}

#[test]
fn an_absurd_temperature_is_treated_as_not_given() {
    let mut t = Tune::new(Mode::FreeBuild);
    let a = next_cpu(&t, &spec(), cf());
    report_cpu(&mut t, &spec(), cf(), &a, Report::TooHot(Some(900.0)));
    assert_eq!(t.temp_offset, 0.0);
    assert!(next_cpu(&t, &spec(), cf()).mhz < a.mhz);
}

#[test]
fn saves_round_trip_and_damaged_ones_are_ignored() {
    let mut t = Tune::new(Mode::Career);
    let a = next_cpu(&t, &spec(), cf());
    report_cpu(&mut t, &spec(), cf(), &a, Report::Passed);
    let saved = serde_json::to_string(&t).unwrap();
    assert_eq!(Tune::load(Some(&saved), Mode::Career), t);
    for bad in [None, Some("{"), Some(r#"{"low":9,"high":1,"temp_offset":0,"ceiling":null,"best":null}"#)] {
        assert_eq!(Tune::load(bad, Mode::Career), Tune::new(Mode::Career));
    }
}

#[test]
fn career_starts_at_the_simple_result_and_only_a_pass_goes_beyond_it() {
    let safe = cpu_best(&spec(), 1.0, cf(), f64::INFINITY, 0.0);
    let safe_gpu = gpu_best(&gpu(), 1.0, f64::INFINITY, 0.0);
    let mut t = Tune::new(Mode::Career);
    assert_eq!(next_cpu(&t, &spec(), cf()), safe);
    assert_eq!(next_gpu(&t, &gpu()), safe_gpu);
    report_cpu(&mut t, &spec(), cf(), &safe, Report::Crashed);
    let after = next_cpu(&t, &spec(), cf());
    assert!(after.mhz < safe.mhz, "{after:?}");
    // Still no riskier than the worst chip needs.
    assert!(after.voltage >= cpu_voltage(&spec(), after.mhz, 1.0) - 1e-9);
}

#[test]
fn a_clock_held_back_by_reports_says_so_and_not_the_cooler() {
    let mut t = Tune::new(Mode::FreeBuild);
    let first = next_cpu(&t, &spec(), cf());
    report_cpu(&mut t, &spec(), cf(), &first, Report::Crashed);
    assert_eq!(next_cpu(&t, &spec(), cf()).limit, Limit::Tested);

    let mut t = Tune::new(Mode::FreeBuild);
    let first = next_gpu(&t, &gpu());
    report_gpu(&mut t, &gpu(), &first, Report::Crashed);
    assert_eq!(next_gpu(&t, &gpu()).limit, Limit::Tested);
    // Crashes all the way down to stock must not blame the cooler.
    t.ceiling = Some(gpu().base_core - 10.0);
    let g = next_gpu(&t, &gpu());
    assert_eq!((g.core, g.limit), (gpu().base_core, Limit::Tested));
    t.ceiling = Some(spec().base - 25.0);
    let c = next_cpu(&t, &spec(), cf());
    assert_eq!((c.mhz, c.limit), (spec().base, Limit::Tested));
}

#[test]
fn too_hot_always_lowers_the_suggestion() {
    // A reading barely above the prediction, still under the limit.
    let mut t = Tune::new(Mode::FreeBuild);
    let a = next_cpu(&t, &spec(), cf());
    report_cpu(&mut t, &spec(), cf(), &a, Report::TooHot(Some(a.temp + 0.1)));
    assert!(next_cpu(&t, &spec(), cf()).mhz < a.mhz);
    let g = next_gpu(&t, &gpu());
    report_gpu(&mut t, &gpu(), &g, Report::TooHot(Some(g.temp - 5.0)));
    assert!(next_gpu(&t, &gpu()).core < g.core);
}
