//! JNI bridge to the thin Kotlin shell (`app.auroramp.mobile.Bridge`).
//!
//! The Java class is resolved once in `android_on_create` (on the Java UI
//! thread while the Activity class loader is on the stack) and cached as a
//! global reference. Worker threads attach to the JVM and call through that
//! cached class reference without relying on `FindClass`.

use jni::objects::{GlobalRef, JObject, JString, JValue, JValueOwned};
use jni::JavaVM;

pub const BRIDGE_CLASS: &str = "app/auroramp/mobile/Bridge";

static BRIDGE_CLASS_REF: std::sync::OnceLock<GlobalRef> = std::sync::OnceLock::new();
static PYTHON_CALL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Called from `MainActivity.onCreate` through Kotlin `external fun
/// nativeInit()`. Runs on the Java UI thread with the app class loader, so
/// `FindClass` resolves the Bridge class and we can cache a global reference.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_auroramp_mobile_MainActivity_nativeInit(
    mut env: jni::JNIEnv,
    _this: JObject,
) {
    if BRIDGE_CLASS_REF.get().is_some() {
        return;
    }
    match env
        .find_class(BRIDGE_CLASS)
        .and_then(|local| env.new_global_ref(local))
    {
        Ok(global) => {
            let _ = BRIDGE_CLASS_REF.set(global);
        }
        Err(error) => log::error!("Could not cache Bridge JNI class: {error}"),
    }
}

fn with_env<R>(f: impl FnOnce(&mut jni::JNIEnv) -> jni::errors::Result<R>) -> Option<R> {
    if BRIDGE_CLASS_REF.get().is_none() {
        return None;
    }
    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    f(&mut env).ok()
}

fn bridge_class() -> &'static GlobalRef {
    BRIDGE_CLASS_REF.get().expect("Bridge class cached")
}

fn call_static<'local>(
    env: &mut jni::JNIEnv<'local>,
    method: &str,
    sig: &str,
    args: &[JValue],
) -> jni::errors::Result<JValueOwned<'local>> {
    env.call_static_method(bridge_class(), method, sig, args)
}

fn call_string(method: &str, sig: &str, args: &[JValue]) -> Option<String> {
    with_env(|env| {
        let ret = call_static(env, method, sig, args)?;
        let obj: JObject = ret.try_into()?;
        let jstr = JString::from(obj);
        let value: String = env.get_string(&jstr)?.into();
        Ok(value)
    })
}

pub fn call_void(method: &str, sig: &str, args: &[JValue]) -> bool {
    with_env(|env| {
        call_static(env, method, sig, args)?;
        Ok(true)
    })
    .unwrap_or(false)
}

pub fn safe_insets() -> [f32; 4] {
    let Some(text) = call_string("insets", "()Ljava/lang/String;", &[]) else {
        return [0.0; 4];
    };
    let mut out = [0.0f32; 4];
    for (slot, piece) in out.iter_mut().zip(text.split(',')) {
        *slot = piece.trim().parse::<f32>().unwrap_or(0.0).max(0.0);
    }
    out
}

pub fn api_level() -> i32 {
    call_string("apiVersion", "()Ljava/lang/String;", &[])
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}

pub fn is_resumed() -> bool {
    with_env(|env| {
        let ret = call_static(env, "isResumed", "()Z", &[])?;
        ret.z()
    })
    .unwrap_or(true)
}

pub fn request_audio_permission() {
    call_void("requestAudioPermission", "()V", &[]);
}

pub fn request_local_network_permission() -> bool {
    with_env(|env| {
        let ret = call_static(env, "requestLocalNetworkPermission", "()Z", &[])?;
        ret.z()
    })
    .unwrap_or(false)
}

pub fn has_local_network_permission() -> bool {
    with_env(|env| {
        let ret = call_static(env, "hasLocalNetworkPermissionValue", "()Z", &[])?;
        ret.z()
    })
    .unwrap_or(false)
}

pub fn share_text(text: &str) -> bool {
    with_env(|env| {
        let value = env.new_string(text)?;
        let args = [JValue::Object(&value)];
        let ret = call_static(env, "shareText", "(Ljava/lang/String;)Z", &args)?;
        ret.z()
    })
    .unwrap_or(false)
}

pub fn copy_text(text: &str) -> bool {
    with_env(|env| {
        let value = env.new_string(text)?;
        let args = [JValue::Object(&value)];
        let ret = call_static(env, "copyText", "(Ljava/lang/String;)Z", &args)?;
        ret.z()
    })
    .unwrap_or(false)
}

pub fn pick_document_content() -> Result<String, String> {
    call_string("pickDocumentContent", "()Ljava/lang/String;", &[])
        .ok_or_else(|| "Android document picker unavailable".to_string())
}

pub fn pick_audio_documents() -> Result<String, String> {
    call_string("pickAudioDocuments", "()Ljava/lang/String;", &[])
        .ok_or_else(|| "Android audio picker unavailable".to_string())
}

pub fn create_document_content(
    default_name: &str,
    mime_type: &str,
    content: &str,
) -> Result<String, String> {
    with_env(|env| {
        let name = env.new_string(default_name)?;
        let mime = env.new_string(mime_type)?;
        let body = env.new_string(content)?;
        let args = [
            JValue::Object(&name),
            JValue::Object(&mime),
            JValue::Object(&body),
        ];
        let ret = call_static(
            env,
            "createDocumentContent",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            &args,
        )?;
        let obj: JObject = ret.try_into()?;
        let jstr = JString::from(obj);
        let value: String = env.get_string(&jstr)?.into();
        Ok(value)
    })
    .ok_or_else(|| "Android document saver unavailable".to_string())
}

