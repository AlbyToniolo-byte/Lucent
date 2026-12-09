//! Files dropped from Explorer on the dock. Tauri's own drop handler is off for the dock (`dragDropEnabled: false`):
//! it turned WebView2's external drops off and hooked the child windows the webview had at creation, which the
//! hidden dock did not have yet, so every drop showed the « no » cursor. WebView2 now takes the drop, the page posts
//! the dropped `File` objects (`src/lib/fileDrop.ts`) and their real paths come back as `files:dropped`.

use serde_json::json;
use tauri::{Emitter, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2File, ICoreWebView2WebMessageReceivedEventArgs2};
use webview2_com::{WebMessageReceivedEventHandler, take_pwstr};
use windows::core::{Interface, PWSTR};

pub fn install(window: &WebviewWindow) {
    let target = window.clone();
    let _ = window.with_webview(move |webview| unsafe {
        let Ok(core) = webview.controller().CoreWebView2() else { return };
        let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut message = PWSTR::null();
            // Tauri's IPC messages pass through here too: only ours start with `lucent-drop:`.
            if args.TryGetWebMessageAsString(&mut message).is_err() {
                return Ok(());
            }
            let Some(id) = drop_id(&take_pwstr(message)) else { return Ok(()) };
            let objects = args.cast::<ICoreWebView2WebMessageReceivedEventArgs2>()?.AdditionalObjects()?;
            let mut count = 0u32;
            objects.Count(&mut count)?;
            let mut paths = Vec::new();
            for i in 0..count {
                let Ok(file) = objects.GetValueAtIndex(i).and_then(|o| o.cast::<ICoreWebView2File>()) else { continue };
                let mut path = PWSTR::null();
                if file.Path(&mut path).is_ok() {
                    paths.push(take_pwstr(path));
                }
            }
            let _ = target.emit_to(target.label(), "files:dropped", json!({ "id": id, "paths": paths }));
            Ok(())
        }));
        let mut token = 0i64;
        let _ = core.add_WebMessageReceived(&handler, &mut token);
    });
}

fn drop_id(message: &str) -> Option<u64> {
    message.strip_prefix("lucent-drop:")?.parse().ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_drop_messages() {
        assert_eq!(super::drop_id("lucent-drop:3"), Some(3));
        assert_eq!(super::drop_id(r#"{"cmd":"x"}"#), None);
        assert_eq!(super::drop_id("not json"), None);
    }
}
