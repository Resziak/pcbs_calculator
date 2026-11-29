mod common;
use common::*;
use pcbs_core::compat::{clashes, fits, offered, sockets, Part, Picks, Slot};
use pcbs_core::extra::{self, Ddr};
use pcbs_core::types::*;

fn find<T>(list: &[T], wanted: impl Fn(&T) -> bool) -> &T {
    list.iter().find(|p| wanted(p)).expect("the catalog has such a part")
}

/// The one clash these picks have involves exactly these slots.
fn assert_clash(picks: Picks, slots: &[Slot]) {
    let found = clashes(&picks);
    assert!(found.iter().any(|c| c.slots == slots), "wanted {slots:?}, got {found:?}");
    assert!(!fits(&picks));
}

#[test]
fn nothing_or_a_single_part_always_fits() {
    let c = catalog();
    assert!(fits(&Picks::default()));
    assert!(c.psus.iter().all(|p| fits(&Picks::default().with(Part::Psu(p)))));
    assert!(c.cases.iter().all(|p| fits(&Picks::default().with(Part::Case(p)))));
    assert!(c.motherboards.iter().all(|p| fits(&Picks::default().with(Part::Motherboard(p)))));
}

#[test]
fn sockets_must_match() {
    let c = catalog();
    let cpu = find(&c.cpus, |p| p.cpu_socket.text() == "AM4");
    let am4 = find(&c.motherboards, |m| m.cpu_socket.text() == "AM4");
    let other = find(&c.motherboards, |m| m.cpu_socket.text() == "LGA 1200");
    let base = Picks::default().with(Part::Cpu(cpu));
    assert!(fits(&base.with(Part::Motherboard(am4))));
    assert_clash(base.with(Part::Motherboard(other)), &[Slot::Cpu, Slot::Motherboard]);

    let lists = |cooler: &Cooler, socket: &str| cooler.cpu_socket_list.text().split(',').any(|s| s.trim() == socket);
    let cooler = find(&c.coolers, |p| lists(p, "AM4") && !lists(p, "LGA 1200") && !p.lga_1200.is_true());
    assert!(fits(&base.with(Part::Cooler(cooler))));
    let intel = find(&c.cpus, |p| p.cpu_socket.text() == "LGA 1200");
    assert_clash(Picks::default().with(Part::Cpu(intel)).with(Part::Cooler(cooler)), &[Slot::Cpu, Slot::Cooler]);
    // A cooler is narrowed by the board even before a CPU is picked.
    assert_clash(
        Picks::default().with(Part::Motherboard(other)).with(Part::Cooler(cooler)),
        &[Slot::Cooler, Slot::Motherboard],
    );
}

#[test]
fn memory_generations_must_match() {
    let c = catalog();
    // The pair the Build Maker used to put together.
    let board = find(&c.motherboards, |m| m.id == "Motherboard_ASROCK_26");
    let ram = find(&c.rams, |m| m.id == "RAM_ADATA_36");
    let picks = Picks::default().with(Part::Motherboard(board)).with(Part::Ram(ram));
    assert_clash(picks, &[Slot::Ram, Slot::Motherboard]);

    let only = |ddr: Ddr, other: Ddr| {
        find(&c.cpus, move |p| {
            extra::cpu_supports(&p.id, ddr) == Some(true) && extra::cpu_supports(&p.id, other) == Some(false)
        })
    };
    let (four, five) = (only(Ddr::Four, Ddr::Five), only(Ddr::Five, Ddr::Four));
    assert_clash(Picks::default().with(Part::Cpu(five)).with(Part::Ram(ram)), &[Slot::Cpu, Slot::Ram]);
    assert!(fits(&Picks::default().with(Part::Cpu(four)).with(Part::Ram(ram))));
    let ddr5_board = find(&c.motherboards, |m| {
        extra::board(&m.id).unwrap().ddr == Some(Ddr::Five) && m.cpu_socket == five.cpu_socket
    });
    assert!(fits(&Picks::default().with(Part::Cpu(five)).with(Part::Motherboard(ddr5_board))));
    assert!(clashes(&Picks::default().with(Part::Cpu(four)).with(Part::Motherboard(ddr5_board)))
        .iter()
        .any(|k| k.slots == [Slot::Cpu, Slot::Motherboard]));
}

