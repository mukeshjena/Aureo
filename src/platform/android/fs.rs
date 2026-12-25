//! Window features: the granted project folder, the page preview and the system bars.

use jni::objects::JString;

use super::bridge::{fail, with_context};
use crate::platform::traits::PlatformError;

/// Runs one folder operation. The Kotlin side answers `+result` or `-reason`.
pub fn tree_fs(tree: &str, op: &str, path: &str, data: &str) -> Result<String, PlatformError> {
    with_context(|env, ctx| {
        let t = env.new_string(tree).map_err(fail)?;
        let o = env.new_string(op).map_err(fail)?;
        let p = env.new_string(path).map_err(fail)?;
        let d = env.new_string(data).map_err(fail)?;
        let out = env
            .call_method(
                ctx,
                "aureoFs",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                &[(&t).into(), (&o).into(), (&p).into(), (&d).into()],
            )
            .and_then(|v| v.l())
            .map_err(fail)?;
        let s: String = env.get_string(&JString::from(out)).map_err(fail)?.into();
        Ok(s)
    })
}

/// Opens, shares or keeps a file (`assets/android/files`). Answers `+`, or `-` and the reason.
pub fn aureo_file(op: &str, path: &str, mime: &str) -> Result<String, PlatformError> {
    with_context(|env, ctx| {
        let o = env.new_string(op).map_err(fail)?;
        let p = env.new_string(path).map_err(fail)?;
        let m = env.new_string(mime).map_err(fail)?;
        let out = env
            .call_method(
                ctx,
                "aureoFile",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                &[(&o).into(), (&p).into(), (&m).into()],
            )
            .and_then(|v| v.l())
            .map_err(fail)?;
        let s: String = env.get_string(&JString::from(out)).map_err(fail)?.into();
        Ok(s)
    })
}

/// Opens the folder picker; the tree address returns through `window.aureoFolder(uri, name)`.
pub fn pick_folder() -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        env.call_method(ctx, "aureoPickFolder", "()V", &[])
            .map(|_| ())
            .map_err(fail)
    })
}

/// The raw answer of `aureoFiles`: `-`, empty (the settings switch was opened) or the storage path.
pub fn files_access() -> Result<String, PlatformError> {
    with_context(|env, ctx| {
        let out = env
            .call_method(ctx, "aureoFiles", "()Ljava/lang/String;", &[])
            .and_then(|v| v.l())
            .map_err(fail)?;
        let s: String = env.get_string(&JString::from(out)).map_err(fail)?.into();
        Ok(s)
    })
}

/// Shows a page full screen in its own web view, which has no access to the app.
pub fn preview_page(title: &str, html: &str) -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        let t = env.new_string(title).map_err(fail)?;
        let h = env.new_string(html).map_err(fail)?;
        env.call_method(
            ctx,
            "aureoPreview",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[(&t).into(), (&h).into()],
        )
        .map(|_| ())
        .map_err(fail)
    })
}

/// Lets the page draw behind the system bars and tells it how tall they are.
pub fn system_bars(dark: bool) -> Result<(), PlatformError> {
    with_context(|env, ctx| {
        env.call_method(
            ctx,
            "aureoBars",
            "(Z)V",
            &[jni::objects::JValue::Bool(dark.into())],
        )
        .map(|_| ())
        .map_err(fail)
    })
}
