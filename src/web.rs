//! Web entry: the wasm-bindgen start hook that mounts the shared `install()`
//! on `mirui`'s native `WebCanvasSurface` with presentation scaling, game
//! input switches, `requestAnimationFrame` runner, unified `documentElement`
//! fullscreen, dynamic CSS cursors, zero-leak copy sheet, and panic overlay.
//!
//! Only compiled for `wasm32`; native builds and `cargo fmt` see this file
//! without needing the wasm toolchain.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::surface::web_canvas::WebCanvasSurface;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::input::InputMode;
use crate::model::CursorIntent;

static WEB_FULLSCREEN: AtomicBool = AtomicBool::new(false);

struct ActiveCopySheet {
    overlay: web_sys::HtmlDivElement,
    copy_btn: web_sys::HtmlButtonElement,
    share_btn: Option<web_sys::HtmlButtonElement>,
    close_btn: web_sys::HtmlButtonElement,
    _on_copy: Closure<dyn FnMut()>,
    _on_share: Option<Closure<dyn FnMut()>>,
    _on_close: Closure<dyn FnMut()>,
}

impl Drop for ActiveCopySheet {
    fn drop(&mut self) {
        self.copy_btn.set_onclick(None);
        if let Some(btn) = &self.share_btn {
            btn.set_onclick(None);
        }
        self.close_btn.set_onclick(None);
        self.overlay.remove();
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            focus_canvas(&doc);
        }
    }
}

thread_local! {
    static COPY_SHEET: RefCell<Option<ActiveCopySheet>> = const { RefCell::new(None) };
    static COPY_SHEET_CLOSING: Cell<bool> = const { Cell::new(false) };
    static LAST_CURSOR: Cell<Option<CursorIntent>> = const { Cell::new(None) };
    static FULLSCREEN_LISTENER: RefCell<Option<Closure<dyn FnMut()>>> = const { RefCell::new(None) };
    static SILENT_REJECT: Closure<dyn FnMut(JsValue)> = Closure::wrap(Box::new(|_: JsValue| {}));
}

fn swallow_promise(val: JsValue) {
    if let Ok(promise) = val.dyn_into::<js_sys::Promise>() {
        SILENT_REJECT.with(|cb| {
            let _ = promise.catch(cb);
        });
    }
}

fn focus_canvas(document: &web_sys::Document) {
    if let Some(canvas) = document
        .get_element_by_id("mirui")
        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = canvas.focus();
    }
}

fn read_document_fullscreen() -> bool {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return false;
    };
    if doc.fullscreen_element().is_some() {
        return true;
    }
    let doc_js: JsValue = doc.into();
    js_sys::Reflect::get(&doc_js, &JsValue::from_str("webkitFullscreenElement"))
        .ok()
        .is_some_and(|v| !v.is_null() && !v.is_undefined())
}

fn call_dom_method(target: &JsValue, names: &[&str]) -> bool {
    for &name in names {
        if let Ok(val) = js_sys::Reflect::get(target, &JsValue::from_str(name))
            && let Ok(func) = val.dyn_into::<js_sys::Function>()
        {
            if let Ok(ret) = func.call0(target) {
                swallow_promise(ret);
            }
            return true;
        }
    }
    false
}

fn install_fullscreen_listener() {
    WEB_FULLSCREEN.store(read_document_fullscreen(), Ordering::Relaxed);
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    FULLSCREEN_LISTENER.with(|slot| {
        if slot.borrow().is_some() {
            return;
        }
        let listener = Closure::wrap(Box::new(|| {
            let fs = read_document_fullscreen();
            WEB_FULLSCREEN.store(fs, Ordering::Relaxed);
            if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                focus_canvas(&doc);
            }
        }) as Box<dyn FnMut()>);
        let _ = document.add_event_listener_with_callback(
            "fullscreenchange",
            listener.as_ref().unchecked_ref(),
        );
        let _ = document.add_event_listener_with_callback(
            "webkitfullscreenchange",
            listener.as_ref().unchecked_ref(),
        );
        *slot.borrow_mut() = Some(listener);
    });
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".to_string()
        };
        let msg = if let Some(loc) = info.location() {
            format!(
                "{payload}\nat {}:{}:{}",
                loc.file(),
                loc.line(),
                loc.column()
            )
        } else {
            payload
        };
        if let Some(window) = web_sys::window() {
            let win_js: JsValue = window.into();
            if let Ok(show_fn) =
                js_sys::Reflect::get(&win_js, &JsValue::from_str("__p0nicShowCrash"))
                && let Ok(func) = show_fn.dyn_into::<js_sys::Function>()
            {
                let _ = func.call1(&win_js, &JsValue::from_str(&msg));
            }
        }
    }));
}

