# Prism

Prism is a native Rust desktop utility using GPUI for monitoring and managing local workstation resources, processes, startup apps, storage, terminal sessions, and system tools. No WebView or JavaScript runtime is used by the desktop application.

## Recommended IDE Setup

[VS Code](https://code.visualstudio.com/) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer).

## Development

Install stable Rust and the native build tools: Visual Studio C++ Build Tools on Windows, or Xcode command-line tools on macOS. GPUI requires a GPU-supported desktop session.
The native macOS bundle targets macOS 11 or later.

The native crate remains in `src-tauri` to preserve the existing backend layout; it no longer depends on Tauri.

```sh
cargo run --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml --lib
cargo build --release --manifest-path src-tauri/Cargo.toml
```

`pnpm dev`, `pnpm check`, `pnpm test`, and `pnpm build` provide the same commands. Node/pnpm is only required for packaging helpers.

GPUI settings are stored in the user's configuration directory under `Prism/settings.json`. The existing command-knowledge SQLite database is reused. WebView local-storage preferences are not automatically imported.

The native UI retains the dark navy panels, resource accent colors, sidebar, charts, searchable/resizable grids, management actions, command palette (`Ctrl+K` / `Cmd+K`), and console. `F6` captures the window in Windows debug builds. Settings changes require Save; destructive management actions retain confirmation dialogs.

## Windows Packaging

```sh
pnpm install --frozen-lockfile
pnpm build:msix
```

This builds the native executable and packages it with the existing Store identity and icons.

## macOS Packaging

The default macOS bundle uses ad-hoc signing so local builds work without an Apple Developer certificate:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
pnpm build:macos
```

For distribution outside the App Store, install a `Developer ID Application` certificate and override the default identity for the build:

```sh
APPLE_SIGNING_IDENTITY="Developer ID Application: Name (TEAM_ID)" pnpm build:macos
```

The universal app is written to `src-tauri/target/bundle/Prism.app`. Notarization is a separate distribution step using Apple's `notarytool`; keep credentials in the local environment or CI secret store rather than project files. macOS builds must be validated on macOS; Windows checks do not certify the macOS binary.
