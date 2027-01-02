mod common;
use pcbs_core::extra::{builtin, Ddr, ExtraData};
use pcbs_core::import::Dataset;
use pcbs_core::js::Js;
use pcbs_core::overclock::rules::CpuSpec;
use pcbs_core::types::is_rgb;

fn row(cells: &[(&str, &str)]) -> String {
    let cells: String = cells.iter().map(|(name, value)| format!("<td div=\"{name}\">{value}</td>")).collect();
    format!("<tr><td div=\"\"></td>{cells}</tr>")
}

fn gpu(id: &str, name: &str, more: &[(&str, &str)]) -> String {
    let mut cells = vec![
        ("Part Type", "GPU"),
        ("ID", id),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", name),
        ("Price", "100"),
    ];
    cells.extend_from_slice(more);
    row(&cells)
}

fn mod_file(rows: &[String]) -> Vec<u8> {
    format!("\u{feff}GPU_Example\r\n<table>\r\n{}\r\n</table>", rows.concat()).into_bytes()
}

#[test]
fn mod_parts_are_added_and_replaced_by_id() {
    let mut data = Dataset::default();
    assert_eq!(
        data.add(&mod_file(&[gpu(
            "GPU_X",
            "Old &amp; slow",
            &[("Double GPU Graphics Score", "0"), ("Percent Through", "1"), ("Component Lighting", "RGB")]
        )])),
        1
    );
    let card = &data.catalog.gpus[0];
    assert_eq!(card.part_name, "Old & slow");
    assert_eq!(card.price, Js::Num(100.0));
    assert_eq!(card.double_gpu_graphics_score, Js::Str("false".into()));
    assert_eq!(card.percent_through, Js::Str("true".into()));
    assert!(is_rgb(&card.lighting));
    assert_eq!(data.add(&mod_file(&[gpu("GPU_X", "New", &[])])), 1);
    assert_eq!(data.catalog.gpus.len(), 1);
    assert_eq!(data.catalog.gpus[0].part_name, "New");
}

#[test]
fn rows_the_game_would_not_sell_are_left_out() {
    let hidden = [("In Shop", "No")];
    let dummy = [("Class", "Dummy")];
    let rows = [
        gpu("a", "A", &hidden),
        gpu("b", "B", &dummy),
        gpu("", "C", &[]),
        row(&[
            ("Part Type", "GPU"),
            ("ID", "d"),
            ("In Game", "Yes"),
            ("Manufacturer", "Acme"),
            ("Part Name", "D"),
            ("Price", ""),
        ]),
        row(&[
            ("Part Type", "Keyboard"),
            ("ID", "e"),
            ("In Game", "Yes"),
            ("Manufacturer", "Acme"),
            ("Part Name", "E"),
            ("Price", "5"),
        ]),
    ];
    assert_eq!(Dataset::default().add(&mod_file(&rows)), 0);
}

#[test]
fn broken_files_give_nothing() {
    for file in [
        &b""[..],
        b"<table><tr><td",
        b"<table><tr></tr></table>",
        &[0xff, 0xfe, 0, 1],
        b"<table><tr><td div=>x</td></tr></table>",
        b"<table><tr><td div=\"></td></tr></table>",
    ] {
        assert_eq!(Dataset::default().add(file), 0);
    }
    assert_eq!(Dataset::default().missing(), Some("CPU"));
}

/// The game's own tables: a header row, binary around them, two rows for a CPU with both memory types.
#[test]
fn game_tables_use_the_header_row() {
    let header = [
        "Part Type",
        "ID",
        "In Game",
        "In Shop",
        "Manufacturer",
        "Part Name",
        "Price",
        "Supported Memory Types",
        "Max Voltage",
        "Number of dies",
        "Thermal Throttling",
        "CB Slope",
        "CB SC Pen",
    ];
    let line = |cells: &[&str]| format!("<tr>\n{}</tr>\n", cells.iter().map(|c| format!("\t<td>{c}</td>\n")).collect::<String>());
    let mut file = vec![0u8, 159, 146, 150];
    let cpu = |memory: &'static str| ["CPU", "CPU_X", "Yes", "Yes", "AMD", "Chip", "50", memory, "1.5", "1", "95", "1.5", "0.9"];
    file.extend(format!("CPU\n<table>\n{}{}{}</table>", line(&header), line(&cpu("DDR5,")), line(&cpu("DDR4,"))).into_bytes());
    let mut data = Dataset::default();
    assert_eq!(data.add(&file), 1);
    assert_eq!(data.catalog.cpus.len(), 1);
    assert_eq!(data.extra.cpu_more["CPU_X"].ddr, [Ddr::Four, Ddr::Five]);
    assert_eq!(data.extra.cpu_more["CPU_X"].cinebench, Some((1.5, 0.9)));
    assert_eq!(data.extra.cpu["CPU_X"].max_voltage, 1.5);
}

