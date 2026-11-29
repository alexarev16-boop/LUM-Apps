# Studio apps (Lifting Up Media)

The desktop app for Studio: a window on liftingupmedia.com/studio with
- a menu bar / tray icon (Open Studio, Talk to MAVIS, New invoice, Shoots),
- Cmd+Shift+M (Ctrl+Shift+M on Windows) to open MAVIS from anywhere,
- native notices from Studio's notification center, even with the window closed,
- links to other sites opening in the normal browser.

Nothing about any account lives here: people sign in on the site.

Every push to `main` builds the Mac (.dmg, Apple Silicon and Intel) and Windows
(.exe) installers on GitHub and publishes them as the latest release. Studio's
download page (`/studio/apps/`) always points at the latest ones.

The apps are not signed with paid certificates, so the first time:
- **Mac:** open the .dmg, drag Studio to Applications, open it. If macOS blocks it,
  go to System Settings → Privacy & Security → "Open Anyway".
- **Windows:** "More info" → "Run anyway".

Phones use the installable web app (Add to Home Screen on iPhone, Install on Android).
