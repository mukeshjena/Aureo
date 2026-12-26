//! The "+" menu: camera, photos, files and tools, popping up over the message box.

use dioxus::prelude::*;

use crate::config::strings;
use crate::domain::Profile;
use crate::state::session::{Nav, Sheet, Tool};
use crate::state::Ctx;
use crate::ui::chat_panels::model_panel::EffortPicker;
use crate::ui::components::icon::{Glyph, Icon};

/// Shrinks a chosen photo before it is kept or sent.
const SHRINK: &str = "
window.aureoPicked = (u) => {
  const i = new Image();
  i.onload = () => {
    const s = Math.min(1, 1280 / Math.max(i.width, i.height));
    const c = document.createElement('canvas');
    c.width = Math.round(i.width * s); c.height = Math.round(i.height * s);
    c.getContext('2d').drawImage(i, 0, 0, c.width, c.height);
    window.aureoPhoto && window.aureoPhoto(c.toDataURL('image/jpeg', 0.85));
  };
  i.src = u;
};";

/// The page's own file chooser, where the system photo picker is not available.
const CHOOSE: &str = "
const f = document.createElement('input');
f.type = 'file'; f.accept = 'image/*';
f.onchange = () => {
  const r = new FileReader();
  r.onload = () => window.aureoPicked(r.result);
  if (f.files[0]) r.readAsDataURL(f.files[0]);
};
f.click();";

/// Opens the camera or the photo picker; either way the picture lands in the message box.
pub(crate) fn pick_photo(camera: bool) {
    document::eval(SHRINK);
    let opened = if camera {
        crate::platform::take_photo()
    } else {
        crate::platform::pick_image()
    };
    if !opened {
        document::eval(CHOOSE);
    }
}

fn row(glyph: Glyph, label: &str, on: impl FnMut(MouseEvent) + 'static) -> Element {
    rsx! {
        button { class: "plus-row", role: "menuitem", onclick: on,
            span { class: "plus-mark", Icon { glyph } } span { "{label}" } }
    }
}

#[component]
pub fn AttachSheet(
    ctx: Ctx,
    mut page: Nav,
    profile: Option<Profile>,
    chat_id: Option<String>,
    mut version: Signal<u32>,
) -> Element {
    let _ = version();
    rsx! {
        super::SheetFrame { page, label: strings::ADD_TO_CHAT.to_string(),
            {row(Glyph::Camera, strings::CAMERA, move |_| { pick_photo(true); page.sheet.set(None); })}
            {row(Glyph::Picture, strings::PHOTOS, move |_| { pick_photo(false); page.sheet.set(None); })}
            {row(Glyph::Paperclip, strings::FILES, move |_| { crate::platform::pick_file(); page.sheet.set(None); })}
            {row(Glyph::Globe, strings::WEB_SEARCH, move |_| { page.tool.set(Tool::Search); page.sheet.set(None); })}
            {row(Glyph::Sparkle, crate::config::care_strings::DRAW, move |_| { page.tool.set(Tool::Draw); page.sheet.set(None); })}
            {row(Glyph::Archive, strings::PROMPTS, move |_| page.sheet.set(Some(Sheet::Prompts)))}
            if let Some(id) = chat_id {
                {row(Glyph::Sliders, strings::CHAT_INSTRUCTIONS, move |_| page.sheet.set(Some(Sheet::Instructions(id.clone()))))}
            }
            if let Some(profile) = profile {
                EffortPicker { ctx: ctx.clone(), profile, version }
            }
        }
    }
}