#[test]
fn a_dataset_survives_storage() {
    let data = Dataset {
        catalog: common::catalog(),
        extra: builtin(),
    };
    let saved = serde_json::to_string(&data).unwrap();
    let back: Dataset = serde_json::from_str(&saved).unwrap();
    assert_eq!(back.catalog.cpus, data.catalog.cpus);
    assert_eq!(back.catalog.gpus, data.catalog.gpus);
    assert_eq!(back.catalog.coolers, data.catalog.coolers);
    assert_eq!(back.extra, data.extra);
}

#[test]
fn placeholders_and_unwritable_numbers_are_refused() {
    let cooler = |flow: &str| {
        row(&[
            ("Part Type", "Air Cooler"),
            ("ID", "c"),
            ("In Game", "Yes"),
            ("Manufacturer", "Generic"),
            ("Part Name", "Backplate"),
            ("Price", "1"),
            ("Air Flow", flow),
        ])
    };
    assert_eq!(Dataset::default().add(&mod_file(&[cooler("0")])), 0);
    assert_eq!(Dataset::default().add(&mod_file(&[cooler("60")])), 1);
    let board = row(&[
        ("Part Type", "Motherboard"),
        ("ID", "m"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "M"),
        ("Price", "5"),
        ("Dimensions", "1e999,244"),
    ]);
    let mut data = Dataset::default();
    data.add(&mod_file(&[board]));
    assert_eq!(data.extra.board["m"].size_mm, None);
}

/// A mod's clocks must not keep the overclock search running for ever.
#[test]
fn impossible_clocks_get_no_overclock_prediction() {
    let mut cpu = common::catalog().cpus.into_iter().find(|c| c.id == "CPU_AMD_10").unwrap();
    assert!(CpuSpec::from_part(&cpu).is_some());
    for (base, max) in [(4000.0, 3000.0), (3400.0, 1e12), (1e18, 1e18)] {
        (cpu.frequency, cpu.max_freq) = (Js::Num(base), Js::Num(max));
        assert!(CpuSpec::from_part(&cpu).is_none(), "{base} {max}");
    }
}

/// The shipped lists are what the game file holds. After a game update this fails until
/// the `regenerate` example has been run again.
/// PCBS2_ASSETS=<path> cargo test --test import -- --ignored
#[test]
#[ignore = "needs the game file"]
fn the_shipped_parts_are_the_games() {
    let file = std::fs::read(std::env::var("PCBS2_ASSETS").unwrap()).unwrap();
    let mut data = Dataset::default();
    data.add(&file);
    let game = serde_json::to_value(&data.catalog).unwrap();
    let shipped = serde_json::to_value(common::catalog()).unwrap();
    for (list, parts) in shipped.as_object().unwrap() {
        assert!(common::same(parts, &game[list]), "{list} differs from the game");
    }
    // Through the same JSON reader as the shipped file, which may round the last digit.
    let stored = serde_json::to_string(&data.extra).unwrap();
    assert_eq!(serde_json::from_str::<ExtraData>(&stored).unwrap(), builtin());
}

