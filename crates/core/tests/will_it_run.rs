mod common;
use common::catalog;
use pcbs_core::compat::{clashes, Part, Picks};
use pcbs_core::rules::LevelSettings;
use pcbs_core::scoring::{estimate_cpu_score, estimate_gpu_score};
use pcbs_core::types::{Catalog, TestMode};
use pcbs_core::water::loop_parts;
use pcbs_core::will_it_run::{programs, search, Found, Needs, Outcome, Request, Tier};

fn needs(cpu_score: f64, gpu_score: f64, vram_gb: f64, ram_gb: f64, storage_gb: f64) -> Needs {
    Needs {
        cpu_score,
        gpu_score,
        vram_gb,
        ram_gb,
        storage_gb,
    }
}

fn ask(budget: f64, needs: Needs) -> Request {
    Request {
        budget,
        needs,
        ..Request::default()
    }
}

fn builds(c: &Catalog, r: &Request) -> Vec<Found> {
    match search(c, r) {
        Outcome::Builds(found) => found,
        other => panic!("{other:?}"),
    }
}

fn by_id<'a, T>(list: &'a [T], id: &str, of: impl Fn(&T) -> &str) -> &'a T {
    list.iter().find(|p| of(p) == id).unwrap_or_else(|| panic!("{id}"))
}

/// Every build meets the needs, fits together, is paid for and adds up.
fn check(c: &Catalog, r: &Request, f: &Found) {
    let b = &f.build;
    let cpu = by_id(&c.cpus, &b.cpu.id, |p| &p.id);
    let gpu = by_id(&c.gpus, &b.gpu.id, |p| &p.id);
    let ram = by_id(&c.rams, &b.ram.id, |p| &p.id);
    let board = by_id(&c.motherboards, &b.motherboard.id, |p| &p.id);
    let drive = by_id(&c.storage, &b.storage.id, |p| &p.id);
    let case = by_id(&c.cases, &b.case.id, |p| &p.id);
    let mut picks = Picks {
        gpu_qty: b.gpu_qty,
        sticks: b.ram_qty,
        ..Picks::default()
    }
    .with(Part::Cpu(cpu))
    .with(Part::Gpu(gpu))
    .with(Part::Ram(ram))
    .with(Part::Motherboard(board))
    .with(Part::Psu(by_id(&c.psus, &b.psu.id, |p| &p.id)))
    .with(Part::Storage(drive))
    .with(Part::Case(case));
    if !r.water_loop {
        picks = picks.with(Part::Cooler(by_id(&c.coolers, &b.cooler.id, |p| &p.id)));
        assert!(!gpu.needs_loop() && f.build.loop_parts.is_empty());
    }
    assert!(clashes(&picks).is_empty(), "{:?} {b:?}", clashes(&picks));

    let n = r.needs;
    let cpu_score = estimate_cpu_score(cpu, ram, b.ram_qty, r.cpu_oc, TestMode::Standard);
    let gpu_score = estimate_gpu_score(gpu, b.gpu_qty, r.gpu_oc, TestMode::Standard);
    assert!(cpu_score >= n.cpu_score && gpu_score >= n.gpu_score, "{cpu_score} {gpu_score} {b:?}");
    assert!(gpu.vram_gb.num() >= n.vram_gb, "{b:?}");
    assert!(ram.total_size_gb.num() * b.ram_qty >= n.ram_gb, "{b:?}");
    assert!(drive.size_gb.num() >= n.storage_gb, "{b:?}");

    let parts = b.cpu.price.num()
        + b.gpu.price.num() * b.gpu_qty
        + b.ram.price.num() * b.ram_qty
        + b.motherboard.price.num()
        + b.cooler.price.num()
        + b.psu.price.num()
        + b.case.price.num()
        + b.storage.price.num()
        + f.build.loop_parts.iter().map(|p| p.price.num()).sum::<f64>();
    assert_eq!(parts, b.total_price, "{b:?}");
    assert!(b.total_price <= r.budget, "{b:?}");
}

