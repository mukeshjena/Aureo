//! Minimal JNI helpers over `ndk-context`.

use std::path::PathBuf;

use jni::objects::{JObject, JString};
use jni::JavaVM;

use crate::platform::traits::PlatformError;

pub fn fail(e: impl std::fmt::Display) -> PlatformError {
    PlatformError::Failed(e.to_string())
}

/// Runs `f` with an attached JNI environment and the Android context object.
pub fn with_context<T>(
    f: impl FnOnce(&mut jni::JNIEnv<'_>, &JObject<'_>) -> Result<T, PlatformError>,
) -> Result<T, PlatformError> {
    let ctx = ndk_context::android_context();
    // The only `unsafe` in the project: ndk-context hands out raw JNI pointers that stay
    // valid for the process lifetime, and `jni` has no safe constructor for them.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.map_err(fail)?;
    let mut env = vm.attach_current_thread().map_err(fail)?;
    let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
    f(&mut env, &activity)
}

/// App-private persistent files directory (`Context.getFilesDir()`).
pub fn files_dir() -> Result<PathBuf, PlatformError> {
    with_context(|env, ctx| {
        let file = env
            .call_method(ctx, "getFilesDir", "()Ljava/io/File;", &[])
            .and_then(|v| v.l())
            .map_err(fail)?;
        let path = env
            .call_method(&file, "getAbsolutePath", "()Ljava/lang/String;", &[])
            .and_then(|v| v.l())
            .map_err(fail)?;
        let s: String = env.get_string(&JString::from(path)).map_err(fail)?.into();
        Ok(PathBuf::from(s))
    })
}

/// Where Android unpacked the app's native files (`ApplicationInfo.nativeLibraryDir`), the only
/// place programs may be started from.
pub fn native_dir() -> Result<PathBuf, PlatformError> {
    with_context(|env, ctx| {
        let info = env
            .call_method(
                ctx,
                "getApplicationInfo",
                "()Landroid/content/pm/ApplicationInfo;",
                &[],
            )
            .and_then(|v| v.l())
            .map_err(fail)?;
        let path = env
            .get_field(&info, "nativeLibraryDir", "Ljava/lang/String;")
            .and_then(|v| v.l())
            .map_err(fail)?;
        let s: String = env.get_string(&JString::from(path)).map_err(fail)?.into();
        Ok(PathBuf::from(s))
    })
}

/// Opens the system photo picker; the chosen image comes back to the page through
/// `window.aureoPicked(dataUrl)` (see the Kotlin patch in `scripts/patch_android.sh`).
pub fn pick_image() -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        env.call_method(ctx, "pickImage", "()V", &[])
            .map(|_| ())
            .map_err(fail)
    })
}

/// Opens the camera app; the photo returns through `window.aureoPicked(dataUrl)`.
pub fn take_photo() -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        env.call_method(ctx, "takePhoto", "()V", &[])
            .map(|_| ())
            .map_err(fail)
    })
}

/// Opens the system file picker for a text file; it returns through `window.aureoFile(name, text)`.
pub fn pick_file() -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        env.call_method(ctx, "pickFile", "()V", &[])
            .map(|_| ())
            .map_err(fail)
    })
}

/// The page a tapped notification belongs to; empty when the app was opened another way.
pub fn opened_for() -> Result<String, PlatformError> {
    ask("aureoTarget")
}

/// What was asked from outside the app (`assets/android/reach`); empty when nothing was.
pub fn outside() -> Result<String, PlatformError> {
    ask("aureoOutside")
}

/// Puts the cursor into the message box and opens the keyboard.
pub fn show_keyboard() -> Result<(), PlatformError> {
    call("aureoKeyboard", None)
}

/// Opens a page in the browser over the app, with `code` ready to paste there.
pub fn open_with_code(page: &str, code: &str, hint: &str) -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        let p = env.new_string(page).map_err(fail)?;
        let c = env.new_string(code).map_err(fail)?;
        let h = env.new_string(hint).map_err(fail)?;
        env.call_method(
            ctx,
            "aureoWithCode",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            &[(&p).into(), (&c).into(), (&h).into()],
        )
        .map(|_| ())
        .map_err(fail)
    })
}

/// Closes what the app opened over itself.
pub fn to_front() -> Result<(), PlatformError> {
    call("aureoFront", None)
}

/// Calls a method of the activity that takes nothing and returns a text.
fn ask(method: &str) -> Result<String, PlatformError> {
    with_context(|env, ctx| {
        let said = env
            .call_method(ctx, method, "()Ljava/lang/String;", &[])
            .and_then(|v| v.l())
            .map_err(fail)?;
        Ok(env.get_string(&JString::from(said)).map_err(fail)?.into())
    })
}

/// Posts a "reply ready" notification when the app is not on screen (the Kotlin side checks).
pub fn notify_done(title: &str, text: &str, go: &str) -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        let t = env.new_string(title).map_err(fail)?;
        let b = env.new_string(text).map_err(fail)?;
        let g = env.new_string(go).map_err(fail)?;
        env.call_method(
            ctx,
            "notifyDone",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            &[(&t).into(), (&b).into(), (&g).into()],
        )
        .map(|_| ())
        .map_err(fail)
    })
}

/// Starts the foreground service that keeps the process alive while a reply generates.
pub fn reply_running(title: &str, go: &str) -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        let t = env.new_string(title).map_err(fail)?;
        let g = env.new_string(go).map_err(fail)?;
        env.call_method(
            ctx,
            "startReplyService",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[(&t).into(), (&g).into()],
        )
        .map(|_| ())
        .map_err(fail)
    })
}

