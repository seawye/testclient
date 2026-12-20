# testclient

Native Rust Minecraft client and offline-capable launcher.

## Structure

- `launcher/` — desktop launcher (`testclient-launcher.exe`) with offline account support
- `crates/` — native client (`testclient.exe`), renderer, world, protocol and gameplay modules
- `.github/workflows/build-windows.yml` — Windows x64 build workflow (launcher & client)
