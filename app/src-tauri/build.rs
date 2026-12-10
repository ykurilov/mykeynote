fn main() {
    // Окно рисуется в том же поколении оформления macOS, что у Keynote: Keynote
    // собран с macOS SDK 15, и система даёт ему прежние кнопки окна (12 точек,
    // шаг 20), меню и панели. Программа, собранная с новым SDK, получает
    // крупные кнопки «Liquid Glass». Поэтому в файл программы пишем SDK 15.2.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        // Наименьшая версия — та же, что даёт компоновщику rustc: из
        // MACOSX_DEPLOYMENT_TARGET, но для Apple Silicon не ниже 11.0.
        let arm = std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64");
        let floor = if arm { (11, 0) } else { (10, 12) };
        let env = std::env::var("MACOSX_DEPLOYMENT_TARGET").ok();
        let parsed = env.as_deref().and_then(|v| {
            let mut it = v.split('.').map(|n| n.parse::<u32>().ok());
            Some((it.next()??, it.next().flatten().unwrap_or(0)))
        });
        let (major, minor) = parsed.map_or(floor, |v| v.max(floor));
        let min = format!("{major}.{minor}");
        println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
        println!("cargo:rustc-link-arg-bins=-Wl,-platform_version,macos,{min},15.2");
    }
    tauri_build::build()
}
