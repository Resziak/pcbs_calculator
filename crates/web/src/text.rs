//! The app's wording, looked up by key.
use pcbs_core::i18n::t;

pub fn tr(key: &str) -> String {
    t(key, &[])
}

pub fn tr_args(key: &str, args: &[&str]) -> String {
    t(key, args)
}

/// Water-cooled cards share their names with the ordinary ones.
pub fn gpu_label(gpu: &pcbs_core::types::Gpu) -> String {
    let water = if gpu.needs_loop() {
        format!(" ({})", tr("water_cooled"))
    } else {
        String::new()
    };
    format!("{} {}{water}", gpu.manufacturer, gpu.part_name)
}
