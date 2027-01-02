# Settings

The Settings screen controls how Prism behaves and looks, and provides shortcuts
to native system tools. Open it from the **gear** button in the title bar.

## Open Settings

1. Select the **Settings** (gear) button in the title bar.
2. Choose a category from the list: **General**, **Terminal**, **Indexing**,
   **Storage**, **Tools**, or **About**.

## General

General settings control core behavior.

- **Theme** — **Prism** (default) is the app's own dark look. **System** matches
  your operating system: Windows 11 or macOS controls laid out like GAF Gallery
  with Bootstrap icons, text at the size of the system UI font, following your
  light or dark mode and accent color, and updating when you change them. The
  terminal keeps its own theme.
- **Start with Windows** — launch Prism automatically when Windows starts.
  Windows only.
- **Minimize to system tray** — minimize to the system tray instead of the
  taskbar. With this on, minimizing keeps Prism running in the
  background; click the tray icon to bring the window back. Closing exits Prism.
- **Confirm before killing processes** — show a confirmation dialog before ending
  a process. Leaving this on is safer.

## Terminal

Terminal settings apply to [Command Center](/prism/console/command-center):

- **Default shell** — PowerShell or CMD on Windows; zsh or bash on macOS.
- **Font family** and **Font size**.
- **Cursor style** — Block, Bar, or Underline.
- **Opacity**.
- **Theme** — Matrix, Midnight, or Slate.
- **History size**.
- **Command intelligence** — enable autocomplete suggestions and history.
- **Autocomplete delay** — how long to wait before showing suggestions.

## Indexing

Indexing settings control how often Prism refreshes its command knowledge used by
command intelligence:

- **Manual** — only index when requested.
- **Startup** — index once when the app starts.
- **Hourly** — refresh every hour.
- **Daily** — refresh once per day.

## Storage

Storage settings control where command knowledge data is stored.
Choose `default` to reuse the existing database, or enter an absolute SQLite
file path. Restart Prism after changing the location.

## Tools

The Tools category toggles the native tool shortcuts that appear in the sidebar.
Enabling a tool adds its shortcut; selecting the shortcut opens the corresponding
system utility. Labels depend on your platform:

- **Task Manager** / **Activity Monitor**
- **System Settings**
- **Disk Manager** / **Disk Utility**
- **Terminal**
- **Env Variables** / **Environment**
- **Snipping Tool** / **Screenshot**

## About

The About category shows product and version information and a link to the
website.

## Recommended Workflow

1. Decide on tray and startup behavior.
2. Configure the Terminal to your taste if you use Command Center.
3. Enable the native tool shortcuts you use most.

## Notes and Limitations

- **Start with Windows** applies to Windows.
- Settings are stored locally for the app on your computer.
- Select **Save** to apply changes. **Cancel** discards unsaved changes.
- The native app uses `Prism/settings.json` in your user configuration
  directory. Preferences from the former WebView are not automatically imported.

## Next Steps

- [Command Center](/prism/console/command-center)
- [Overview](/prism/overview)