pub fn scan_device_audio() -> Result<String, String> {
    call_string("scanDeviceAudio", "()Ljava/lang/String;", &[])
        .ok_or_else(|| "Android MediaStore bridge unavailable".to_string())
}

pub fn import_device_audio(uri: &str, destination: &str) -> Result<bool, String> {
    with_env(|env| {
        let uri_s = env.new_string(uri)?;
        let dest_s = env.new_string(destination)?;
        let args = [JValue::Object(&uri_s), JValue::Object(&dest_s)];
        let ret = call_static(
            env,
            "importAudio",
            "(Ljava/lang/String;Ljava/lang/String;)Z",
            &args,
        )?;
        ret.z()
    })
    .ok_or_else(|| "Android MediaStore bridge unavailable".to_string())
}

/// Runs `aurora_bridge.py` inside Chaquopy's embedded Python interpreter.
/// Returns the Python JSON envelope (`{"code", "stdout", "stderr"}`).
pub fn py_run(archive_path: &str, args_json: &str) -> Result<String, String> {
    let _guard = PYTHON_CALL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    with_env(|env| {
        let archive = env.new_string(archive_path)?;
        let args = env.new_string(args_json)?;
        let jargs = [JValue::Object(&archive), JValue::Object(&args)];
        let ret = call_static(
            env,
            "pyRun",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            &jargs,
        )?;
        let obj: JObject = ret.try_into()?;
        let jstr = JString::from(obj);
        let value: String = env.get_string(&jstr)?.into();
        Ok(value)
    })
    .ok_or_else(|| "Embedded Python bridge unavailable".to_string())
}

pub fn py_version(archive_path: &str) -> Result<String, String> {
    let _guard = PYTHON_CALL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let value = with_env(|env| {
        let archive = env.new_string(archive_path)?;
        let args = [JValue::Object(&archive)];
        let ret = call_static(
            env,
            "pyVersion",
            "(Ljava/lang/String;)Ljava/lang/String;",
            &args,
        )?;
        let obj: JObject = ret.try_into()?;
        let jstr = JString::from(obj);
        let value: String = env.get_string(&jstr)?.into();
        Ok(value)
    })
    .ok_or_else(|| "Embedded Python bridge unavailable".to_string())?;
    if let Some(error) = value.strip_prefix("ERROR:") {
        Err(error.trim().to_string())
    } else if value.trim().is_empty() {
        Err("Embedded Python returned an empty version".to_string())
    } else {
        Ok(value)
    }
}

pub fn media_update_metadata(
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
    art_path: &str,
    accent_color: i32,
    generation: i64,
) {
    let _ = with_env(|env| {
        let title_s = env.new_string(title)?;
        let artist_s = env.new_string(artist)?;
        let album_s = env.new_string(album)?;
        let art_s = env.new_string(art_path)?;
        let args = [
            JValue::Object(&title_s),
            JValue::Object(&artist_s),
            JValue::Object(&album_s),
            JValue::Long(duration_ms),
            JValue::Object(&art_s),
            JValue::Int(accent_color),
            JValue::Long(generation),
        ];
        call_static(
            env,
            "mediaUpdateMetadata",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;JLjava/lang/String;IJ)V",
            &args,
        )?;
        Ok(())
    });
}

pub fn media_update_artwork(art_path: &str, accent_color: i32) {
    let _ = with_env(|env| {
        let art_s = env.new_string(art_path)?;
        let args = [JValue::Object(&art_s), JValue::Int(accent_color)];
        call_static(
            env,
            "mediaUpdateArtwork",
            "(Ljava/lang/String;I)V",
            &args,
        )?;
        Ok(())
    });
}

pub fn set_remote_pc_active(active: bool) {
    let _ = with_env(|env| {
        let args = [JValue::Bool(active as u8)];
        call_static(env, "setRemotePcActive", "(Z)V", &args)?;
        Ok(())
    });
}

pub fn remote_update_volume(volume: f32) {
    let _ = with_env(|env| {
        let args = [JValue::Float(volume.clamp(0.0, 1.0))];
        call_static(env, "remoteUpdateVolume", "(F)V", &args)?;
        Ok(())
    });
}

pub fn shutdown_android_app() {
    call_void("shutdownAndroidApp", "()V", &[]);
}

pub fn media_update_playback(state: &str, position_ms: i64, generation: i64) {
    let _ = with_env(|env| {
        let state_s = env.new_string(state)?;
        let args = [
            JValue::Object(&state_s),
            JValue::Long(position_ms),
            JValue::Long(generation),
        ];
        call_static(
            env,
            "mediaUpdatePlayback",
            "(Ljava/lang/String;JJ)V",
            &args,
        )?;
        Ok(())
    });
}

pub fn media_clear_metadata() {
    call_void("mediaClearMetadata", "()V", &[]);
}

pub fn media_take_commands() -> Vec<String> {
    call_string("mediaTakeCommands", "()Ljava/lang/String;", &[])
        .map(|text| {
            text.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub fn media_shutdown() {
    call_void("mediaShutdown", "()V", &[]);
}

pub fn install_companion_helper(apk_path: &str) -> Result<String, String> {
    with_env(|env| {
        let path_s = env.new_string(apk_path)?;
        let args = [JValue::Object(&path_s)];
        let ret = call_static(
            env,
            "installCompanionHelper",
            "(Ljava/lang/String;)Ljava/lang/String;",
            &args,
        )?;
        let obj: JObject = ret.try_into()?;
        let jstr = JString::from(obj);
        let value: String = env.get_string(&jstr)?.into();
        Ok(value)
    })
    .ok_or_else(|| "Android installer bridge unavailable".to_string())
}
