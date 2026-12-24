use cpui::{Color, Options, Theme};
use resettick::app::{ACCENT_HEX, ResetTickApp};

fn main() -> Result<(), cpui::Error> {
    let light = Theme::light()
        .with_accent(Color::hex(ACCENT_HEX))
        .with_radius(10);
    let dark = Theme::dark()
        .with_accent(Color::hex(ACCENT_HEX))
        .with_radius(10);
    let options = Options::new("ResetTick")
        .app_id("io.github.lucaslus.resettick")
        .themes(light, dark)
        .size(460, 720)
        .min_size(340, 480)
        .centered();
    cpui::run(options, ResetTickApp::new())
}
