//! Android implementation (JNI bridge).

mod bridge;
mod device_id;
mod fs;
mod insets;
mod pilot;
mod secure_store;

use std::path::PathBuf;

pub use bridge::{
    ask_notify_permission, create_document, files_dir, listen, native_dir, notify_done, on_screen,
    open_document, open_with_code, opened_for, outside, pick_file, pick_image, progress,
    reply_running, reply_stopped, save_image, share_image, share_text, show_keyboard, speak_aloud,
    stop_listening, stop_speaking, take_photo, to_front, utc_offset_secs, voice_aureo,
    voice_config, voice_list, voice_queue, voice_screen,
};
pub use fs::{aureo_file, files_access, pick_folder, preview_page, system_bars, tree_fs};
pub use pilot::pilot;

use super::traits::{Platform, PlatformError};

/// Android platform.
pub struct AndroidPlatform;

impl Platform for AndroidPlatform {
    fn data_dir(&self) -> Result<PathBuf, PlatformError> {
        bridge::files_dir()
    }

    fn device_id(&self) -> Option<String> {
        device_id::android_id().ok()
    }

    fn device_name(&self) -> Option<String> {
        device_id::device_name().ok()
    }

    fn system_insets(&self) -> (f32, f32) {
        insets::system_insets()
    }

    fn secret_get(&self, name: &str) -> Result<Option<String>, PlatformError> {
        secure_store::get(name)
    }

    fn secret_set(&self, name: &str, value: &str) -> Result<(), PlatformError> {
        secure_store::set(name, value)
    }

    fn secret_delete(&self, name: &str) -> Result<(), PlatformError> {
        secure_store::delete(name)
    }
}
