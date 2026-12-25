//! What the app says about its own voice.

pub const AUREO_NAME: &str = "Aureo";
pub const AUREO_ASIDE: &str = "The app's own voice, made on this phone";
pub const READY: &str =
    "Speaks English and Hindi without internet. The first Hindi answer fetches 240 MB more, on Wi-Fi. Other languages are read by the phone's voice.";
pub const LOADING: &str = "Getting the voice";
pub const ASK: &str = "The Aureo voice is a download of 185 MB, once. You are not on Wi-Fi, so it waits. Until then the phone's voice speaks.";
pub const GET: &str = "Download now";
pub const LATER: &str = "Wait for Wi-Fi";
pub const WAIT: &str = "Waiting for the internet. The download goes on by itself.";
pub const SPACE: &str = "The Aureo voice needs 300 MB of free space on the phone.";
pub const FAILED: &str = "The voice could not be downloaded. The phone's voice speaks until then.";
pub const AGAIN: &str = "Try again";
pub const UNFIT: &str = "This phone cannot run the Aureo voice, so the phone's voice speaks.";

pub fn loading(percent: u32) -> String {
    format!("{LOADING}: {percent}% of 185 MB. Until then the phone's voice speaks.")
}
