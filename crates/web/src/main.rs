// `!(a <= b)` matches JavaScript when a value is NaN.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

mod api;
mod app;
mod browser;
mod build_card;
mod build_maker;
mod calculator;
mod custom;
mod data;
mod feedback;
mod help;
mod icons;
mod level_modal;
mod location;
mod overclock;
mod shell;
mod smooth_scroll;
mod text;
mod ui;
mod upgrade_card;
mod upgrader;
mod will_it_run;

fn main() {
    console_error_panic_hook::set_once();
    text::start();
    custom::start();
    browser::remove_seo_content();
    leptos::mount::mount_to_body(app::App);
}
