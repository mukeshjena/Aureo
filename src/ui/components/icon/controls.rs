//! Arrows, marks and other small controls.

pub const MENU: &str = "M4 6.5h16M4 12h9M4 17.5h13";
pub const PLUS: &str = "M12 5v14M5 12h14";
pub const SEND: &str = "M12 19V5.3M5.9 11.4L12 5.3l6.1 6.1";
pub const STOP: &str = "M9.6 6.3h4.8a3.3 3.3 0 0 1 3.3 3.3v4.8a3.3 3.3 0 0 1 -3.3 3.3h-4.8a3.3 3.3 0 0 1 -3.3 -3.3v-4.8a3.3 3.3 0 0 1 3.3 -3.3Z";
pub const CHECK: &str = "M5 12.9l4.4 4.3L19 7.2";
pub const CHEVRON_DOWN: &str = "M6 9.3l6 6 6-6";
pub const CHEVRON: &str = "M9.3 6l6 6-6 6";
pub const BACK: &str = "M14.7 5.5L8.2 12l6.5 6.5";
pub const SLIDERS: &str = "M4 8h6.7M16.3 8H20M4 16h3.7M13.3 16H20M10.7 8a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0ZM7.7 16a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0Z";
pub const ARROW_UP: &str = "M12 19V5.3M5.9 11.4L12 5.3l6.1 6.1";
pub const ARROW_DOWN: &str = "M12 5v13.7M5.9 12.6L12 18.7l6.1-6.1";
pub const ARROW_LEFT: &str = "M19 12H5.3M11.4 5.9L5.3 12l6.1 6.1";
pub const ARROW_RIGHT: &str = "M5 12h13.7M12.6 5.9L18.7 12l-6.1 6.1";
pub const CLOSE: &str = "M6.3 6.3l11.4 11.4M17.7 6.3L6.3 17.7";
pub const DOTS_UP: &str = "M3.9 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0ZM10.4 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0ZM16.9 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0Z";
pub const SEARCH: &str = "M4.4 10.7a6.3 6.3 0 1 0 12.6 0a6.3 6.3 0 1 0 -12.6 0ZM15.4 15.4L20 20";
pub const ROTATE: &str = "M19.5 12a7.5 7.5 0 1 1-2.4-5.5l2.4 2.2M19.5 4.2v4.5H15";
pub const ROTATE_LEFT: &str = "M4.5 12a7.5 7.5 0 1 0 2.4-5.5L4.5 8.7M4.5 4.2v4.5H9";
pub const SYNC: &str = "M19.2 10.2a7.5 7.5 0 0 0-13-2.9L4.5 9.2M4.5 4.8v4.4h4.4M4.8 13.8a7.5 7.5 0 0 0 13 2.9l1.7-1.9M19.5 19.2v-4.4h-4.4";
pub const AGAIN: &str = "M4.5 11.3v-.8A3.5 3.5 0 0 1 8 7h11M16 4l3 3-3 3M19.5 12.7v.8A3.5 3.5 0 0 1 16 17H5M8 14l-3 3 3 3";
pub const INFO: &str = "M3.7 12a8.3 8.3 0 1 0 16.6 0a8.3 8.3 0 1 0 -16.6 0ZM12 11.6v4.5";
pub const INFO_DOT: &str = "M10.85 8.1a1.15 1.15 0 1 0 2.3 0a1.15 1.15 0 1 0 -2.3 0Z";
pub const TOGGLE: &str = "M8.3 6.3h7.4a5.7 5.7 0 0 1 0 11.4H8.3a5.7 5.7 0 0 1 0 -11.4Z";
pub const TOGGLE_ON: &str = "M12.9 12a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0Z";
pub const TOGGLE_OFF: &str = "M5.5 12a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0Z";
pub const ERASE: &str = "M9.3 5.5H18A2.5 2.5 0 0 1 20.5 8v8a2.5 2.5 0 0 1-2.5 2.5H9.3a2.5 2.5 0 0 1-2-1L3.7 12.7a1.2 1.2 0 0 1 0-1.4L7.3 6.5a2.5 2.5 0 0 1 2-1ZM11.3 9.7l4.6 4.6M15.9 9.7l-4.6 4.6";
pub const FIT: &str = "M14 4.5h5.5V10M19.5 4.5L14 10M10 19.5H4.5V14M4.5 19.5L10 14";
pub const COLLAPSE: &str = "M19.5 4.5L14 10M14 5v5h5M4.5 19.5L10 14M10 19v-5H5";
pub const TURN: &str = "M12.2 9.3h5.1a2.9 2.9 0 0 1 2.9 2.9v5.1a2.9 2.9 0 0 1 -2.9 2.9h-5.1a2.9 2.9 0 0 1 -2.9 -2.9v-5.1a2.9 2.9 0 0 1 2.9 -2.9ZM4.3 13.5V10A4.8 4.8 0 0 1 9.1 5.2h3.6M10.5 2.9l2.3 2.3-2.3 2.3";
pub const POINTER: &str =
    "M10.3 10.3l9.4 3.3-4.2 1.9-1.9 4.2ZM10 4v1.7M4 10h1.7M5.7 5.7L7 7M14.3 5.7L13 7M5.7 14.3L7 13";
pub const EXTERNAL: &str = "M13.8 4.5h5.7v5.7M19.3 4.7l-7.8 7.8M10.5 5.5h-3a3 3 0 0 0-3 3v8a3 3 0 0 0 3 3h8a3 3 0 0 0 3-3v-3";