/// Whether the browser document is currently fullscreen.
pub fn is_fullscreen() -> bool {
    WEB_FULLSCREEN.load(Ordering::Relaxed)
}

/// Toggle fullscreen on `document.documentElement` (never `<canvas>`) so DOM
/// overlays mounted on `document.body` remain visible in fullscreen mode.
pub fn toggle_fullscreen() -> bool {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return false;
    };
    let currently_fs = read_document_fullscreen();
    if currently_fs {
        let doc_js: JsValue = document.clone().into();
        let _ = call_dom_method(&doc_js, &["exitFullscreen", "webkitExitFullscreen"]);
        WEB_FULLSCREEN.store(false, Ordering::Relaxed);
        focus_canvas(&document);
        false
    } else if let Some(root) = document.document_element() {
        let root_js: JsValue = root.into();
        let ok = call_dom_method(&root_js, &["requestFullscreen", "webkitRequestFullscreen"]);
        WEB_FULLSCREEN.store(ok, Ordering::Relaxed);
        focus_canvas(&document);
        ok
    } else {
        false
    }
}

/// Update `<canvas id="mirui">` CSS `cursor` property only when `intent` changes.
pub fn apply_cursor(intent: CursorIntent) {
    if LAST_CURSOR.with(Cell::get) == Some(intent) {
        return;
    }
    let css = match intent {
        CursorIntent::Default => "default",
        CursorIntent::Pointer => "pointer",
        CursorIntent::Text => "text",
        CursorIntent::Grab => "grab",
        CursorIntent::Grabbing => "grabbing",
        CursorIntent::Crosshair => "crosshair",
    };
    if let Some(canvas) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("mirui"))
        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = canvas.style().set_property("cursor", css);
        LAST_CURSOR.with(|c| c.set(Some(intent)));
    }
}

/// Drop closed copy-sheet closure handles safely outside DOM event callbacks.
pub(crate) fn poll_housekeeping() {
    if COPY_SHEET_CLOSING.with(|c| c.replace(false)) {
        COPY_SHEET.with(|slot| {
            let _ = slot.borrow_mut().take();
        });
    }
}

/// Attempt a synchronous clipboard write inside the current user-gesture call
/// stack before deferring to the async clipboard pipeline / fallback sheet.
pub fn try_copy_text_sync(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return false;
    };
    let Some(body) = document.body() else {
        return false;
    };
    let Ok(area_el) = document.create_element("textarea") else {
        return false;
    };
    let Ok(area) = area_el.dyn_into::<web_sys::HtmlTextAreaElement>() else {
        return false;
    };
    area.set_read_only(true);
    area.set_value(text);
    let _ = area
        .style()
        .set_css_text("position:fixed;top:-9999px;left:-9999px;width:1px;height:1px;opacity:0;");
    if body.append_child(&area).is_err() {
        return false;
    }
    let _ = area.focus();
    area.select();
    let _ = area.set_selection_range(0, text.len() as u32);
    let doc_js: JsValue = document.clone().into();
    let copied = js_sys::Reflect::get(&doc_js, &JsValue::from_str("execCommand"))
        .ok()
        .and_then(|v| v.dyn_into::<js_sys::Function>().ok())
        .and_then(|f| f.call1(&doc_js, &JsValue::from_str("copy")).ok())
        .and_then(|res| res.as_bool())
        .unwrap_or(false);
    area.remove();
    focus_canvas(&document);
    copied
}

/// Mounts the game on `<canvas id="mirui">` and starts the frame loop.
#[wasm_bindgen(start)]
pub fn start() {
    install_panic_hook();
    install_fullscreen_listener();

    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("mirui"))
        .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
        .expect("a <canvas id=\"mirui\"> element");
    let touch = canvas.has_attribute("data-touch");
    crate::set_mobile_host(touch);

    // Desktop Web: match the browser's exact native physical DPR so Retina
    // MacBooks (1440×900@2, 1512×982@2, 4K@2) and Windows 125%/150% HiDPI
    // laptops render at 1:1 physical pixels with zero CSS downscale blur or
    // uneven pixelated shimmer. Mobile / touch Web stays capped at 2× Retina
    // (2560×1440 max) so 3× phones keep locked 60 FPS with crisp 2× UI.
    let policy = if touch {
        ScalePolicy::integer_capped(2, 2560 * 1440)
    } else {
        ScalePolicy::Native
    };
    let surface = WebCanvasSurface::builder(canvas)
        .scale_policy(policy)
        .present_filter(PresentFilter::Nearest)
        .prevent_context_menu(true)
        .capture_navigation_keys(true)
        .build()
        .expect("initialize WebCanvasSurface");

    let mut app = App::builder(surface)
        .config(crate::view::arena::resolution::app_config())
        .build();
    crate::view::arena::resolution::enable(&mut app);
    let game = crate::install_with_storage(&mut app, crate::save::open_storage());
    if touch {
        game.update(|g| g.set_input_mode(InputMode::Touch));
    }
    if let Some(search) = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .filter(|s| !s.is_empty())
        && let Some(challenge) = crate::sim::seed::parse_url_challenge(&search)
    {
        game.update(|g| g.set_url_challenge(Some(challenge)));
    }
    app.set_max_fps(u32::from(crate::settings::fps_cap()));
    game.enter_splash();
    app.prepare_text_layout()
        .expect("prepare text layout capacity");
    app.into_runner().start_animation_frame();
}

