//! Custom water loops: what the game sells for them and which parts take a block.
use crate::extra;
use crate::types::*;
use indexmap::IndexMap;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Custom loop parts from the game; the records reuse the cooler's fields.
#[derive(Debug, Deserialize)]
pub struct LoopParts {
    pub cpu_blocks: Vec<Cooler>,
    /// `size` is the whole length in mm.
    pub radiators: Vec<Cooler>,
    pub pumps: Vec<Cooler>,
    pub coolants: Vec<Cooler>,
}

pub fn loop_parts() -> &'static LoopParts {
    static PARTS: OnceLock<LoopParts> = OnceLock::new();
    PARTS.get_or_init(|| serde_json::from_str(include_str!("loop.json")).expect("loop.json"))
}

/// Graphics, board and memory blocks, from the game's "Can WaterCool" columns.
#[derive(Debug, Deserialize)]
pub struct Blocks {
    pub parts: Vec<Cooler>,
    /// Card id to the blocks that fit it.
    pub gpu: BTreeMap<String, Vec<String>>,
    /// Board id to its block; none for a board sold watercooled.
    pub board: BTreeMap<String, Vec<String>>,
    /// Memory ids that take a block.
    pub ram: Vec<String>,
}

pub fn blocks() -> &'static Blocks {
    static BLOCKS: OnceLock<Blocks> = OnceLock::new();
    BLOCKS.get_or_init(|| serde_json::from_str(include_str!("blocks.json")).expect("blocks.json"))
}

impl Blocks {
    pub fn cheapest(&'static self, ids: &[String], open: impl Fn(&Cooler) -> bool) -> Option<&'static Cooler> {
        self.parts
            .iter()
            .filter(|p| ids.contains(&p.id) && open(p))
            .min_by(|a, b| a.price.num().total_cmp(&b.price.num()))
    }

    /// The block for this many sticks.
    pub fn memory(&'static self, sticks: f64, open: impl Fn(&Cooler) -> bool) -> Option<&'static Cooler> {
        let id = format!("ALPHACOOL_RAM_WC_BLOCK_{}", if sticks > 2.0 { 2 } else { 1 });
        self.cheapest(&[id], open)
    }
}

/// A block that cools the CPU and the board's power stages in one piece.
// shortcut: told apart by id, and the one piece reading is not checked in game.
pub fn covers_cpu(block: &Cooler) -> bool {
    block.id.contains("ALLINONE")
}

/// The cheapest radiator for each case that has room for one, by case id.
// shortcut: its cooling power is not weighed against the heat.
pub fn radiators(cases: &[&Case], open: impl Fn(&Cooler) -> bool) -> IndexMap<String, &'static Cooler> {
    let mut sorted: Vec<&'static Cooler> = loop_parts().radiators.iter().filter(|p| open(p)).collect();
    sorted.sort_by(|a, b| a.price.num().total_cmp(&b.price.num()));
    cases
        .iter()
        .filter_map(|case| {
            let known = extra::case(&case.id);
            let fits_case = |rad: &Cooler| {
                known.is_none_or(|k| !k.excluded.contains(&rad.id) && (k.radiators.is_empty() || k.radiators.contains(&(rad.size.num() as u32))))
            };
            Some((case.id.clone(), sorted.iter().copied().find(|rad| fits_case(rad))?))
        })
        .collect()
}
