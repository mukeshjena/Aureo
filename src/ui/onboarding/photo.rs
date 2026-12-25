//! Photo picker with crop (drag + zoom) and rotate. Pixels are processed in the WebView canvas and
//! only the final 256x256 JPEG leaves it, so the photo is saved locally and never uploaded.

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::session::Profile;
use crate::ui::components::avatar::Avatar;
use crate::ui::components::icon::{Glyph, Icon};

const SCRIPT: &str = r#"
if (!window.aureoCrop) {
  const S = 300; let img = null, rot = 0, zoom = 1, ox = 0, oy = 0, base = 1, drag = null;
  const cv = () => document.getElementById('aureo-crop');
  const dims = () => rot % 2 ? [img.height, img.width] : [img.width, img.height];
  const fit = () => { const [w, h] = dims(); base = Math.max(S / w, S / h); };
  const clamp = () => { const [w, h] = dims(); const mx = Math.max(0, (w * base * zoom - S) / 2), my = Math.max(0, (h * base * zoom - S) / 2); ox = Math.min(mx, Math.max(-mx, ox)); oy = Math.min(my, Math.max(-my, oy)); };
  const draw = (c, size) => { const x = c.getContext('2d'), k = size / S; x.fillStyle = '#000'; x.fillRect(0, 0, size, size); x.save(); x.translate(size / 2 + ox * k, size / 2 + oy * k); x.rotate(rot * Math.PI / 2); const s = base * zoom * k; x.scale(s, s); x.drawImage(img, -img.width / 2, -img.height / 2); x.restore(); };
  const render = () => { if (img && cv()) { clamp(); draw(cv(), S); } };
  const loadSrc = (src, done) => { const im = new Image(); im.onload = () => { img = im; rot = 0; zoom = 1; ox = oy = 0; fit(); const z = document.getElementById('aureo-zoom'); if (z) z.value = 1; render(); window.aureoCrop.notify(); done(); }; im.src = src; };
  window.aureoCrop = {
    rotate(d) { if (!img) return; rot = (rot + d + 4) % 4; fit(); render(); },
    result() { if (!img) return ''; const c = document.createElement('canvas'); c.width = c.height = 256; draw(c, 256); return c.toDataURL('image/jpeg', 0.86); },
    notify: () => {},
  };
  document.addEventListener('change', e => {
    if (e.target.id !== 'aureo-file' || !e.target.files[0]) return;
    const url = URL.createObjectURL(e.target.files[0]); loadSrc(url, () => URL.revokeObjectURL(url)); e.target.value = '';
  });
  window.aureoPicked = src => loadSrc(src, () => {});
  document.addEventListener('input', e => { if (e.target.id === 'aureo-zoom') { zoom = +e.target.value; render(); } });
  document.addEventListener('pointerdown', e => { if (e.target.id === 'aureo-crop') { drag = [e.clientX, e.clientY, ox, oy]; e.target.setPointerCapture(e.pointerId); } });
  document.addEventListener('pointermove', e => { if (drag) { ox = drag[2] + e.clientX - drag[0]; oy = drag[3] + e.clientY - drag[1]; render(); } });
  document.addEventListener('pointerup', () => { drag = null; });
}
await new Promise(r => { window.aureoCrop.notify = () => dioxus.send(1); });
"#;

/// Round avatar with a small edit badge (tap to pick a photo); after picking, the crop editor
/// opens. `on_done` receives the JPEG data URL when the user confirms.
#[component]
pub fn PhotoEditor(preview: Profile, on_done: EventHandler<String>) -> Element {
    let mut loaded = use_signal(|| false);
    use_hook(|| {
        spawn(async move {
            let mut ev = document::eval(SCRIPT);
            while ev.recv::<i32>().await.is_ok() {
                loaded.set(true);
            }
        });
    });
    rsx! {
        div { class: "photo-editor",
            div { class: if loaded() { "crop-stage" } else { "crop-stage empty" },
                canvas { id: "aureo-crop", width: "300", height: "300" }
                div { class: "crop-ring" }
            }
            if loaded() {
                p { class: "muted center", "{strings::DRAG_HINT}" }
                div { class: "crop-tools",
                    button { class: "icon", "aria-label": strings::ROTATE_LEFT, onclick: move |_| { document::eval("window.aureoCrop.rotate(-1)"); }, Icon { glyph: Glyph::RotateLeft } }
                    input { id: "aureo-zoom", r#type: "range", min: "1", max: "4", step: "0.02", value: "1", "aria-label": strings::ZOOM }
                    button { class: "icon", "aria-label": strings::ROTATE_RIGHT, onclick: move |_| { document::eval("window.aureoCrop.rotate(1)"); }, Icon { glyph: Glyph::Rotate } }
                }
                div { class: "row-actions",
                    button { onclick: move |_| loaded.set(false), "{strings::CANCEL}" }
                    button { class: "primary", onclick: move |_| {
                        spawn(async move {
                            let mut ev = document::eval("dioxus.send(window.aureoCrop.result())");
                            if let Ok(url) = ev.recv::<String>().await {
                                if !url.is_empty() { loaded.set(false); on_done.call(url); }
                            }
                        });
                    }, "{strings::USE_PHOTO}" }
                }
            }
            div { class: if loaded() { "avatar-pick hidden" } else { "avatar-pick" }, role: "button", "aria-label": strings::CHANGE_PHOTO,
                onclick: move |_| { crate::platform::pick_image(); },
                Avatar { profile: preview, class: "xl" }
                span { class: "badge", Icon { glyph: Glyph::Edit } }
                if !cfg!(target_os = "android") { input { id: "aureo-file", class: "file-overlay", r#type: "file", accept: "image/*" } }
            }
        }
    }
}
