// Studio for the desktop: one window on liftingupmedia.com/studio, a menu bar / tray icon,
// a keyboard shortcut for MAVIS and native notices from Studio's notification center.
// Nothing about the account lives here: signing in happens on the site, as in a browser.

mod bio;

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::PageLoadEvent,
    AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_opener::OpenerExt;

const SITE: &str = "https://liftingupmedia.com";
const HOSTS: [&str; 2] = ["liftingupmedia.com", "www.liftingupmedia.com"];
// The GitHub build this app came from; Studio compares it with the latest one to offer updates.
const BUILD: Option<&str> = option_env!("GITHUB_RUN_NUMBER");

fn boot_js() -> String {
    let n: u32 = BUILD.and_then(|b| b.parse().ok()).unwrap_or(0);
    format!("window.__LUM_APP_BUILD={n};try{{document.documentElement.classList.add('lum-desktop')}}catch(e){{}};{NOTICES_JS}")
}

// Runs on every Studio page inside the app: checks the notification center once a minute
// (even when the window is hidden) and shows new notes as native notices.
const NOTICES_JS: &str = r#"
(function(){
  if (window.__lumAppNotes) return; window.__lumAppNotes = 1;
  if (!/^\/(studio|invoices|mavis)(\/|$)/.test(location.pathname)) return;
  var KEY = 'lumAppLastNote', nonce = '';
  function last(){ var v = +localStorage.getItem(KEY) || 0; if (!v) { v = Math.floor(Date.now()/1000); localStorage.setItem(KEY, v); } return v; }
  function getNonce(){ return fetch('/wp-admin/admin-ajax.php?action=rest-nonce', {credentials:'same-origin'}).then(function(r){ return r.ok ? r.text() : ''; }).then(function(t){ nonce = /^[a-f0-9]{10}$/.test(t) ? t : ''; return nonce; }); }
  function notify(n){ var T = window.__TAURI__; if (!T || !T.notification) return;
    T.notification.isPermissionGranted().then(function(ok){ return ok || T.notification.requestPermission().then(function(p){ return p === 'granted'; }); })
      .then(function(ok){ if (ok) T.notification.sendNotification({ title: n.title || 'Studio', body: n.msg || '' }); }); }
  function check(){ (nonce ? Promise.resolve(nonce) : getNonce()).then(function(k){ if (!k) return;
    return fetch('/wp-json/lum-app/v1/notes?limit=10', {credentials:'same-origin', headers:{'X-WP-Nonce':k}}).then(function(r){ if (r.status === 403) { nonce = ''; return null; } return r.json(); })
      .then(function(j){ if (!j || !j.items) return; var since = last(), top = since;
        j.items.slice().reverse().forEach(function(n){ if (n.t > since) { notify(n); if (n.t > top) top = n.t; } });
        if (top > since) localStorage.setItem(KEY, top); }); }).catch(function(){}); }
  setTimeout(check, 4000); setInterval(check, 60000);
})();
"#;

fn on_site(url: &url::Url) -> bool {
    url.scheme() == "https" && url.host_str().map(|h| HOSTS.contains(&h)).unwrap_or(false)
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

fn show(app: &AppHandle, path: Option<&str>) {
    if let Some(w) = main_window(app) {
        if let Some(p) = path {
            if let Ok(u) = format!("{SITE}{p}").parse() {
                let _ = w.navigate(u);
            }
        }
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Cmd+Shift+M on a Mac, Ctrl+Shift+M on Windows: MAVIS from anywhere
    let cmd = if cfg!(target_os = "macos") { Modifiers::SUPER } else { Modifiers::CONTROL };
    let mavis_key = Shortcut::new(Some(cmd | Modifiers::SHIFT), Code::KeyM);

    tauri::Builder::default()
        .manage(bio::Staged(std::sync::Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![bio::bio_available, bio::bio_accounts, bio::bio_stage, bio::bio_pending, bio::bio_discard, bio::bio_commit, bio::bio_unlock, bio::bio_forget])
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show(app, None)))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, sc, ev| {
                    if ev.state() == ShortcutState::Pressed && sc == &mavis_key {
                        show(app, Some("/mavis/"));
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let handle = app.handle().clone();
            let start: tauri::Url = format!("{SITE}/studio/?source=desktop").parse().unwrap();

            let opener = handle.clone();
            let dl = handle.clone();
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(start))
                .title("Studio")
                .inner_size(1360.0, 880.0)
                .min_inner_size(400.0, 560.0)
                .initialization_script(boot_js())
                .on_navigation(move |url| {
                    // Studio stays in the app; every other site opens in the normal browser.
                    if on_site(url) || url.scheme() == "tauri" || url.scheme() == "about" {
                        return true;
                    }
                    let _ = opener.opener().open_url(url.as_str(), None::<&str>);
                    false
                })
                .on_download(move |_w, ev| {
                    // Files (PDFs, CSVs, backups) go to the Downloads folder and are shown in Finder / Explorer when done.
                    match ev {
                        tauri::webview::DownloadEvent::Requested { url, destination } => {
                            if let Ok(dir) = dl.path().download_dir() {
                                let name = destination
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .filter(|n| !n.is_empty())
                                    .or_else(|| url.path_segments().and_then(|mut s| s.next_back().map(|x| x.to_string())).filter(|n| !n.is_empty()))
                                    .unwrap_or_else(|| "download".to_string());
                                *destination = dir.join(name);
                            }
                        }
                        tauri::webview::DownloadEvent::Finished { path, success, .. } => {
                            if success {
                                if let Some(p) = path {
                                    let _ = dl.opener().reveal_item_in_dir(p);
                                }
                            }
                        }
                        _ => {}
                    }
                    true
                })
                .on_page_load(|w, p| {
                    if p.event() == PageLoadEvent::Finished {
                        let _ = w.eval("document.documentElement.classList.add('lum-desktop')");
                    }
                })
                .build()?;

            // Menu bar (macOS) / tray (Windows) icon
            let open_i = MenuItem::with_id(app, "open", "Open Studio", true, None::<&str>)?;
            let mavis_i = MenuItem::with_id(app, "mavis", "Talk to MAVIS", true, None::<&str>)?;
            let inv_i = MenuItem::with_id(app, "invoice", "New invoice", true, None::<&str>)?;
            let shoots_i = MenuItem::with_id(app, "shoots", "Shoots", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit Studio", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_i, &mavis_i, &inv_i, &shoots_i, &sep, &quit_i])?;
            let tray = TrayIconBuilder::with_id("studio");
            #[cfg(target_os = "macos")]
            let tray = tray.icon_templated(tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?);
            #[cfg(not(target_os = "macos"))]
            let tray = match app.default_window_icon() { Some(i) => tray.icon(i.clone()), None => tray };
            tray
                .tooltip("Studio")
                .menu(&menu)
                .show_menu_on_left_click(cfg!(target_os = "macos"))
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => show(app, None),
                    "mavis" => show(app, Some("/mavis/")),
                    "invoice" => show(app, Some("/invoices/#edit")),
                    "shoots" => show(app, Some("/studio/shoots/")),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show(tray.app_handle(), None);
                    }
                })
                .build(app)?;

            let _ = handle.global_shortcut().register(mavis_key);
            Ok(())
        })
        .on_window_event(|w, e| {
            // Closing the window keeps Studio running in the menu bar, so notices keep arriving.
            if let WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "main" {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Studio could not start")
        .run(|app, e| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = e {
                show(app, None);
            }
            let _ = (app, e);
        });
}