/// Native DOM copy sheet fallback for iOS Safari / touch browsers where async
/// `rAF` clipboard writes fail with `NotAllowedError`. Clicking the DOM Copy
/// button runs synchronously inside the user's tap gesture so both
/// `navigator.clipboard.writeText` and `textarea.select() + execCommand("copy")`
/// succeed reliably.
///
/// Mounted on `document.body` (visible inside `document.documentElement`
/// fullscreen) with drop-managed closure handles (zero leaked closures) and
/// automatic `canvas.focus()` restoration on close.
pub fn open_copy_sheet(text: &str, zh: bool) {
    // Reclaim any previous copy sheet and its event closures first.
    COPY_SHEET_CLOSING.with(|c| c.set(false));
    COPY_SHEET.with(|slot| {
        let _ = slot.borrow_mut().take();
    });

    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Some(body) = document.body() else {
        return;
    };
    if let Some(old) = document.get_element_by_id("p0nic-copy-sheet") {
        old.remove();
    }
    let Ok(overlay_el) = document.create_element("div") else {
        return;
    };
    let Ok(overlay) = overlay_el.dyn_into::<web_sys::HtmlDivElement>() else {
        return;
    };
    overlay.set_id("p0nic-copy-sheet");
    let _ = overlay.style().set_css_text(
        "position:fixed;inset:0;z-index:99999;background:rgba(7,9,18,0.86);\
         display:flex;align-items:center;justify-content:center;padding:16px;\
         font-family:monospace,system-ui,-apple-system,sans-serif;",
    );

    let Ok(card_el) = document.create_element("div") else {
        return;
    };
    let Ok(card) = card_el.dyn_into::<web_sys::HtmlDivElement>() else {
        return;
    };
    let _ = card.style().set_css_text(
        "width:min(520px,100%);background:#131726;border:2px solid #f5b942;\
         box-shadow:0 12px 40px rgba(0,0,0,0.65);padding:14px;color:#edf2ff;\
         display:flex;flex-direction:column;gap:10px;",
    );

    let Ok(title) = document.create_element("div") else {
        return;
    };
    let is_save = text.starts_with("P0N1-");
    title.set_text_content(Some(if is_save {
        if zh {
            "[P0NIC // 存档码复制]"
        } else {
            "[P0NIC // COPY SAVE CODE]"
        }
    } else if zh {
        "[P0NIC // 战报复制]"
    } else {
        "[P0NIC // COPY RECEIPT]"
    }));
    if let Ok(title_el) = title.clone().dyn_into::<web_sys::HtmlElement>() {
        let _ = title_el
            .style()
            .set_css_text("font-size:14px;font-weight:700;color:#f5b942;letter-spacing:0.5px;");
    }
    let _ = card.append_child(&title);

    let Ok(area_el) = document.create_element("textarea") else {
        return;
    };
    let Ok(area) = area_el.dyn_into::<web_sys::HtmlTextAreaElement>() else {
        return;
    };
    area.set_read_only(true);
    area.set_rows(6);
    area.set_value(text);
    let _ = area.style().set_css_text(
        "width:100%;box-sizing:border-box;background:#0a0d16;color:#e4ecff;\
         border:1px solid #354161;padding:10px;font-size:12px;line-height:1.45;\
         font-family:ui-monospace,SFMono-Regular,Menlo,monospace;resize:none;",
    );
    let _ = card.append_child(&area);

    let Ok(row_el) = document.create_element("div") else {
        return;
    };
    let Ok(row) = row_el.dyn_into::<web_sys::HtmlDivElement>() else {
        return;
    };
    let _ = row
        .style()
        .set_css_text("display:flex;gap:8px;justify-content:flex-end;flex-wrap:wrap;");

    let Ok(copy_el) = document.create_element("button") else {
        return;
    };
    let Ok(copy_btn) = copy_el.dyn_into::<web_sys::HtmlButtonElement>() else {
        return;
    };
    copy_btn.set_type("button");
    copy_btn.set_text_content(Some(if zh { "一键复制" } else { "Copy" }));
    let _ = copy_btn.style().set_css_text(
        "background:#f5b942;color:#0e121e;border:none;padding:9px 16px;\
         font-weight:700;font-size:13px;cursor:pointer;",
    );
    let text_copy = text.to_string();
    let area_copy = area.clone();
    let btn_copy = copy_btn.clone();
    let doc_copy = document.clone();
    let on_copy = Closure::wrap(Box::new(move || {
        area_copy.focus().ok();
        area_copy.select();
        let _ = area_copy.set_selection_range(0, text_copy.len() as u32);
        // Synchronous gesture path: try navigator.clipboard.writeText + execCommand fallback.
        if let Some(win) = web_sys::window() {
            let nav: JsValue = win.navigator().into();
            if let Ok(clip) = js_sys::Reflect::get(&nav, &JsValue::from_str("clipboard"))
                && let Ok(write_fn) = js_sys::Reflect::get(&clip, &JsValue::from_str("writeText"))
                && let Ok(func) = write_fn.dyn_into::<js_sys::Function>()
                && let Ok(ret) = func.call1(&clip, &JsValue::from_str(&text_copy))
            {
                swallow_promise(ret);
            }
        }
        let doc_js: JsValue = doc_copy.clone().into();
        if let Ok(exec_fn) = js_sys::Reflect::get(&doc_js, &JsValue::from_str("execCommand"))
            && let Ok(func) = exec_fn.dyn_into::<js_sys::Function>()
        {
            let _ = func.call1(&doc_js, &JsValue::from_str("copy"));
        }
        btn_copy.set_text_content(Some(if zh { "已复制!" } else { "Copied!" }));
        let _ = btn_copy.style().set_css_text(
            "background:#38d39f;color:#0e121e;border:none;padding:9px 16px;\
             font-weight:700;font-size:13px;cursor:pointer;",
        );
    }) as Box<dyn FnMut()>);
    copy_btn.set_onclick(Some(on_copy.as_ref().unchecked_ref()));
    let _ = row.append_child(&copy_btn);

    // Optional native Web Share button when available on mobile browsers.
    let mut share_btn_slot: Option<web_sys::HtmlButtonElement> = None;
    let mut on_share_slot: Option<Closure<dyn FnMut()>> = None;
    let nav_val: JsValue = window.navigator().into();
    let can_share = js_sys::Reflect::get(&nav_val, &JsValue::from_str("share"))
        .ok()
        .is_some_and(|v| v.is_function());
    if can_share
        && let Ok(share_el) = document.create_element("button")
        && let Ok(share_btn) = share_el.dyn_into::<web_sys::HtmlButtonElement>()
    {
        share_btn.set_type("button");
        share_btn.set_text_content(Some(if zh { "系统分享" } else { "Share" }));
        let _ = share_btn.style().set_css_text(
            "background:#25304d;color:#edf2ff;border:1px solid #4e6396;\
             padding:9px 14px;font-weight:700;font-size:13px;cursor:pointer;",
        );
        let share_text = text.to_string();
        let on_share = Closure::wrap(Box::new(move || {
            if let Some(win) = web_sys::window() {
                let nav: JsValue = win.navigator().into();
                if let Ok(share_fn) = js_sys::Reflect::get(&nav, &JsValue::from_str("share"))
                    && let Ok(func) = share_fn.dyn_into::<js_sys::Function>()
                {
                    let payload = js_sys::Object::new();
                    let _ = js_sys::Reflect::set(
                        &payload,
                        &JsValue::from_str("text"),
                        &JsValue::from_str(&share_text),
                    );
                    if let Ok(ret) = func.call1(&nav, &payload) {
                        swallow_promise(ret);
                    }
                }
            }
        }) as Box<dyn FnMut()>);
        share_btn.set_onclick(Some(on_share.as_ref().unchecked_ref()));
        let _ = row.append_child(&share_btn);
        share_btn_slot = Some(share_btn);
        on_share_slot = Some(on_share);
    }

    let Ok(close_el) = document.create_element("button") else {
        return;
    };
    let Ok(close_btn) = close_el.dyn_into::<web_sys::HtmlButtonElement>() else {
        return;
    };
    close_btn.set_type("button");
    close_btn.set_text_content(Some(if zh { "关闭" } else { "Close" }));
    let _ = close_btn.style().set_css_text(
        "background:#1d2438;color:#c8d3f0;border:1px solid #435278;\
         padding:9px 14px;font-weight:700;font-size:13px;cursor:pointer;",
    );
    let overlay_close = overlay.clone();
    let copy_btn_close = copy_btn.clone();
    let share_btn_close = share_btn_slot.clone();
    let close_btn_close = close_btn.clone();
    let doc_close = document.clone();
    let on_close = Closure::wrap(Box::new(move || {
        copy_btn_close.set_onclick(None);
        if let Some(btn) = &share_btn_close {
            btn.set_onclick(None);
        }
        close_btn_close.set_onclick(None);
        overlay_close.remove();
        focus_canvas(&doc_close);
        COPY_SHEET_CLOSING.with(|c| c.set(true));
    }) as Box<dyn FnMut()>);
    close_btn.set_onclick(Some(on_close.as_ref().unchecked_ref()));
    let _ = row.append_child(&close_btn);

    let _ = card.append_child(&row);
    let _ = overlay.append_child(&card);
    let _ = body.append_child(&overlay);

    COPY_SHEET.with(|slot| {
        *slot.borrow_mut() = Some(ActiveCopySheet {
            overlay,
            copy_btn,
            share_btn: share_btn_slot,
            close_btn,
            _on_copy: on_copy,
            _on_share: on_share_slot,
            _on_close: on_close,
        });
    });
}

