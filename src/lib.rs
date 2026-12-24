pub mod app;
pub mod i18n;
pub mod model;
pub mod store;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: cpui::AndroidApp) {
    store::init_android(android.clone());
    let accent = cpui::Color::hex(app::ACCENT_HEX);
    let light = cpui::Theme::light().with_accent(accent).with_radius(10);
    let dark = cpui::Theme::dark().with_accent(accent).with_radius(10);
    let options = cpui::Options::new("ResetTick")
        .app_id("io.github.lucaslus.resettick")
        .themes(light, dark);
    if let Err(error) = cpui::run(android, options, app::ResetTickApp::new()) {
        eprintln!("resettick: {error}");
    }
}