#[test]
fn board_size_and_dimensions_must_fit_the_case() {
    let c = catalog();
    let big = find(&c.motherboards, |m| m.motherboard_size.text() == "E-ATX");
    let small = find(&c.cases, |p| !p.motherboard_size.text().contains("E-ATX") && !p.e_atx.is_true());
    assert_clash(
        Picks::default().with(Part::Motherboard(big)).with(Part::Case(small)),
        &[Slot::Motherboard, Slot::Case],
    );

    // A board of an accepted size class that is still too large for the case.
    let (board, case) = c
        .motherboards
        .iter()
        .flat_map(|m| c.cases.iter().map(move |p| (m, p)))
        .find(|(m, p)| {
            let listed = p.motherboard_size.text().split(',').any(|s| s.trim() == m.motherboard_size.text());
            let size = extra::board(&m.id).unwrap().size_mm.unwrap();
            listed
                && extra::case(&p.id).unwrap().max_board_mm.is_some_and(|max| size.0 > max.0 || size.1 > max.1)
                && !extra::case(&p.id).unwrap().excluded.contains(&m.id)
        })
        .expect("some board is too large for a case that takes its size class");
    let picks = Picks::default().with(Part::Motherboard(board)).with(Part::Case(case));
    assert_clash(picks, &[Slot::Motherboard, Slot::Case]);
}

#[test]
fn coolers_cards_and_supplies_must_fit_the_case() {
    let c = catalog();
    let low = find(&c.cases, |p| {
        p.psu_size.text() == "ATX" && p.max_cpu_fan_height.truthy() && p.max_cpu_fan_height.num() < 150.0
    });
    let tall = find(&c.coolers, |p| p.kind.text() == "Air Cooling" && p.height.num() > low.max_cpu_fan_height.num());
    assert_clash(Picks::default().with(Part::Case(low)).with(Part::Cooler(tall)), &[Slot::Cooler, Slot::Case]);

    let case = find(&c.cases, |p| {
        p.psu_size.text() == "ATX" && p.max_gpu_length.truthy() && p.max_gpu_length.num() < 300.0
    });
    let base = Picks::default().with(Part::Case(case));
    let long = find(&c.gpus, |g| g.length.num() > case.max_gpu_length.num());
    assert_clash(base.with(Part::Gpu(long)), &[Slot::Gpu, Slot::Case]);

    let sfx = find(&c.psus, |p| p.size.text() == "SFX");
    assert_clash(base.with(Part::Psu(sfx)), &[Slot::Psu, Slot::Case]);

    let short = find(&c.cases, |p| {
        p.psu_size.text() == "ATX" && p.max_psu_length.num() > 0.0 && p.max_psu_length.num() < 180.0
    });
    let deep = find(&c.psus, |p| {
        p.size.text() == "ATX" && extra::psu_length(&p.id).unwrap() > short.max_psu_length.num()
    });
    assert_clash(Picks::default().with(Part::Case(short)).with(Part::Psu(deep)), &[Slot::Psu, Slot::Case]);
}

#[test]
fn the_games_special_case_rules() {
    let c = catalog();
    let data = |p: &Case| extra::case(&p.id).unwrap();

    let strict = find(&c.cases, |p| !data(p).allows_non_modular);
    let fixed = find(&c.psus, |p| p.modularity.text() == "None" && p.size == strict.psu_size);
    assert_clash(Picks::default().with(Part::Case(strict)).with(Part::Psu(fixed)), &[Slot::Psu, Slot::Case]);

    let radiator = |p: &Cooler| p.size.num() as u32 * extra::cooler_fans(&p.id).unwrap_or(0);
    let small = find(&c.cases, |p| !data(p).radiators.is_empty() && !data(p).radiators.contains(&360));
    let water = find(&c.coolers, |p| p.kind.text() == "Water Cooling" && radiator(p) == 360);
    assert_clash(Picks::default().with(Part::Case(small)).with(Part::Cooler(water)), &[Slot::Cooler, Slot::Case]);

    let (case, board) = c
        .cases
        .iter()
        .find_map(|p| {
            let board = c.motherboards.iter().find(|m| data(p).excluded.contains(&m.id))?;
            Some((p, board))
        })
        .expect("a case excludes a board");
    assert_clash(
        Picks::default().with(Part::Case(case)).with(Part::Motherboard(board)),
        &[Slot::Motherboard, Slot::Case],
    );
}

#[test]
fn a_long_card_and_a_long_supply_can_exclude_each_other() {
    let c = catalog();
    let case = find(&c.cases, |p| p.id == "Case_InWin_11"); // card over 280 mm with supply over 170 mm
    let long = find(&c.gpus, |g| {
        !g.needs_loop() && g.length.num() > 280.0 && g.length.num() <= case.max_gpu_length.num()
    });
    let short = find(&c.gpus, |g| g.length.num() > 0.0 && g.length.num() <= 280.0);
    let limit = |p: &Psu| extra::psu_length(&p.id).unwrap();
    let deep = find(&c.psus, |p| {
        p.size == case.psu_size && limit(p) > 170.0 && limit(p) <= case.max_psu_length.num()
    });
    let base = Picks::default().with(Part::Case(case)).with(Part::Psu(deep));
    assert_clash(base.with(Part::Gpu(long)), &[Slot::Gpu, Slot::Psu, Slot::Case]);
    assert!(!clashes(&base.with(Part::Gpu(short)))
        .iter()
        .any(|k| k.slots == [Slot::Gpu, Slot::Psu, Slot::Case]));
}