/// Share a rendered Thermal Exit Receipt PNG via Web Share Level 2 on touch/mobile
/// hosts when supported, otherwise download it via an automatic `<a download>` Blob URL.
#[allow(clippy::result_unit_err)]
pub fn share_or_download_png(
    filename: &str,
    bytes: &[u8],
) -> Result<crate::receipt_png::ReceiptShareOutcome, ()> {
    if bytes.is_empty() {
        return Err(());
    }
    let window = web_sys::window().ok_or(())?;
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::of1(&array.into());
    let blob_opts = web_sys::BlobPropertyBag::new();
    blob_opts.set_type("image/png");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &blob_opts)
        .map_err(|_| ())?;

    if crate::is_mobile_host() {
        let file_opts = web_sys::FilePropertyBag::new();
        file_opts.set_type("image/png");
        let file_parts = js_sys::Array::of1(&blob.clone().into());
        if let Ok(file) =
            web_sys::File::new_with_blob_sequence_and_options(&file_parts, filename, &file_opts)
        {
            let nav: JsValue = window.navigator().into();
            if let Ok(can_share_val) = js_sys::Reflect::get(&nav, &JsValue::from_str("canShare"))
                && let Ok(can_share_fn) = can_share_val.dyn_into::<js_sys::Function>()
                && let Ok(share_val) = js_sys::Reflect::get(&nav, &JsValue::from_str("share"))
                && let Ok(share_fn) = share_val.dyn_into::<js_sys::Function>()
            {
                let files = js_sys::Array::of1(&file.into());
                let payload = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&payload, &JsValue::from_str("files"), &files);
                let _ = js_sys::Reflect::set(
                    &payload,
                    &JsValue::from_str("title"),
                    &JsValue::from_str("P0NIC Exit Receipt"),
                );
                let allowed = can_share_fn
                    .call1(&nav, &payload)
                    .ok()
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if allowed && let Ok(ret) = share_fn.call1(&nav, &payload) {
                    swallow_promise(ret);
                    return Ok(crate::receipt_png::ReceiptShareOutcome::Shared);
                }
            }
        }
    }

    let document = window.document().ok_or(())?;
    let body = document.body().ok_or(())?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|_| ())?;
    let anchor = document
        .create_element("a")
        .map_err(|_| ())?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| ())?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    anchor
        .style()
        .set_css_text("position:fixed;top:-9999px;left:-9999px;opacity:0;");
    if body.append_child(&anchor).is_err() {
        let _ = web_sys::Url::revoke_object_url(&url);
        return Err(());
    }
    anchor.click();
    anchor.remove();
    focus_canvas(&document);

    let url_revoke = url.clone();
    let revoke_cb = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url_revoke);
    });
    let scheduled = revoke_cb.dyn_ref::<js_sys::Function>().is_some_and(|func| {
        window
            .set_timeout_with_callback_and_timeout_and_arguments_0(func, 10_000)
            .is_ok()
    });
    if !scheduled {
        let _ = web_sys::Url::revoke_object_url(&url);
    }
    Ok(crate::receipt_png::ReceiptShareOutcome::Downloaded)
}
