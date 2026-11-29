mod common;
use common::*;
use pcbs_core::overclock::rules::*;
use pcbs_core::types::{Cpu, Gpu};

fn cpu() -> CpuSpec {
    CpuSpec::from_part(list::<Cpu>("cpu").iter().find(|c| c.id == "CPU_AMD_10").unwrap()).unwrap()
}
fn gpu() -> GpuSpec {
    GpuSpec::from_part(list::<Gpu>("gpu").iter().find(|g| g.id == "GPU_AMD_5").unwrap()).unwrap()
}
fn close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b}")
}

#[test]
fn cpu_voltage_matches_the_game() {
    let c = cpu();
    close(cpu_voltage(&c, 4000.0, 1.1), 1.40, 1e-6);
    close(cpu_voltage(&c, 4100.0, 1.1), 1.45, 1e-6);
    close(cpu_voltage(&c, 4200.0, 1.1), 1.45, 1e-6);
    close(cpu_voltage(&c, 3400.0, 1.1), 1.30, 1e-6);
    close(cpu_voltage(&c, 4000.0, 1.0), 1.50, 1e-6);
    assert!(1.35 + 0.05 < cpu_required_voltage(&c, 4000.0, 1.1)); // 1.35 V crashed
}

#[test]
fn gpu_voltage_matches_the_game() {
    let g = gpu();
    assert_eq!(gpu_voltage(&g, 1800.0, 1900.0, 1.1), 119.0); // 119 passed, 115 crashed
    assert_eq!(gpu_voltage(&g, 1725.0, 1750.0, 1.1), 100.0);
}

#[test]
fn temperatures_match_measurements() {
    let (c, g) = (cpu(), gpu());
    let cf = cooler_factor(105.0, false);
    for (mhz, measured) in [(3400.0, 63.45), (4000.0, 86.49), (4100.0, 90.36), (4200.0, 94.48)] {
        close(cpu_temp(&c, mhz, 1.1, cf), measured, 0.4);
    }
    close(gpu_temp(gpu_factor(&g, 1800.0, 1900.0, 1.1)), 79.08, 0.2);
}

#[test]
fn power_and_unusable_parts() {
    close(cpu_power(&cpu(), 3400.0, 1.1), 65.0, 0.01);
    close(gpu_power(&gpu(), 0.0), 225.0, 0.01);
    close(board_power("Mini-ITX") + ram_power(16.0, 2.0), 40.0, 0.01);
    let mut part = list::<Cpu>("cpu").remove(0);
    part.frequency = Default::default();
    assert!(CpuSpec::from_part(&part).is_none());
}

#[test]
fn a_gpu_without_clocks_gives_no_prediction() {
    let mut part = list::<Gpu>("gpu").remove(0);
    part.gpu_max_clock = Default::default();
    assert!(GpuSpec::from_part(&part).is_none());
}
