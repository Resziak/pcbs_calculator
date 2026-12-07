// `!(a > b)` is deliberate here: it matches JavaScript when a value is NaN,
// where `a <= b` would not.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub mod calculator_state;
pub mod cinebench;
pub mod compat;
pub mod extra;
pub mod format;
pub mod full_build;
pub mod i18n;
pub mod import;
pub mod js;
pub mod jssort;
pub mod overclock;
pub mod rules;
pub mod scoring;
pub mod settings;
pub mod simple_build;
pub mod types;
pub mod upgrade;
pub mod water;
pub mod will_it_run;