#[test]
fn m2_drives_need_a_slot() {
    let c = catalog();
    let board = find(&c.motherboards, |m| !extra::board(&m.id).unwrap().m2);
    let m2 = find(&c.storage, |s| s.kind.text() == "M2");
    let ssd = find(&c.storage, |s| s.kind.text() == "SSD");
    let base = Picks::default().with(Part::Motherboard(board));
    assert_clash(base.with(Part::Storage(m2)), &[Slot::Storage, Slot::Motherboard]);
    assert!(fits(&base.with(Part::Storage(ssd))));
}

#[test]
fn two_cards_need_a_board_that_links_them() {
    let c = catalog();
    let gpu = find(&c.gpus, |g| g.manufacturer == "NVIDIA" && pcbs_core::rules::supports_sli(g));
    let board = find(&c.motherboards, |m| !m.support_sli.is_true());
    let one = Picks::default().with(Part::Gpu(gpu)).with(Part::Motherboard(board));
    assert!(fits(&one));
    let two = Picks { gpu_qty: 2.0, ..one };
    assert_clash(two, &[Slot::Gpu, Slot::Motherboard]);
}

#[test]
fn the_supply_must_cover_the_picked_parts() {
    let c = catalog();
    let weak = find(&c.psus, |p| p.wattage.num() <= 500.0);
    let cpu = find(&c.cpus, |p| p.wattage.num() >= 100.0);
    let gpu = find(&c.gpus, |g| {
        g.wattage.num() >= 300.0 && cpu.wattage.num() + g.wattage.num() * 2.0 > weak.wattage.num()
    });
    let picks = Picks::default().with(Part::Psu(weak)).with(Part::Cpu(cpu)).with(Part::Gpu(gpu));
    assert!(clashes(&Picks { gpu_qty: 2.0, ..picks })
        .iter()
        .any(|k| k.slots == [Slot::Psu, Slot::Cpu, Slot::Gpu]));
    let strong = find(&c.psus, |p| p.wattage.num() >= 1500.0);
    assert!(fits(&Picks {
        gpu_qty: 2.0,
        ..picks.with(Part::Psu(strong))
    }));
}

#[test]
fn offered_ignores_clashes_between_other_picks() {
    let c = catalog();
    let cpu = find(&c.cpus, |p| p.cpu_socket.text() == "AM4");
    let board = find(&c.motherboards, |m| m.cpu_socket.text() == "LGA 1200");
    let ssd = find(&c.storage, |s| s.kind.text() == "SSD");
    let clashing = Picks::default().with(Part::Cpu(cpu)).with(Part::Motherboard(board));
    assert!(offered(clashing, Part::Storage(ssd)));
    let am4 = find(&c.motherboards, |m| m.cpu_socket.text() == "AM4");
    // The slot being offered is replaced, not added to.
    assert!(offered(clashing, Part::Motherboard(am4)));
    assert!(!offered(clashing, Part::Motherboard(board)));
}

#[test]
fn socket_choices_come_from_the_games_parts() {
    let new = sockets(&catalog());
    for socket in ["AM4", "AM5", "LGA 1700", "LGA 1851"] {
        assert!(new.iter().any(|s| s == socket), "{socket}");
    }
}

#[test]
fn each_clash_is_named_after_its_parts() {
    let c = catalog();
    let board = find(&c.motherboards, |m| m.id == "Motherboard_ASROCK_26");
    let ram = find(&c.rams, |m| m.id == "RAM_ADATA_36");
    let picks = Picks::default().with(Part::Motherboard(board)).with(Part::Ram(ram));
    let name = |m: &str, p: &str| format!("{m} {p}");
    let wanted = format!("{} + {}", name(&ram.manufacturer, &ram.part_name), name(&board.manufacturer, &board.part_name));
    assert_eq!(pcbs_core::compat::clash_names(&picks), vec![wanted]);
}

/// A card's maker is not its chip: an ASUS GeForce links over SLI, not CrossFire.
#[test]
fn linking_follows_the_chip_not_the_card_maker() {
    let c = catalog();
    let board = find(&c.motherboards, |m| m.support_crossfire.is_true() && !m.support_sli.is_true());
    let linkable = |chip: &'static str| {
        find(&c.gpus, move |g| {
            g.manufacturer == "ASUS" && g.chipset.text().contains(chip) && pcbs_core::rules::supports_sli(g)
        })
    };
    let two = |gpu| Picks {
        gpu_qty: 2.0,
        ..Picks::default().with(Part::Gpu(gpu)).with(Part::Motherboard(board))
    };
    assert_clash(two(linkable("GeForce")), &[Slot::Gpu, Slot::Motherboard]);
    assert!(fits(&two(find(&c.gpus, |g| g.manufacturer != "AMD"
        && g.chipset.text().contains("Radeon")
        && pcbs_core::rules::supports_sli(g)))));
}
