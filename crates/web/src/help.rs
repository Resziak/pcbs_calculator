//! The manual page.
use crate::text::tr;
use leptos::prelude::*;

/// Heading and steps. Keep in line with what the pages really do.
const SECTIONS: [(&str, &[&str]); 8] = [
    (
        "Set your level",
        &[
            "On your first visit, pick your in-game level and your progress through it, or turn on Sandbox mode",
            "Parts you have not unlocked yet are hidden",
            "Change it any time with the gear button in the menu",
        ],
    ),
    (
        "3DMark calculator",
        &[
            "Pick a CPU, a GPU and RAM. Type in a box to search it",
            "Lists only offer parts that fit what you already picked",
            "Adjust clocks, RAM quantity, XMP or a second graphics card where the part allows it",
            "All four 3DMark scores show at once. Click one to see its CPU score, GPU score and tier",
            "Cinebench scores need only the CPU and RAM",
            "The page address keeps your picks, so you can bookmark or share a build",
        ],
    ),
    (
        "Build maker",
        &[
            "Pick what to aim for: 3DMark, or Cinebench multi-core or single-core",
            "Enter your budget. Simple picks CPU, GPU and RAM; Full build picks a whole PC and has more filters",
            "Results score between the target and the target plus the offset",
            "Set the offset to 0 for no upper limit. With a target of 0, the offset alone caps the score",
            "Press Find best build",
        ],
    ),
    (
        "Build upgrader",
        &[
            "Enter your budget and a target score. Money in Reserve budget is not spent",
            "Pick your current CPU, GPU and RAM. Case and motherboard are optional. Cinebench targets need no GPU",
            "Upgrades score between the target and the target plus the offset, so raise the offset if nothing is found",
            "Press Find upgrades",
        ],
    ),
    (
        "Will it run",
        &[
            "Enter your budget and add the programs or games, or type the needs yourself",
            "Several programs: the build meets the highest of each need and has disk space for all of them",
            "Up to three whole PCs: the cheapest that runs it, one with some headroom and the strongest in budget",
            "Overclocking, a second graphics card and a custom water loop are optional",
        ],
    ),
    (
        "Overclock",
        &[
            "Choose Free build or Career. Career offers only the parts your level has unlocked",
            "Pick all eight parts to see clocks, voltages, temperatures and power draw",
            "Simple gives one safe setting",
            "Detailed narrows down your own chip: try the suggestion in the game, then report Passed, Crashed or Too hot",
            "One graphics card only. SLI, CrossFire and custom water loops are not covered",
        ],
    ),
    (
        "Newer or modded parts",
        &[
            "Open Parts data with the drive button in the menu",
            "After a game update, pick sharedassets0.assets from the PCBS2_Data folder of your game",
            "For custom parts, also pick the part files from the mods folder, all at once",
            "Files stay in your browser and are never uploaded",
        ],
    ),
    (
        "Good to know",
        &[
            "Scores, temperatures and power are estimates and can differ from the game",
            "Your level, theme and overclock picks are remembered in this browser",
        ],
    ),
];

#[component]
pub fn HelpRoute() -> impl IntoView {
    view! {
        <div class="mx-auto max-w-2xl">
            <div class="page-head"><h2 class="page-title">{tr("tab_help")}</h2></div>
            <div class="slots">
                {SECTIONS.map(|(title, steps)| view! {
                    <section class="slot">
                        <h3 class="mb-2 font-medium">{title}</h3>
                        <ul class="list-disc space-y-1 pl-5 text-sm text-dim">
                            {steps.iter().map(|&step| view! { <li>{step}</li> }).collect_view()}
                        </ul>
                    </section>
                })}
            </div>
        </div>
    }
}