/// Shows how far that work is in the same notice.
pub fn progress(
    title: &str,
    text: &str,
    done: i32,
    all: i32,
    go: &str,
) -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        let t = env.new_string(title).map_err(fail)?;
        let b = env.new_string(text).map_err(fail)?;
        let g = env.new_string(go).map_err(fail)?;
        env.call_method(
            ctx,
            "aureoProgress",
            "(Ljava/lang/String;Ljava/lang/String;IILjava/lang/String;)V",
            &[
                (&t).into(),
                (&b).into(),
                done.into(),
                all.into(),
                (&g).into(),
            ],
        )
        .map(|_| ())
        .map_err(fail)
    })
}

/// Stops the reply foreground service.
pub fn reply_stopped() -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        env.call_method(ctx, "stopReplyService", "()V", &[])
            .map(|_| ())
            .map_err(fail)
    })
}

/// Asks Android for the notification permission (Android 13+); a no-op when already decided.
pub fn ask_notify_permission() -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        env.call_method(ctx, "askNotifyPermission", "()V", &[])
            .map(|_| ())
            .map_err(fail)
    })
}

/// Opens the system "save as" dialog (Storage Access Framework) and writes `content` to the
/// chosen document. The result returns through `window.aureoSaved(ok)`.
pub fn create_document(name: &str, content: &str) -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        let n = env.new_string(name).map_err(fail)?;
        let c = env.new_string(content).map_err(fail)?;
        env.call_method(
            ctx,
            "createDocument",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[(&n).into(), (&c).into()],
        )
        .map(|_| ())
        .map_err(fail)
    })
}

/// Opens the system document picker; the chosen file's text returns through
/// `window.aureoRestore(text)` (`null` when cancelled, unreadable or too large).
pub fn open_document() -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        env.call_method(ctx, "openDocument", "()V", &[])
            .map(|_| ())
            .map_err(fail)
    })
}

/// Calls a `void` method on the activity, passing `text` when given.
fn call(method: &str, text: Option<&str>) -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        match text {
            Some(t) => {
                let s = env.new_string(t).map_err(fail)?;
                env.call_method(ctx, method, "(Ljava/lang/String;)V", &[(&s).into()])
            }
            None => env.call_method(ctx, method, "()V", &[]),
        }
        .map(|_| ())
        .map_err(fail)
    })
}

pub fn stop_speaking() -> Result<(), PlatformError> {
    call("stopSpeaking", None)
}

/// The page that is on screen: its notice goes.
pub fn on_screen(go: &str) -> Result<(), PlatformError> {
    call("aureoOnScreen", Some(go))
}

/// Opens the system share sheet.
pub fn share_text(text: &str) -> Result<(), PlatformError> {
    call("shareText", Some(text))
}

pub fn listen() -> Result<(), PlatformError> {
    call("listenVoice", None)
}

pub fn stop_listening() -> Result<(), PlatformError> {
    call("stopListening", None)
}

pub fn speak_aloud(text: &str) -> Result<(), PlatformError> {
    call("voiceSpeak", Some(text))
}

pub fn voice_queue(text: &str) -> Result<(), PlatformError> {
    call("voiceQueue", Some(text))
}

pub fn voice_config(config: &str) -> Result<(), PlatformError> {
    call("voiceConfig", Some(config))
}

/// One request about the app's own voice, see `AureoVoice.page`; answers in text.
pub fn voice_aureo(op: &str) -> Result<String, PlatformError> {
    with_context(|env, ctx| {
        let o = env.new_string(op).map_err(fail)?;
        let said = env
            .call_method(
                ctx,
                "aureoVoice",
                "(Ljava/lang/String;)Ljava/lang/String;",
                &[(&o).into()],
            )
            .and_then(|v| v.l())
            .map_err(fail)?;
        Ok(env.get_string(&JString::from(said)).map_err(fail)?.into())
    })
}

pub fn voice_screen(on: &str) -> Result<(), PlatformError> {
    call("voiceScreen", Some(on))
}

pub fn voice_list() -> Result<(), PlatformError> {
    call("voiceList", None)
}

/// Writes a `data:` picture into the gallery and reports whether it worked.
pub fn save_image(data_url: &str) -> Result<bool, PlatformError> {
    with_context(|env, ctx| {
        let s = env.new_string(data_url).map_err(fail)?;
        env.call_method(ctx, "saveImage", "(Ljava/lang/String;)Z", &[(&s).into()])
            .and_then(|v| v.z())
            .map_err(fail)
    })
}

/// Keeps a picture in the gallery and opens the share sheet with it.
pub fn share_image(data_url: &str) -> Result<bool, PlatformError> {
    with_context(|env, ctx| {
        let s = env.new_string(data_url).map_err(fail)?;
        env.call_method(ctx, "shareImage", "(Ljava/lang/String;)Z", &[(&s).into()])
            .and_then(|v| v.z())
            .map_err(fail)
    })
}

/// How far the phone's time zone is from UTC at that moment, in seconds.
pub fn utc_offset_secs(at_unix_ms: i64) -> Result<i64, PlatformError> {
    with_context(|env, _| {
        let zone = env
            .call_static_method(
                "java/util/TimeZone",
                "getDefault",
                "()Ljava/util/TimeZone;",
                &[],
            )
            .and_then(|v| v.l())
            .map_err(fail)?;
        let millis = env
            .call_method(&zone, "getOffset", "(J)I", &[at_unix_ms.into()])
            .and_then(|v| v.i())
            .map_err(fail)?;
        Ok(i64::from(millis) / 1000)
    })
}
