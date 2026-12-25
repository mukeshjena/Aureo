//! The phone pilot: the one call into its Kotlin side (`assets/android/pilot`).

use jni::objects::JString;

use super::bridge::{fail, with_context};
use crate::platform::traits::PlatformError;

/// Runs one operation. The Kotlin side answers `+result` or `-reason`.
pub fn pilot(op: &str, data: &str) -> Result<String, PlatformError> {
    with_context(|env, ctx| {
        // The pilot is asked again and again for as long as the app lives, also from threads
        // that stay attached, so every call frees what it made.
        let answer = env.with_local_frame(8, |env| -> jni::errors::Result<String> {
            let o = env.new_string(op)?;
            let d = env.new_string(data)?;
            let out = env
                .call_method(
                    ctx,
                    "pilot",
                    "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                    &[(&o).into(), (&d).into()],
                )?
                .l()?;
            let answer: String = env.get_string(&JString::from(out))?.into();
            Ok(answer)
        });
        // A Java exception left pending would end the app at the next call.
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        answer.map_err(fail)
    })
}
