use crate::text::{rank_name, tr, tr_args};
use leptos::prelude::*;
use pcbs_core::format::format_number;
use pcbs_core::scoring::TIERS;
use pcbs_core::types::{Rank, Score, TestMode};

/// Where the scale ends; higher scores sit at its right edge.
const SCALE_END: f64 = 40000.0;

/// The rank tiers drawn to scale, with a mark at `score`.
fn tier_scale(score: Option<(f64, Rank)>) -> impl IntoView {
    let tiers = TIERS
        .iter()
        .enumerate()
        .map(|(i, &(from, rank))| {
            let width = (TIERS.get(i + 1).map_or(SCALE_END, |t| t.0) - from) / SCALE_END * 100.0;
            let current = score.is_some_and(|s| s.1 == rank);
            view! {
                <div style=format!("width: {width}%")>
                    <div class=format!("tier-bar h-1.5 border-r-2 border-surface {}", if current { "bg-accent" } else { "bg-raised" })></div>
                    <div class=format!("tier-label mt-2 truncate text-xs {}", if current { "tier-label-active font-medium text-accent-ink" } else { "text-muted" })>
                        {move || rank_name(rank.name())}
                    </div>
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="relative" dir="ltr">
            <div class="flex">{tiers}</div>
            {score.map(|(total, _)| view! {
                <div class="absolute -top-1 h-3.5 w-0.5 -translate-x-1/2 rounded-full bg-text"
                    style=format!("left: {}%", (total / SCALE_END * 100.0).clamp(0.0, 100.0))></div>
            })}
        </div>
    }
}

fn part_score(label: &'static str, value: f64) -> impl IntoView {
    view! {
        <div class="subscore-cell">
            <div class="text-sm text-muted">{move || tr(label)}</div>
            <div class="font-mono text-2xl">{format_number(value)}</div>
        </div>
    }
}

fn benchmark_name(mode: TestMode) -> &'static str {
    match mode {
        TestMode::Standard => "Time Spy",
        TestMode::TimespyExtreme => "Time Spy Extreme",
        TestMode::PortRoyal => "Port Royal",
        TestMode::Speedway => "Speedway",
    }
}

/// `scores` follow `TestMode::ALL`; `None` until all three parts are chosen.
#[component]
pub fn ScoreCard(
    #[prop(into)] scores: Signal<Option<[Score; 4]>>,
    #[prop(into)] mode: Signal<TestMode>,
    on_mode: Callback<TestMode>,
    on_reset: Callback<()>,
) -> impl IntoView {
    let gpu_only = Memo::new(move |_| matches!(mode.get(), TestMode::PortRoyal | TestMode::Speedway));
    let of = move |m: TestMode| {
        let all = scores.get()?;
        TestMode::ALL
            .into_iter()
            .zip(all)
            .find(|(x, s)| *x == m && s.rank != Rank::Error)
            .map(|(_, s)| s)
    };
    let benchmarks = TestMode::ALL.map(|m| {
        view! {
            <button type="button" on:click=move |_| on_mode.run(m) aria-pressed=move || (mode.get() == m).to_string()
                class="bench-row flex w-full items-center justify-between gap-3 border-t border-line px-5 py-3 text-sm text-dim transition-colors hover:bg-raised aria-pressed:bg-raised aria-pressed:text-text"
            >
                <span>{benchmark_name(m)}</span>
                <span class="flex items-center gap-2 font-mono">
                    <span aria-hidden="true" class="lab-only bench-dot h-1.5 w-1.5 rounded-full"></span>
                    <span>{move || of(m).map_or_else(|| "—".to_string(), |s| format_number(s.total))}</span>
                </span>
            </button>
        }
    });
    view! {
        <div class="card overflow-hidden !p-0">
            <div class="p-5">
                <div class="flex items-center justify-between gap-4 mb-4">
                    <h2 class="card-title">{move || tr("score_title")}</h2>
                    {move || of(mode.get()).map(|_| view! {
                        <button type="button" on:click=move |_| on_reset.run(()) class="btn btn-sm">{move || tr("reset")}</button>
                    })}
                </div>
                {move || match of(mode.get()) {
                    Some(s) => view! {
                        <div class="space-y-5">
                            <div>
                                <div class="flex items-baseline gap-2">
                                    <div class="font-mono text-6xl font-medium tracking-tight leading-none">{format_number(s.total)}</div>
                                    <span class="lab-only font-mono text-xs text-muted">{move || tr("bm_pts")}</span>
                                </div>
                                <div class="mt-2 text-sm text-dim">{move || tr_args("rank_performance", &[&rank_name(s.rank.name())])}</div>
                            </div>
                            <div class="subscore-grid">
                                {move || (!gpu_only.get()).then(|| part_score("cpu_score", s.cpu))}
                                {part_score("gpu_score", s.gpu)}
                            </div>
                            {tier_scale(Some((s.total, s.rank)))}
                        </div>
                    }.into_any(),
                    None => view! {
                        <div class="space-y-5">
                            <div class="font-mono text-6xl leading-none text-muted" aria-hidden="true">"—"</div>
                            <p class="text-sm text-muted">{move || tr("no_selection_desc")}</p>
                            {tier_scale(None)}
                        </div>
                    }.into_any(),
                }}
            </div>
            {benchmarks}
        </div>
    }
}