#[test]
fn catalog_lists_and_extra_maps_are_populated_correctly() {
    let mut data = Dataset::default();

    // Test RAM row
    let ram_row = row(&[
        ("Part Type", "RAM"),
        ("ID", "RAM_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Memory"),
        ("Price", "50"),
        ("Total Size (GB)", "8"),
        ("Frequency", "3200"),
        ("Voltage", "1.35"),
        ("Max Speed", "4000"),
        ("Factory Timings", "16-18-18-36"),
        ("Ram Type", "DDR4"),
    ]);

    // Test Motherboard row
    let board_row = row(&[
        ("Part Type", "Motherboard"),
        ("ID", "MB_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Board"),
        ("Price", "100"),
        ("Chipset", "X570"),
        ("CPU Socket", "AM4"),
        ("Motherboard Size", "ATX"),
        ("Default Memory Speed", "3200"),
        ("Max Memory Speed", "4000"),
        ("Support SLI", "No"),
        ("Support Crossfire", "No"),
        ("Can Overclock", "Yes"),
        ("Ram Type", "DDR4"),
        ("Has M.2", "Yes"),
        ("Dimensions", "305,244"),
    ]);

    // Test PSU row
    let psu_row = row(&[
        ("Part Type", "PSU"),
        ("ID", "PSU_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Power Supply"),
        ("Price", "80"),
        ("Wattage", "650"),
        ("Size", "ATX"),
        ("Modularity", "Modular"),
        ("Length", "150"),
    ]);

    // Test Storage rows
    let hdd_row = row(&[
        ("Part Type", "HDD"),
        ("ID", "HDD_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Hard Drive"),
        ("Price", "50"),
        ("Size (GB)", "1000"),
        ("Type", "HDD"),
        ("Speed", "7200"),
    ]);

    let ssd_row = row(&[
        ("Part Type", "SSD"),
        ("ID", "SSD_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Solid State Drive"),
        ("Price", "100"),
        ("Size (GB)", "500"),
        ("Type", "SSD"),
        ("Speed", "5000"),
    ]);

    let m2_row = row(&[
        ("Part Type", "M2"),
        ("ID", "M2_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "M.2 NVMe"),
        ("Price", "75"),
        ("Size (GB)", "250"),
        ("Type", "M2"),
        ("Speed", "3500"),
    ]);

    // Test Case row
    let case_row = row(&[
        ("Part Type", "Case"),
        ("ID", "CASE_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Case"),
        ("Price", "60"),
        ("Case Size", "Mid Tower"),
        ("Motherboard Size", "ATX"),
        ("Max GPU length", "300"),
        ("Max CPU Fan Height", "150"),
        ("Max PSU length", "150"),
        ("PSU size", "ATX"),
        ("Mini-ITX", "No"),
        ("Micro-ATX", "Yes"),
        ("S-ATX", "Yes"),
        ("E-ATX", "Yes"),
        ("XL-ATX", "No"),
        ("Restricted GPU length", "250"),
        ("Restricted PSU with GPU", "100,150"),
        ("Allow Non Modular", "Yes"),
        ("Has Max Mobo Size", "Yes"),
        ("Max Motherboard Size", "305,244"),
        ("Max Radiator Sizes", "120,240"),
        ("Incompatible PC Parts IDs", "CPU_1,MB_1"),
        ("Is Open Bench", "No"),
    ]);

    // Test Cooler row
    let cooler_row = row(&[
        ("Part Type", "Air Cooler"),
        ("ID", "COOLER_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Cooler"),
        ("Price", "30"),
        ("Type", "Air"),
        ("Height", "120"),
        ("Air Flow", "60"),
        ("Size", "150"),
        ("No Fan", "No"),
        ("CPU Socket List", "AM4,LGA 1151 (Coffee Lake)"),
        ("AM4", "Yes"),
        ("AM3+", "No"),
        ("FM2+", "No"),
        ("LGA 1151 (Coffee Lake)", "Yes"),
        ("LGA 1151 (Kaby Lake)", "No"),
        ("LGA 1151 (Skylake)", "No"),
        ("LGA 1200", "No"),
        ("LGA 2011-V3", "No"),
        ("LGA 2066", "No"),
        ("TR4", "No"),
        ("sTRX4", "No"),
        ("Slots", "1"),
    ]);

    // Add all rows
    data.add(&mod_file(&[ram_row, board_row, psu_row, hdd_row, ssd_row, m2_row, case_row, cooler_row]));

    // Verify RAM was added to catalog and extra map
    assert_eq!(data.catalog.rams.len(), 1);
    assert_eq!(data.catalog.rams[0].id, "RAM_1");
    assert_eq!(data.extra.ram.get("RAM_1"), Some(&"16-18-18-36".to_string()));
    assert_eq!(data.extra.ram_ddr.get("RAM_1"), Some(&Ddr::Four));

    // Verify Motherboard was added to catalog and extra map
    assert_eq!(data.catalog.motherboards.len(), 1);
    assert_eq!(data.catalog.motherboards[0].id, "MB_1");
    assert_eq!(data.extra.board.get("MB_1").unwrap().ddr, Some(Ddr::Four));
    assert!(data.extra.board.get("MB_1").unwrap().m2);
    assert_eq!(data.extra.board.get("MB_1").unwrap().size_mm, Some((305.0, 244.0)));

    // Verify PSU was added to catalog and extra map
    assert_eq!(data.catalog.psus.len(), 1);
    assert_eq!(data.catalog.psus[0].id, "PSU_1");
    assert_eq!(data.extra.psu_length.get("PSU_1"), Some(&150.0));

    // Verify Storage was added to catalog
    assert_eq!(data.catalog.storage.len(), 3);
    assert_eq!(data.catalog.storage[0].id, "HDD_1");
    assert_eq!(data.catalog.storage[1].id, "SSD_1");
    assert_eq!(data.catalog.storage[2].id, "M2_1");

    // Verify Case was added to catalog and extra map
    assert_eq!(data.catalog.cases.len(), 1);
    assert_eq!(data.catalog.cases[0].id, "CASE_1");
    let case_extra = data.extra.case.get("CASE_1").unwrap();
    assert!(case_extra.allows_non_modular);
    assert_eq!(case_extra.max_board_mm, Some((305.0, 244.0)));
    assert_eq!(case_extra.radiators, vec![120, 240]);
    assert_eq!(case_extra.gpu_psu_limit, Some((150.0, 100.0)));
    assert_eq!(case_extra.excluded, vec!["CPU_1", "MB_1"]);

    // Verify Cooler was added to catalog and extra map
    assert_eq!(data.catalog.coolers.len(), 1);
    assert_eq!(data.catalog.coolers[0].id, "COOLER_1");
    assert_eq!(data.extra.cooler_fans.get("COOLER_1"), Some(&1));
}

#[test]
fn readding_same_id_removes_old_extra_entry() {
    let mut data = Dataset::default();

    // Add initial RAM entry
    let ram_row = row(&[
        ("Part Type", "RAM"),
        ("ID", "RAM_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Memory"),
        ("Price", "50"),
        ("Total Size (GB)", "8"),
        ("Frequency", "3200"),
        ("Voltage", "1.35"),
        ("Max Speed", "4000"),
        ("Factory Timings", "16-18-18-36"),
        ("Ram Type", "DDR4"),
    ]);

    data.add(&mod_file(&[ram_row]));

    // Verify initial state
    assert_eq!(data.extra.ram.get("RAM_1"), Some(&"16-18-18-36".to_string()));
    assert_eq!(data.extra.ram_ddr.get("RAM_1"), Some(&Ddr::Four));

    // Add RAM entry without optional column (Ram Type)
    let ram_row_no_type = row(&[
        ("Part Type", "RAM"),
        ("ID", "RAM_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Memory"),
        ("Price", "50"),
        ("Total Size (GB)", "8"),
        ("Frequency", "3200"),
        ("Voltage", "1.35"),
        ("Max Speed", "4000"),
        ("Factory Timings", "16-18-18-36"),
    ]);

    data.add(&mod_file(&[ram_row_no_type]));

    // Verify old extra entry was removed
    assert_eq!(data.extra.ram_ddr.get("RAM_1"), None);
}

#[test]
fn pair_parsing_rejects_non_finite_or_non_two_value_cells() {
    let mut data = Dataset::default();

    // Test invalid pair (non-finite)
    let case_row_invalid = row(&[
        ("Part Type", "Case"),
        ("ID", "CASE_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Case"),
        ("Price", "60"),
        ("Case Size", "Mid Tower"),
        ("Motherboard Size", "ATX"),
        ("Max GPU length", "300"),
        ("Max CPU Fan Height", "150"),
        ("Max PSU length", "150"),
        ("PSU size", "ATX"),
        ("Mini-ITX", "No"),
        ("Micro-ATX", "Yes"),
        ("S-ATX", "Yes"),
        ("E-ATX", "Yes"),
        ("XL-ATX", "No"),
        ("Restricted GPU length", "250"),
        ("Restricted PSU with GPU", "100,inf"), // Invalid pair
        ("Allow Non Modular", "Yes"),
        ("Has Max Mobo Size", "Yes"),
        ("Max Motherboard Size", "305,244"),
        ("Max Radiator Sizes", "120,240"),
        ("Incompatible PC Parts IDs", "CPU_1,MB_1"),
        ("Is Open Bench", "No"),
    ]);

    data.add(&mod_file(&[case_row_invalid]));

    // Verify the invalid pair was rejected
    assert_eq!(data.extra.case.get("CASE_1").unwrap().gpu_psu_limit, None);

    // Test invalid pair (single value)
    let case_row_single = row(&[
        ("Part Type", "Case"),
        ("ID", "CASE_2"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Case"),
        ("Price", "60"),
        ("Case Size", "Mid Tower"),
        ("Motherboard Size", "ATX"),
        ("Max GPU length", "300"),
        ("Max CPU Fan Height", "150"),
        ("Max PSU length", "150"),
        ("PSU size", "ATX"),
        ("Mini-ITX", "No"),
        ("Micro-ATX", "Yes"),
        ("S-ATX", "Yes"),
        ("E-ATX", "Yes"),
        ("XL-ATX", "No"),
        ("Restricted GPU length", "250"),
        ("Restricted PSU with GPU", "100"), // Single value
        ("Allow Non Modular", "Yes"),
        ("Has Max Mobo Size", "Yes"),
        ("Max Motherboard Size", "305,244"),
        ("Max Radiator Sizes", "120,240"),
        ("Incompatible PC Parts IDs", "CPU_1,MB_1"),
        ("Is Open Bench", "No"),
    ]);

    data.add(&mod_file(&[case_row_single]));

    // Verify the single value was rejected
    assert_eq!(data.extra.case.get("CASE_2").unwrap().gpu_psu_limit, None);
}

#[test]
fn cpu_memory_coefficients_are_parsed_correctly() {
    let mut data = Dataset::default();

    // Test CPU with memory coefficients
    let cpu_row = row(&[
        ("Part Type", "CPU"),
        ("ID", "CPU_1"),
        ("In Game", "Yes"),
        ("Manufacturer", "Acme"),
        ("Part Name", "Processor"),
        ("Price", "200"),
        ("Chipset (Lookup)", "AM4"),
        ("CPU Series", "Ryzen 5"),
        ("Frequency", "3600"),
        ("Basic CPU Score (TS)", "1000"),
        ("Overclock Basic CPU Score", "1200"),
        ("Cores", "6"),
        ("Can Overclock", "Yes"),
        ("Max Freq", "4500"),
        ("Wattage", "65"),
        ("Voltage", "1.35"),
        ("% increase", "20%"),
        ("Overclock CPU score increase", "25%"),
        ("Default Memory Speed", "3200"),
        ("Max Memory Channels", "4"),
        ("CPU Socket", "AM4"),
        ("Core Clock Multiplier (TS)", "1.0"),
        ("Mem Channels Multiplier (TS)", "1.2"),
        ("Mem Clock Multiplier (TS)", "1.1"),
        ("Final Adjustment (TS)", "0.95"),
        ("Basic CPU Score (TSX)", "1100"),
        ("Core Clock Multiplier (TSX)", "1.05"),
        ("Mem Channels Multiplier (TSX)", "1.25"),
        ("Mem Clock Multiplier (TSX)", "1.15"),
        ("Final Adjustment (TSX)", "0.98"),
        ("Mem Type Performance Target", "DDR4"),
        ("Supported Memory Types", "DDR4,DDR5"),
    ]);

    data.add(&mod_file(&[cpu_row]));

    // Verify memory coefficients were parsed correctly
    let cpu_more = &data.extra.cpu_more["CPU_1"];
    assert_eq!(cpu_more.ddr, [Ddr::Four, Ddr::Five]);
    assert_eq!(cpu_more.memory.len(), 1);
    let mem = &cpu_more.memory[0];
    assert_eq!(mem.ddr, Some(Ddr::Four));
    assert_eq!(mem.default_speed, 3200.0);
    assert_eq!(mem.ts, [1.0, 1.2, 1.1, 0.95]);
    assert_eq!(mem.tsx, Some([1.05, 1.25, 1.15, 0.98]));
}

#[test]
fn entities_are_unescaped_and_a_self_closing_cell_is_blank() {
    let mut data = Dataset::default();
    let line = gpu("GPU_1", "&lt;A&gt; &quot;B&quot; &#39;C&#39;&nbsp;D", &[]).replace("</tr>", "<td div=\"Chipset\"/></tr>");
    assert_eq!(data.add(&mod_file(&[line])), 1);
    assert_eq!(data.catalog.gpus[0].part_name, "<A> \"B\" 'C' D");
}
