// Touch ID (Mac) / Windows Hello sign-in for the Studio app.
// The password is kept in the system's own vault (Keychain on a Mac, Credential Manager on Windows),
// never in the page or in a file, and is handed back only after the fingerprint/face check passes.
//
// Flow: the sign-in page "stages" what was typed (kept in memory only); once Studio opens signed in,
// it asks "Use Touch ID next time?"; yes -> fingerprint check -> saved. Next time the sign-in page
// shows "Sign in with Touch ID" for that account -> fingerprint check -> the page fills and sends the form.

use std::sync::Mutex;

pub struct Staged(pub Mutex<Option<(String, String)>>);

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod imp {
    use robius_authentication::{BiometricStrength, Context, PolicyBuilder, Text, WindowsText};
    use std::sync::mpsc;

    const SERVICE: &str = "com.liftingupmedia.studio.signin";
    const INDEX: &str = "__accounts__";

    pub fn check(reason: &str) -> Result<(), String> {
        let policy = PolicyBuilder::new()
            .biometrics(Some(BiometricStrength::Strong))
            .password(true)
            .build()
            .ok_or("Touch ID is not available on this computer.")?;
        let text = Text {
            android: robius_authentication::AndroidText { title: "Studio", subtitle: None, description: None },
            apple: reason,
            windows: WindowsText::new_truncated("Studio", reason),
        };
        let (tx, rx) = mpsc::channel();
        Context::new(())
            .authenticate(text, &policy, move |r| { let _ = tx.send(r.is_ok()); })
            .map_err(|e| format!("{e:?}"))?;
        match rx.recv() { Ok(true) => Ok(()), _ => Err("cancelled".into()) }
    }

    fn entry(login: &str) -> Result<keyring::Entry, String> { keyring::Entry::new(SERVICE, login).map_err(|e| e.to_string()) }

    pub fn list() -> Vec<String> {
        entry(INDEX).ok().and_then(|e| e.get_password().ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    fn set_list(l: &[String]) { if let Ok(e) = entry(INDEX) { let _ = e.set_password(&serde_json::to_string(l).unwrap_or_default()); } }

    pub fn save(login: &str, pass: &str) -> Result<(), String> {
        entry(login)?.set_password(pass).map_err(|e| e.to_string())?;
        let mut l = list(); l.retain(|x| x != login); l.insert(0, login.to_string()); set_list(&l); Ok(())
    }
    pub fn read(login: &str) -> Result<String, String> { entry(login)?.get_password().map_err(|e| e.to_string()) }
    pub fn forget(login: &str) {
        if let Ok(e) = entry(login) { let _ = e.delete_credential(); }
        let mut l = list(); l.retain(|x| x != login); set_list(&l);
    }
    pub fn available() -> bool { true }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    pub fn check(_: &str) -> Result<(), String> { Err("Not available on this system.".into()) }
    pub fn list() -> Vec<String> { vec![] }
    pub fn save(_: &str, _: &str) -> Result<(), String> { Err("Not available on this system.".into()) }
    pub fn read(_: &str) -> Result<String, String> { Err("Not available on this system.".into()) }
    pub fn forget(_: &str) {}
    pub fn available() -> bool { false }
}

fn clean(login: &str) -> Result<String, String> {
    let l = login.trim();
    if l.is_empty() || l.len() > 120 { return Err("Missing account name.".into()); }
    Ok(l.to_string())
}

#[tauri::command]
pub fn bio_available() -> bool { imp::available() }

#[tauri::command]
pub fn bio_accounts() -> Vec<String> { imp::list() }

/// The sign-in page hands over what was typed; it stays in memory until Studio opens (or is replaced).
#[tauri::command]
pub fn bio_stage(state: tauri::State<'_, Staged>, login: String, password: String) {
    if let (Ok(l), true) = (clean(&login), !password.is_empty() && password.len() < 1024) {
        *state.0.lock().unwrap() = Some((l, password));
    }
}

/// Studio opened signed in: is there a sign-in waiting to be saved for Touch ID? (the account name only)
#[tauri::command]
pub fn bio_pending(state: tauri::State<'_, Staged>) -> Option<String> {
    let g = state.0.lock().unwrap();
    g.as_ref().and_then(|(l, _)| if imp::list().iter().any(|x| x == l) { None } else { Some(l.clone()) })
}

#[tauri::command]
pub fn bio_discard(state: tauri::State<'_, Staged>) { *state.0.lock().unwrap() = None; }

/// Save the staged sign-in after a fingerprint/face check.
#[tauri::command]
pub async fn bio_commit(state: tauri::State<'_, Staged>) -> Result<String, String> {
    let staged = state.0.lock().unwrap().take();
    let (login, pass) = staged.ok_or("Nothing to save.")?;
    let l2 = login.clone();
    tauri::async_runtime::spawn_blocking(move || {
        imp::check("turn on Touch ID sign-in for Studio")?;
        imp::save(&l2, &pass)
    }).await.map_err(|e| e.to_string())??;
    Ok(login)
}

/// Fingerprint/face check, then the saved password for that account.
#[tauri::command]
pub async fn bio_unlock(login: String) -> Result<String, String> {
    let l = clean(&login)?;
    if !imp::list().iter().any(|x| x == &l) { return Err("Touch ID is not set up for this account here.".into()); }
    tauri::async_runtime::spawn_blocking(move || {
        imp::check("sign in to Studio")?;
        imp::read(&l)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn bio_forget(login: String) { if let Ok(l) = clean(&login) { imp::forget(&l); } }
