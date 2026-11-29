mod common;
use common::*;
use pcbs_core::extra::{self, Ddr};
use pcbs_core::js::{js_min, Js};
use pcbs_core::rules::{is_locked, supports_sli};
use pcbs_core::scoring::*;
use pcbs_core::types::*;

fn cpu(id: &str) -> Cpu {
    list::<Cpu>("cpu").into_iter().find(|p| p.id == id).unwrap()
}

fn gpu(id: &str) -> Gpu {
    list::<Gpu>("gpu").into_iter().find(|p| p.id == id).unwrap()
}

/// The game's tables list their own scores; the formulas have to arrive at the same ones.
/// A few rows were not updated by the game's authors when they changed coefficients.
fn agree(pairs: impl Iterator<Item = (String, f64, f64)>, at_least: usize) {
    let all: Vec<_> = pairs.filter(|(_, listed, _)| *listed > 0.0).collect();
    let wrong: Vec<_> = all.iter().filter(|(_, listed, ours)| (listed - ours).abs() > 2.0).collect();
    println!("{} of {} differ: {:?}", wrong.len(), all.len(), &wrong[..wrong.len().min(8)]);
    assert!(all.len() >= at_least, "only {} compared", all.len());
    assert!(
        wrong.len() * 20 <= all.len(),
        "{} of {} differ: {:?}",
        wrong.len(),
        all.len(),
        &wrong[..wrong.len().min(8)]
    );
}

#[test]
fn graphics_scores_match_the_games_own_columns() {
    let gpus = list::<Gpu>("gpu");
    let ordinary = || gpus.iter().filter(|g| !g.needs_loop());
    agree(
        ordinary().map(|g| (g.id.clone(), g.single_gpu_graphics_score.num_or(0.0), calc_gpu_score(g, None, None, None))),
        200,
    );
    agree(
        ordinary().map(|g| {
            (
                g.id.clone(),
                g.oc_single_gpu_score.num_or(0.0),
                calc_gpu_score(g, g.gpu_max_clock.opt(), g.gpu_max_mem_clock.opt(), None),
            )
        }),
        200,
    );
    agree(
        ordinary()
            .filter(|g| supports_sli(g))
            .map(|g| (g.id.clone(), g.double_gpu_graphics_score.num_or(0.0), calc_gpu_score(g, None, None, Some(2.0)))),
        50,
    );
}

#[test]
fn cpu_scores_match_the_games_own_column() {
    let rams = list::<Ram>("ram");
    let pairs: Vec<_> = list::<Cpu>("cpu")
        .into_iter()
        .map(|c| {
            // The column is worked out with every channel filled, at the CPU's default speed.
            let figures = extra::cpu_memory(&c.id)[0];
            let ram = rams.iter().find(|r| extra::ram_ddr(&r.id) == figures.ddr).unwrap();
            let channels = c.max_memory_channels.num();
            let ours = calc_cpu_score(&c, ram, channels, None, Some(figures.default_speed));
            (c.id.clone(), c.basic_cpu_score.num_or(0.0), ours)
        })
        .collect();
    agree(pairs.into_iter(), 150);
}

#[test]
fn each_memory_generation_has_its_own_figures() {
    let c = cpu("CPU_Intel_91");
    let rams = list::<Ram>("ram");
    let of = |kind: Ddr| rams.iter().find(|r| extra::ram_ddr(&r.id) == Some(kind)).unwrap();
    let at = |ram: &Ram| calc_cpu_score(&c, ram, 2.0, None, Some(4800.0));
    assert_ne!(at(of(Ddr::Four)), at(of(Ddr::Five)));
}

#[test]
fn memory_defaults_to_the_slowest_of_stick_cpu_and_board() {
    let c = cpu("CPU_AMD_10"); // Ryzen 5 1400: 2666 by default
    let ram = list::<Ram>("ram").into_iter().find(|r| r.id == "RAM_ThermalTake_02").unwrap(); // 3600
    assert_eq!(default_ram_speed(&c, &ram, None), 2666.0);
    let mut board = list::<Motherboard>("motherboard").remove(0);
    board.default_memory_speed = Js::Num(2133.0);
    assert_eq!(default_ram_speed(&c, &ram, Some(&board)), 2133.0);
}

