//! System bar heights in CSS pixels (dp), read through JNI.

use jni::objects::{JObject, JValue};

use super::bridge::{fail, with_context};
use crate::platform::traits::PlatformError;

/// Height of one named system dimension (e.g. `status_bar_height`) in dp.
fn dimen_dp(name: &str) -> Result<f32, PlatformError> {
    with_context(|env, ctx| {
        let res = env
            .call_method(
                ctx,
                "getResources",
                "()Landroid/content/res/Resources;",
                &[],
            )
            .and_then(|v| v.l())
            .map_err(fail)?;
        let metrics = env
            .call_method(
                &res,
                "getDisplayMetrics",
                "()Landroid/util/DisplayMetrics;",
                &[],
            )
            .and_then(|v| v.l())
            .map_err(fail)?;
        let density = env
            .get_field(&metrics, "density", "F")
            .and_then(|v| v.f())
            .map_err(fail)?;
        let n: JObject<'_> = env.new_string(name).map_err(fail)?.into();
        let kind: JObject<'_> = env.new_string("dimen").map_err(fail)?.into();
        let pkg: JObject<'_> = env.new_string("android").map_err(fail)?.into();
        let id = env
            .call_method(
                &res,
                "getIdentifier",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I",
                &[
                    JValue::Object(&n),
                    JValue::Object(&kind),
                    JValue::Object(&pkg),
                ],
            )
            .and_then(|v| v.i())
            .map_err(fail)?;
        if id == 0 || density <= 0.0 {
            return Ok(0.0);
        }
        let px = env
            .call_method(&res, "getDimensionPixelSize", "(I)I", &[JValue::Int(id)])
            .and_then(|v| v.i())
            .map_err(fail)?;
        Ok(px as f32 / density)
    })
}

/// (status bar, navigation bar) heights in dp; zeros when unavailable.
pub fn system_insets() -> (f32, f32) {
    (
        dimen_dp("status_bar_height").unwrap_or(0.0),
        dimen_dp("navigation_bar_height").unwrap_or(0.0),
    )
}
