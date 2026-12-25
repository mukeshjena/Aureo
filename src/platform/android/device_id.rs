//! `Settings.Secure.ANDROID_ID` through JNI.

use jni::objects::{JObject, JString, JValue};

use super::bridge::with_context;
use crate::platform::traits::PlatformError;

const ANDROID_ID_KEY: &str = "android_id";

fn fail(e: impl std::fmt::Display) -> PlatformError {
    PlatformError::Failed(e.to_string())
}

/// Reads the Android ID. The caller must hash it and never store or log the raw value.
pub fn android_id() -> Result<String, PlatformError> {
    with_context(|env, ctx| {
        let resolver = env
            .call_method(
                ctx,
                "getContentResolver",
                "()Landroid/content/ContentResolver;",
                &[],
            )
            .and_then(|v| v.l())
            .map_err(fail)?;
        let key: JObject<'_> = env.new_string(ANDROID_ID_KEY).map_err(fail)?.into();
        let value = env
            .call_static_method(
                "android/provider/Settings$Secure",
                "getString",
                "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&resolver), JValue::Object(&key)],
            )
            .and_then(|v| v.l())
            .map_err(fail)?;
        if value.is_null() {
            return Err(PlatformError::Failed("android id unavailable".into()));
        }
        let s: String = env.get_string(&JString::from(value)).map_err(fail)?.into();
        Ok(s)
    })
}

/// Display name of the device: `Build.MANUFACTURER` plus `Build.MODEL`.
pub fn device_name() -> Result<String, PlatformError> {
    with_context(|env, _ctx| {
        let mut parts = Vec::new();
        for field in ["MANUFACTURER", "MODEL"] {
            let v = env
                .get_static_field("android/os/Build", field, "Ljava/lang/String;")
                .and_then(|v| v.l())
                .map_err(fail)?;
            if !v.is_null() {
                let s: String = env.get_string(&JString::from(v)).map_err(fail)?.into();
                parts.push(s);
            }
        }
        let mut name = parts.join(" ");
        if let Some(c) = name.get(..1) {
            name = c.to_uppercase() + &name[1..];
        }
        Ok(name)
    })
}
