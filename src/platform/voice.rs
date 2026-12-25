//! Reading aloud and listening.

#[cfg(target_os = "android")]
use super::android;

/// Reads text aloud; `false` when the platform cannot.
pub fn speak(text: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        android::speak_aloud(text).is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = text;
        false
    }
}

pub fn stop_speaking() {
    #[cfg(target_os = "android")]
    {
        let _ = android::stop_speaking();
    }
}

/// Listens for one spoken sentence inside the app; the words return through
/// `window.aureoHeard`, silence through `window.aureoIdle`. `false` where there is no recogniser.
pub fn listen() -> bool {
    #[cfg(target_os = "android")]
    {
        android::listen().is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

pub fn stop_listening() {
    #[cfg(target_os = "android")]
    {
        let _ = android::stop_listening();
    }
}

/// Adds text after what is already being read; `window.aureoSpoke` fires once all is read.
pub fn voice_queue(text: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        android::voice_queue(text).is_ok()
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = text;
        false
    }
}

/// Keeps the screen awake during a voice conversation (Android only).
pub fn voice_screen(on: bool) {
    #[cfg(target_os = "android")]
    {
        let _ = android::voice_screen(if on { "on" } else { "" });
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = on;
    }
}

/// Sets the reading voice, speed and pitch, given as `id\trate\tpitch`.
pub fn voice_config(config: &str) {
    #[cfg(target_os = "android")]
    {
        let _ = android::voice_config(config);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = config;
    }
}

/// The app's own voice "Aureo". `state` answers as JSON (`state`, `percent`), and later changes
/// arrive through `window.aureoVoiceState(json)`; `warm` gets it ready to speak, `get` fetches its
/// files over any network, `again` tries once more, and `ask` answers `yes` a single time, when
/// the person has to decide about a network that costs money. Empty where there is no such voice.
pub fn voice_aureo(op: &str) -> String {
    #[cfg(target_os = "android")]
    {
        android::voice_aureo(op).unwrap_or_default()
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = op;
        String::new()
    }
}

/// Asks the phone for its voices; they arrive through `window.aureoVoices(json)`.
pub fn voice_list() {
    #[cfg(target_os = "android")]
    {
        let _ = android::voice_list();
    }
}