#[test]
fn time_spy_extreme_ignores_a_cpu_overclock_and_adjusts_the_graphics_score() {
    let ram = list::<Ram>("ram").remove(0);
    let c = cpu("CPU_AMD_10");
    let tse = |mhz| calc_cpu_score_benchmark(&c, &ram, 2.0, TestMode::TimespyExtreme, Some(mhz), None);
    assert_eq!(tse(3400.0), tse(4000.0));
    assert!(calc_cpu_score(&c, &ram, 2.0, Some(4000.0), None) > calc_cpu_score(&c, &ram, 2.0, None, None));

    let mut g = gpu("GPU_AMD_5");
    let plain = calc_gpu_score_benchmark(&g, TestMode::TimespyExtreme, None, None, None);
    let standard = calc_gpu_score(&g, None, None, None);
    assert!((plain - standard / 2.0653).abs() <= 1.0, "{plain} {standard}");
    g.tse_adjustment = Js::Str("1.5".into());
    assert_eq!(calc_gpu_score_benchmark(&g, TestMode::TimespyExtreme, None, None, None), (plain * 1.5).trunc());
}

#[test]
fn port_royal_and_speedway_count_a_second_card_as_the_game_does() {
    let mut g = gpu("GPU_AMD_5");
    g.double_gpu_graphics_score = Js::Num(1.0);
    for (name, value) in [("core", "0"), ("mem", "0"), ("sum", "50.9")] {
        let field = match name {
            "core" => (&mut g.pr_single_core_clock_multiplier, &mut g.speedway_core_clock_coefficient),
            "mem" => (&mut g.pr_single_mem_clock_multiplier, &mut g.speedway_memory_clock_coefficient),
            _ => (&mut g.pr_single_benchmark_adjustment, &mut g.speedway_constant),
        };
        (*field.0, *field.1) = (Js::Str(value.into()), Js::Str(value.into()));
    }
    (g.allow_port_royal, g.allow_speedway) = (Js::Bool(true), Js::Bool(true));
    let score = |mode, cards| calc_gpu_score_benchmark(&g, mode, None, None, Some(cards));
    // 50.9 fps: Port Royal drops the fraction first, then adds 7%.
    assert_eq!(score(TestMode::PortRoyal, 1.0), (50.0 * 216.0 * 1.07f32).trunc() as f64);
    // 1.96 times the frames with two cards: 99.76, so 99.
    assert_eq!(score(TestMode::PortRoyal, 2.0), (99.0 * 216.0 * 1.07f32).trunc() as f64);
    assert_eq!(score(TestMode::Speedway, 1.0), 5090.0);
    assert_eq!(score(TestMode::Speedway, 2.0), 5090.0);
}

#[test]
fn the_total_weighs_cpu_and_graphics() {
    assert_eq!(calc_total_score(0.0, 500.0), 500.0);
    assert_eq!(calc_total_score(500.0, 0.0), 500.0);
    assert_eq!(calc_total_score(10000.0, 10000.0), 10000.0);
    assert_eq!(calc_total_score(5000.0, 20000.0), (1.0f32 / (0.15 / 5000.0 + 0.85 / 20000.0)).trunc() as f64);
}

#[test]
fn level_locks() {
    let js = |n: f64| Js::Num(n);
    assert!(!is_locked(&js(3.0), &js(50.0), 4.0, 0.0));
    assert!(is_locked(&js(5.0), &js(0.0), 4.0, 99.0));
    assert!(is_locked(&js(4.0), &js(50.0), 4.0, 49.0));
    assert!(!is_locked(&js(4.0), &js(50.0), 4.0, 50.0));
}

#[test]
fn js_coercion() {
    assert_eq!(Js::Str("".into()).num(), 0.0);
    assert!(Js::Missing.num().is_nan());
    assert!(Js::Str("false".into()).truthy());
    assert!(js_min(1.0, f64::NAN).is_nan());
}

#[test]
fn odd_part_does_not_panic() {
    let gpu: Gpu = serde_json::from_str(r#"{"id":"x","part_name":"p","manufacturer":"m"}"#).unwrap();
    assert!(!supports_sli(&gpu));
    assert_eq!(calc_gpu_score(&gpu, None, None, Some(2.0)), 0.0);
}

#[test]
fn each_rank_starts_exactly_at_its_tier() {
    use pcbs_core::types::Rank;
    assert_eq!(get_rank(f64::NAN), Rank::Budget);
    for pair in TIERS.windows(2) {
        assert_eq!(get_rank(pair[1].0 - 1.0), pair[0].1);
        assert_eq!(get_rank(pair[1].0), pair[1].1);
    }
}
