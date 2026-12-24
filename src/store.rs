use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::model::{STORE_VERSION, StoreData};

/// Shared file name read by the Rust app, macOS WidgetKit extension, and Android widgets.
pub const DATA_FILE_NAME: &str = "accounts.json";

/// Folder name under `~/Library/Application Support/` on macOS.
#[cfg(target_os = "macos")]
const MACOS_SUPPORT_DIR: &str = "ResetTick";

/// App Group identifier used when the macOS bundle is signed with a Team ID / provisioning profile.
#[cfg(target_os = "macos")]
const MACOS_APP_GROUP: &str = "group.io.github.lucaslus.resettick";

#[cfg(target_os = "android")]
static ANDROID_APP: std::sync::OnceLock<cpui::AndroidApp> = std::sync::OnceLock::new();

/// Stores the Android application handle so persistence can locate internal files and notify widgets.
#[cfg(target_os = "android")]
pub fn init_android(app: cpui::AndroidApp) {
    let _ = ANDROID_APP.set(app);
}

/// Resolves the path to `accounts.json` on the current platform.
pub fn data_file_path() -> PathBuf {
    if let Ok(custom) = std::env::var("RESETTICK_DATA_PATH") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    #[cfg(target_os = "android")]
    {
        if let Some(app) = ANDROID_APP.get()
            && let Some(dir) = app.internal_data_path()
        {
            return dir.join(DATA_FILE_NAME);
        }
        PathBuf::from("/data/data/io.github.lucaslus.resettick/files").join(DATA_FILE_NAME)
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            // If an App Group container exists (Team-signed builds with entitlements), prefer it.
            let group_container = home
                .join("Library")
                .join("Group Containers")
                .join(MACOS_APP_GROUP);
            if group_container.is_dir() && fs::metadata(&group_container).is_ok() {
                return group_container.join(DATA_FILE_NAME);
            }
            return home
                .join("Library")
                .join("Application Support")
                .join(MACOS_SUPPORT_DIR)
                .join(DATA_FILE_NAME);
        }
        PathBuf::from(DATA_FILE_NAME)
    }

    #[cfg(not(any(target_os = "android", target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from) {
            return xdg.join("resettick").join(DATA_FILE_NAME);
        }
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            return home
                .join(".local")
                .join("share")
                .join("resettick")
                .join(DATA_FILE_NAME);
        }
        PathBuf::from(DATA_FILE_NAME)
    }
}

/// Loads persisted state, returning defaults if missing or unreadable.
pub fn load() -> StoreData {
    let path = data_file_path();
    load_from(&path)
}

pub fn load_from(path: &Path) -> StoreData {
    let Ok(bytes) = fs::read(path) else {
        return StoreData::default();
    };
    match serde_json::from_slice::<StoreData>(&bytes) {
        Ok(mut data) => {
            data.version = STORE_VERSION;
            data.sort_accounts();
            data
        }
        Err(err) => {
            eprintln!("resettick: failed to parse {}: {err}", path.display());
            let backup = path.with_extension("json.bak");
            let _ = fs::copy(path, backup);
            StoreData::default()
        }
    }
}

/// Atomically writes state to disk and triggers native widget refresh.
pub fn save(data: &StoreData) -> Result<(), String> {
    let path = data_file_path();
    save_to(&path, data)?;
    notify_widgets();
    Ok(())
}

pub fn save_to(path: &Path, data: &StoreData) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create dir {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_vec_pretty(data).map_err(|e| format!("serialize state: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    let mut file = fs::File::create(&tmp).map_err(|e| format!("create {}: {e}", tmp.display()))?;
    file.write_all(&json)
        .map_err(|e| format!("write {}: {e}", tmp.display()))?;
    let _ = file.sync_all();
    drop(file);
    fs::rename(&tmp, path).map_err(|e| format!("rename to {}: {e}", path.display()))?;
    Ok(())
}

/// Asks the host OS to refresh home-screen / desktop widgets immediately.
pub fn notify_widgets() {
    #[cfg(target_os = "macos")]
    macos_bridge::reload_widgets();

    #[cfg(target_os = "android")]
    android_bridge::reload_widgets();
}

#[cfg(target_os = "macos")]
mod macos_bridge {
    #[cfg(feature = "macos-widget-bridge")]
    unsafe extern "C" {
        fn resettick_reload_widgets();
    }

    #[cfg(feature = "macos-widget-bridge")]
    pub fn reload_widgets() {
        // SAFETY: Linked from `macos/bridge/WidgetBridge.swift` during `.app` packaging.
        unsafe { resettick_reload_widgets() };
    }

    #[cfg(not(feature = "macos-widget-bridge"))]
    pub fn reload_widgets() {}
}

#[cfg(target_os = "android")]
mod android_bridge {
    use jni::objects::{JClass, JObject, JValue};
    use jni::{Env, JavaVM, jni_sig, jni_str};

    use super::ANDROID_APP;

    pub fn reload_widgets() {
        let Some(app) = ANDROID_APP.get() else {
            return;
        };
        let vm_ptr = app.vm_as_ptr();
        let activity_ptr = app.activity_as_ptr();
        if vm_ptr.is_null() || activity_ptr.is_null() {
            return;
        }
        // SAFETY: `AndroidApp` guarantees valid `JavaVM*` and global `Activity` jobject while running.
        let vm = unsafe { JavaVM::from_raw(vm_ptr.cast()) };
        let result: jni::errors::Result<()> = vm.attach_current_thread(|env: &mut Env<'_>| {
            env.with_local_frame(8, |env| {
                // SAFETY: Global reference owned by android-activity; borrowed for this call.
                let activity = unsafe { JObject::from_raw(env, activity_ptr.cast()) };
                let loader = env
                    .call_method(
                        &activity,
                        jni_str!("getClassLoader"),
                        jni_sig!("()Ljava/lang/ClassLoader;"),
                        &[],
                    )?
                    .l()?;
                let class_name =
                    JObject::from(env.new_string("io.github.lucaslus.resettick.WidgetBridge")?);
                let bridge_obj = env
                    .call_method(
                        &loader,
                        jni_str!("loadClass"),
                        jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                        &[JValue::Object(&class_name)],
                    )?
                    .l()?;
                let bridge = env.cast_local::<JClass>(bridge_obj)?;
                env.call_static_method(
                    &bridge,
                    jni_str!("notifyChanged"),
                    jni_sig!("(Landroid/content/Context;)V"),
                    &[JValue::Object(&activity)],
                )?;
                Ok(())
            })
        });
        if let Err(err) = result {
            eprintln!("resettick: failed to notify Android widgets: {err}");
        }
    }
}
