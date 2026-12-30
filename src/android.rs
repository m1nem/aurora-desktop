//! Android entry point. `android-activity` calls `android_main` from the
//! NativeActivity glue after it has initialized `ndk_context`.

use android_activity::AndroidApp;

#[unsafe(no_mangle)]
pub extern "Rust" fn android_main(app: AndroidApp) {
    if let Some(internal) = app.internal_data_path() {
        let root = internal.join("aurora-data");
        // SAFETY: called once at process startup before worker threads start.
        unsafe {
            std::env::set_var("AURORA_APP_DATA_DIR", &root);
        }
    }
    iced_winit::set_android_app(app);
    if let Err(error) = crate::run() {
        log::error!("AuroraMP Android entry exited with error: {error:?}");
    }
}
