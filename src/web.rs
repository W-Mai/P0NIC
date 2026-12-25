//! Web entry: the wasm-bindgen start hook that mounts the shared `install()`
//! on `mirui`'s native `WebCanvasSurface` with presentation scaling, game
//! input switches, and `requestAnimationFrame` runner.
//!
//! Only compiled for `wasm32`; native builds and `cargo fmt` see this file
//! without needing the wasm toolchain.

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::surface::web_canvas::WebCanvasSurface;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::input::InputMode;

/// Mounts the game on `<canvas id="mirui">` and starts the frame loop.
#[wasm_bindgen(start)]
pub fn start() {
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
pub fn open_copy_sheet(text: &str, zh: bool) {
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
    title.set_text_content(Some(if zh {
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
            {
                let _ = func.call1(&clip, &JsValue::from_str(&text_copy));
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
    on_copy.forget();
    let _ = row.append_child(&copy_btn);

    // Optional native Web Share button when available on mobile browsers.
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
                    let _ = func.call1(&nav, &payload);
                }
            }
        }) as Box<dyn FnMut()>);
        share_btn.set_onclick(Some(on_share.as_ref().unchecked_ref()));
        on_share.forget();
        let _ = row.append_child(&share_btn);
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
    let on_close = Closure::wrap(Box::new(move || {
        overlay_close.remove();
    }) as Box<dyn FnMut()>);
    close_btn.set_onclick(Some(on_close.as_ref().unchecked_ref()));
    on_close.forget();
    let _ = row.append_child(&close_btn);

    let _ = card.append_child(&row);
    let _ = overlay.append_child(&card);
    let _ = body.append_child(&overlay);
}