#[test]
fn the_game_programs_load_and_merge() {
    assert_eq!(programs().len(), 101);
    let of = |name: &str, tier: &str| programs().iter().find(|p| p.name == name && p.tier == tier).unwrap().needs;
    assert_eq!(of("ThorPoint: Valhalla's Blade", "min"), needs(1711.0, 3539.0, 8.0, 8.0, 50.0));
    let both = of("Colorful Chaos Royale", "rec").and(of("ThorPoint: Valhalla's Blade", "min"));
    assert_eq!(both, needs(4685.0, 3539.0, 8.0, 8.0, 66.0));
}

#[test]
fn three_builds_that_run_it_within_budget() {
    let c = catalog();
    let r = ask(3000.0, needs(4000.0, 6000.0, 6.0, 16.0, 500.0));
    let found = builds(&c, &r);
    assert_eq!(
        found.iter().map(|f| f.tier).collect::<Vec<_>>(),
        [Tier::Cheapest, Tier::Middle, Tier::Strongest]
    );
    found.iter().for_each(|f| check(&c, &r, f));
    assert!(found[0].build.total_price <= found[1].build.total_price && found[1].build.total_price <= found[2].build.total_price);
    assert!(found[0].build.total_score <= found[1].build.total_score && found[1].build.total_score <= found[2].build.total_score);
}

#[test]
fn nothing_asked_gives_the_cheapest_computer() {
    let c = catalog();
    let r = ask(100_000.0, Needs::default());
    builds(&c, &r).iter().for_each(|f| check(&c, &r, f));
}

#[test]
fn too_small_a_budget_says_what_it_would_cost() {
    let c = catalog();
    let n = needs(4000.0, 6000.0, 6.0, 16.0, 500.0);
    let Outcome::TooExpensive(price) = search(&c, &ask(100.0, n)) else { panic!() };
    assert_eq!(builds(&c, &ask(price, n))[0].build.total_price, price);
}

#[test]
fn what_nothing_reaches_is_impossible() {
    let c = catalog();
    for n in [
        needs(1e9, 0.0, 0.0, 0.0, 0.0),
        needs(0.0, 0.0, 999.0, 0.0, 0.0),
        needs(0.0, 0.0, 0.0, 9999.0, 0.0),
    ] {
        assert!(matches!(search(&c, &ask(1e9, n)), Outcome::Impossible), "{n:?}");
    }
    for budget in [0.0, f64::NAN] {
        assert!(matches!(search(&c, &ask(budget, Needs::default())), Outcome::Impossible));
    }
}

#[test]
fn large_memory_takes_four_sticks_on_a_board_with_room() {
    let c = catalog();
    let r = ask(100_000.0, needs(0.0, 0.0, 0.0, 128.0, 0.0));
    for f in builds(&c, &r) {
        check(&c, &r, &f);
        assert_eq!(f.build.ram_qty, 4.0);
        assert_ne!(f.build.motherboard.motherboard_size.text(), "Mini-ITX");
    }
}

#[test]
fn filters_and_options_are_honoured() {
    let c = catalog();
    let r = Request {
        cpu_brand: "AMD".into(),
        gpu_brand: "NVIDIA".into(),
        socket: "AM4".into(),
        mobo_size: "S-ATX".into(),
        storage_type: "SSD".into(),
        cpu_oc: true,
        gpu_oc: true,
        ..ask(5000.0, needs(3000.0, 4000.0, 4.0, 8.0, 200.0))
    };
    for f in builds(&c, &r) {
        check(&c, &r, &f);
        let b = &f.build;
        assert_eq!(by_id(&c.cpus, &b.cpu.id, |p| &p.id).cpu_socket.text(), "AM4");
        assert!(by_id(&c.gpus, &b.gpu.id, |p| &p.id).chipset.text().to_lowercase().contains("geforce"));
        assert_eq!(b.motherboard.motherboard_size.text(), "S-ATX");
        assert_eq!(by_id(&c.storage, &b.storage.id, |p| &p.id).kind.text(), "SSD");
        assert!(by_id(&c.motherboards, &b.motherboard.id, |p| &p.id).can_overclock.truthy());
    }
    let intel = Request {
        cpu_brand: "Intel".into(),
        gpu_brand: "AMD".into(),
        ..ask(5000.0, Needs::default())
    };
    for f in builds(&c, &intel) {
        assert!(by_id(&c.gpus, &f.build.gpu.id, |p| &p.id).chipset.text().contains("Radeon"));
    }
}

