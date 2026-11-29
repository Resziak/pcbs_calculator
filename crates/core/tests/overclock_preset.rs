mod common;
use common::*;
use pcbs_core::overclock::preset::*;
use pcbs_core::overclock::rules::*;
use pcbs_core::types::*;
use serde::de::DeserializeOwned;

fn part<T: DeserializeOwned + Clone>(table: &str, id: &str, key: impl Fn(&T) -> &str) -> T {
    list::<T>(table).into_iter().find(|p| key(p) == id).unwrap_or_else(|| panic!("{id}"))
}

struct Parts {
    cpu: Cpu,
    gpu: Gpu,
    ram: Ram,
    motherboard: Motherboard,
    cooler: Cooler,
    psu: Psu,
    storage: StorageDrive,
    case: Case,
}

fn parts() -> Parts {
    Parts {
        cpu: part("cpu", "CPU_AMD_10", |p: &Cpu| &p.id),
        gpu: part("gpu", "GPU_AMD_5", |p: &Gpu| &p.id),
        ram: part("ram", "RAM_ThermalTake_02", |p: &Ram| &p.id),
        motherboard: part("motherboard", "Motherboard_ASUS_23", |p: &Motherboard| &p.id),
        cooler: part("coolers", "Air_Cooler_bequiet_14", |p: &Cooler| &p.id),
        psu: part("psu", "PSU_Cooler_Master_23", |p: &Psu| &p.id),
        storage: part("storage", "M2_ADATA_2", |p: &StorageDrive| &p.id),
        case: part("cases", "Case_OBT_6", |p: &Case| &p.id),
    }
}

impl Parts {
    fn rig(&self, mode: Mode) -> Rig<'_> {
        Rig {
            mode,
            cpu: &self.cpu,
            gpu: &self.gpu,
            ram: &self.ram,
            sticks: 2.0,
            motherboard: &self.motherboard,
            cooler: &self.cooler,
            psu: &self.psu,
            storage: &self.storage,
            case: &self.case,
        }
    }
}

fn spec() -> CpuSpec {
    CpuSpec::from_part(&parts().cpu).unwrap()
}

#[test]
fn free_build_preset_for_the_test_rig() {
    let parts = parts();
    let p = preset(&parts.rig(Mode::FreeBuild));
    let c = p.cpu.unwrap();
    assert_eq!((c.mhz, c.limit), (4175.0, Limit::Temperature));
    assert!((c.voltage - 1.45).abs() < 1e-6 && c.temp <= 94.0);
    let g = p.gpu.unwrap();
    assert_eq!((g.core, g.mem, g.voltage), (1971.0, 2077.0, 148.0));
    assert_eq!((p.ram.mhz, p.ram.timings), (3600.0, "17-19-19-69"));
    assert!(p.checked && !p.low_headroom);
    assert!((p.watts - 561.0).abs() < 3.0, "{}", p.watts);
}

#[test]
fn career_preset_assumes_the_worst_chip() {
    let parts = parts();
    let p = preset(&parts.rig(Mode::Career));
    let c = p.cpu.unwrap();
    assert_eq!(c.mhz, 3850.0);
    assert!((c.voltage - 1.45).abs() < 1e-6);
    let g = p.gpu.unwrap();
    assert!((1795.0..=1800.0).contains(&g.core) && g.voltage <= 150.0);
    assert!(!p.checked);
}

#[test]
fn board_that_cannot_overclock_keeps_stock() {
    let mut parts = parts();
    parts.motherboard.can_overclock = pcbs_core::js::Js::Bool(false);
    let c = preset(&parts.rig(Mode::FreeBuild)).cpu.unwrap();
    assert_eq!((c.mhz, c.limit), (3400.0, Limit::Board));
    assert!((c.voltage - 1.30).abs() < 1e-6);
}

#[test]
fn locked_cpu_keeps_stock() {
    let mut parts = parts();
    parts.cpu.can_overclock = pcbs_core::js::Js::Bool(false);
    let c = preset(&parts.rig(Mode::FreeBuild)).cpu.unwrap();
    assert_eq!((c.mhz, c.limit), (3400.0, Limit::NotOverclockable));
}

#[test]
fn weak_cooler_is_reported_not_downclocked() {
    let c = cpu_best(&spec(), 1.1, 0.0, f64::INFINITY, 0.0);
    assert_eq!((c.mhz, c.limit), (3400.0, Limit::TooHotAtStock));
}

#[test]
fn cooler_without_airflow_data_gives_no_cpu_prediction() {
    let mut parts = parts();
    parts.cooler.air_flow = Default::default();
    let p = preset(&parts.rig(Mode::FreeBuild));
    assert!(p.cpu.is_none());
    assert!(p.watts.is_finite());
}

#[test]
fn power_follows_the_settings_given() {
    let parts = parts();
    let rig = parts.rig(Mode::FreeBuild);
    let p = preset(&rig);
    let (c, g) = (p.cpu.unwrap(), p.gpu.unwrap());
    let spec_gpu = GpuSpec::from_part(&parts.gpu).unwrap();
    let factor = gpu_factor(&spec_gpu, g.core, g.mem, 1.1);
    assert!((power(&rig, c.mhz, factor, 1.1) - p.watts).abs() < 1e-9);
    assert!(power(&rig, 3400.0, 0.0, 1.1) < p.watts);
}

/// i9-10900K: only 50 MHz of headroom, so one 100 MHz step already passes the chip's maximum.
#[test]
fn locked_board_stays_stock_even_when_voltage_would_stop_first() {
    let mut parts = parts();
    parts.cpu = part("cpu", "CPU_Intel_63", |p: &Cpu| &p.id);
    parts.motherboard.can_overclock = pcbs_core::js::Js::Bool(false);
    parts.cooler.air_flow = pcbs_core::js::Js::Num(700.0); // cool enough that heat is not the reason
    for mode in [Mode::Career, Mode::FreeBuild] {
        let c = preset(&parts.rig(mode)).cpu.unwrap();
        assert_eq!((c.mhz, c.limit), (parts.cpu.frequency.num(), Limit::Board), "{mode:?}");
    }
}

#[test]
fn ram_held_back_by_the_board_says_so() {
    let mut parts = parts();
    let p = preset(&parts.rig(Mode::FreeBuild)).ram;
    assert_eq!((p.mhz, p.rated), (3600.0, 3600.0));
    parts.motherboard.max_memory_speed = pcbs_core::js::Js::Num(3200.0);
    let p = preset(&parts.rig(Mode::FreeBuild)).ram;
    assert_eq!((p.mhz, p.rated), (3200.0, 3600.0));
}