/// The game spells a few chips "Geforce".
#[test]
fn the_nvidia_filter_ignores_how_the_chip_is_spelled() {
    let mut c = catalog();
    c.gpus.retain(|g| g.chipset.text().starts_with("Geforce"));
    assert!(!c.gpus.is_empty());
    let r = Request {
        gpu_brand: "NVIDIA".into(),
        ..ask(100_000.0, Needs::default())
    };
    builds(&c, &r);
}

#[test]
fn each_option_costs_more_than_the_one_before() {
    let c = catalog();
    let n = needs(8000.0, 15000.0, 8.0, 32.0, 100.0);
    for budget in [889.0, 1200.0, 3000.0] {
        if let Outcome::Builds(found) = search(&c, &ask(budget, n)) {
            assert!(found.windows(2).all(|w| w[0].build.total_price < w[1].build.total_price), "{budget}: {found:?}");
        }
    }
}

#[test]
fn a_second_card_only_when_allowed() {
    let mut c = catalog();
    // The newest cards beat any pair, so leave only cards that can be paired.
    c.gpus.retain(pcbs_core::rules::supports_sli);
    let one = ask(100_000.0, Needs::default());
    assert!(builds(&c, &one).iter().all(|f| f.build.gpu_qty == 1.0));
    let two = Request { sli: true, ..one };
    let found = builds(&c, &two);
    found.iter().for_each(|f| check(&c, &two, f));
    assert_eq!(found.last().unwrap().build.gpu_qty, 2.0);
}

#[test]
fn a_water_loop_is_priced_and_its_radiator_fits() {
    let c = catalog();
    let r = Request {
        water_loop: true,
        ..ask(8000.0, needs(4000.0, 6000.0, 6.0, 16.0, 500.0))
    };
    for f in builds(&c, &r) {
        check(&c, &r, &f);
        let all = loop_parts();
        assert!(all.cpu_blocks.iter().any(|p| p.id == f.build.cooler.id));
        let [radiator, pump, coolant] = &f.build.loop_parts[..] else {
            panic!("{:?}", f.build.loop_parts)
        };
        assert!(all.pumps.iter().any(|p| p.id == pump.id) && all.coolants.iter().any(|p| p.id == coolant.id));
        let size = all.radiators.iter().find(|p| p.id == radiator.id).unwrap().size.num() as u32;
        let fits = &pcbs_core::extra::case(&f.build.case.id).map(|c| c.radiators.clone()).unwrap_or_default();
        assert!(fits.is_empty() || fits.contains(&size), "{size} {fits:?}");
    }
}

#[test]
fn career_level_locks_parts() {
    let c = catalog();
    let level = Some(LevelSettings {
        level: 3.0,
        percent: 0.0,
        is_sandbox: false,
    });
    let r = Request {
        level,
        ..ask(100_000.0, Needs::default())
    };
    for f in builds(&c, &r) {
        let cpu = by_id(&c.cpus, &f.build.cpu.id, |p| &p.id);
        assert!(pcbs_core::rules::available(&cpu.level, &cpu.percent_through, level));
    }
    // Loop parts unlock later than this.
    assert!(matches!(search(&c, &Request { water_loop: true, ..r }), Outcome::Impossible));
}
