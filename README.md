# Howell Fire TV Controller

**Version 1.0.0** · Windows 11 x64 · First public release

A Windows 11 x64 remote for Fire TV. Pick a room, navigate with your keyboard or mouse, and open apps over your local network. The desktop app uses Tauri 2 and Android Debug Bridge (ADB). No emulator, helper APK or running AI assistant is required.

Get the Windows installer from **Releases**. See the [release notes](RELEASE-NOTES.md) for the installer checksum and [Quick Start](Quick-Start.txt) for pairing instructions.

## What's available

- Give each of the two rooms its own tab name and display name. Verify the address and device before enabling each remote.
- Navigate with the on-screen directional pad or the arrow keys. Enter selects and Esc goes back. Rewind, play/pause, fast-forward and channel controls are available.
- Open installed apps, link a launcher, edit app icons and customize the controller with 24 built-in themes.

**Coming soon** · TV keyboard text entry, microphone, volume up, volume down and mute are disabled. Use your physical remote for sound. A previous version could crash during volume control. The app now blocks these commands before ADB. The underlying issue is still open.

## Install or update

1. Close the previous controller, then run `Howell-Fire-TV-Controller-1.0.0-x64-Setup.exe` in the same Windows account. Setup is per user and unsigned. The existing room file, shortcut links and icon choices stay in the same profile. New profiles have blank TV addresses.
2. Make sure Microsoft Edge WebView2 is available. Use the gear and **Set up ADB** to point to your existing Android SDK Platform-Tools installation, or choose a Windows Platform-Tools ZIP from Google. Use **Test and save**. The installer does not bundle ADB.
3. Choose a room and check the current IP on the physical TV under **Settings → My Fire TV → About → Network**. Enter that address in **Connect**, verify the selected device and approve your PC only on the intended TV.
4. Put both TVs on their launchers with space to move right. Select the first tab (Bedroom by default) and press Right once. Check that only the first TV moved one tile. The desktop status confirms command delivery. Watch the TVs to verify the result.

See [Quick-Start.txt](Quick-Start.txt) for debugging setup, controls, launcher linking and troubleshooting. The desktop controller requires an AFT-series Fire TV that exposes a device identity and accepts network ADB on your trusted LAN. The app has two room slots and sends commands to the selected one. It does not mirror the TV.

## Name your rooms

Choose **Themes → Room names**. The editor shows the address associated with each slot. You can edit either room while disconnected.

| Field | Where it appears | Example |
| --- | --- | --- |
| Tab name | Room switcher, status, prompts and All apps | Studio |
| Display name | Top of the selected room’s screen in the controller | Howell Records Studio |

Tab names must be distinct and can have up to 20 characters. Display names can have up to 48. Use **Apply changes** to save both rooms on this computer. **Cancel** or **Esc** discards the draft. **Reset names** previews the original labels. Apply to keep them. The reset on the Colors tab only affects the theme.

Changing labels leaves TV addresses, identity checks, shortcuts and the launcher on the physical Fire TV unchanged.

![Room name editor and controller preview in offline demo mode](docs/appearance.png)

## Preview the remote and themes

Open [ui/index.html](ui/index.html) locally in Edge or Chrome and choose **Themes**. The browser demo runs offline with simulated rooms. Its preferences are separate from the installed controller.

- Start with one of eight solids, eight textured mattes or eight gradients. Howell Violet is the original look.
- Select **Customize** on any swatch to use it as a starting point. In **Custom**, select a finish, then choose a base color or a gradient stop. Drag in the color field, use the hue slider, open the system picker or enter six hex digits.
- Gradients take two or three colors. Use **+ Middle** to add a stop, reverse the colors with the arrows and change the angle from 0° to 360°. **Accent** changes Select, play/pause and primary actions.
- **Apply changes** saves the current look for both rooms on this computer. The app remembers the last applied custom theme of each finish. **Cancel**, **×** and **Esc** discard changes. **Reset** previews Howell Violet. Apply to keep it.
- The preview updates as you edit. While Appearance is open, remote keyboard shortcuts are paused. Arrow keys on the color field change saturation and brightness. Hold Shift for bigger steps.

## App library

**All apps** lists launchable packages and saved shortcuts for the current room. The 192 bundled icons are a catalog of possible matches. Search by name or package ID. Use **Review** for suggested matches. **Edit** lets you change names, select another icon or import a local image. These choices are shared by package ID, while each room keeps its own launch targets. The separate Howell Home and Fire TV Home buttons use verified activities. To link one, open the intended screen on the TV first, then use the gear.

## Storage and controls

The Windows app stores room IPs, hashed identities and linked components in local app data. WebView2 stores room labels and theme preferences under `howell.appearance.v1` and library choices by package ID. Themes change the controller window only. Uninstalling the program leaves local preferences in place.

For every action the controller specifies one ADB endpoint and checks its identity in the same device shell before performing the operation. Failed commands are never replayed automatically. Controls stay locked until the room is approved for that session. Channel and power behavior varies by TV and connected hardware.

## Working on appearance

Edit the three text files in [appearance](appearance). Then run the following commands from the repository root with Node.js installed.

    node tools/themes.cjs --preview
    node tools/themes.cjs --check

The first command syncs the theme code into the self-contained UI and generates an offline `Howell-Theme-Picker.html`. The second checks for differences. Keep the embedding markers at the start of each file. The checked-in UI already includes the theme code, so normal desktop builds need no front-end toolchain.

## Build from source

The source archive includes the Tauri 2 project, Cargo.lock, one self-contained front end, setup script, app icon, notices, and tests. It contains no ADB private keys, copied TV serials, project APKs, target directory, or saved device state.

To build on Windows with Rust for MSVC, Visual Studio C++ build tools, Windows SDK and WebView2, run the following in a developer terminal at the project root.

    cargo build --release --locked --target x86_64-pc-windows-msvc --manifest-path src-tauri/Cargo.toml

For the standard Tauri Windows installer, install Tauri CLI 2 and run the following from src-tauri on Windows.

    cargo install tauri-cli --version "^2" --locked
    cargo tauri build --target x86_64-pc-windows-msvc --bundles nsis

The delivered setup was cross-compiled using Rust 1.100.1, MinGW-w64, and NSIS 3.11 for amd64-unicode. To reproduce that packaging path from the project root on Linux with those tools on PATH, run the following.

    rustup target add x86_64-pc-windows-gnu
    cargo build --release --locked --target x86_64-pc-windows-gnu --manifest-path src-tauri/Cargo.toml
    makensis installer/setup.nsi

The GNU build expects the x64 WebView2Loader.dll next to the executable. The loader in this build matches the Microsoft.Web.WebView2 1.0.3800.47 SDK binary. Setup installs both files, the quick start, notices, shortcuts, and an uninstaller for the current account. ADB and the WebView2 runtime are separate prerequisites.

## Verification

Run the checks from the project root on Linux with Rust, sh, Node.js and Playwright. Install the browser test requirements locally if needed. Set CHROME to an installed Chromium executable to use it instead of a Playwright download.

    npm install --no-save --package-lock=false playwright
    npx playwright install chromium
    node tools/themes.cjs --check --preview

    cargo test --locked --manifest-path src-tauri/Cargo.toml
    node tests/ui.cjs
    node tests/desktop-ui.cjs
    node tests/adb-setup.cjs
    node tests/app-library.cjs
    node tests/matches.cjs
    node tests/themes.cjs
    node tests/room-names.cjs
    node tests/themes.cjs Howell-Theme-Picker.html

The browser suites use a simulation and mock Tauri transport. They exercise room isolation, identity checks in the UI, ADB setup, the icon catalog, editing and persistence, and the appearance picker. The [package fixtures](App-matches.json) cover 51 additional app mappings, including eight suggestions that require review. These tests use no real TV. Use the [Windows checklist](docs/TESTING.md) for the final device checks.

## Credits

[THIRD-PARTY.txt](THIRD-PARTY.txt) includes the bundled notices and icon sources. Service names and logos identify their respective apps. This independent controller has no affiliation with Amazon or the app publishers.

- [Fire TV ADB setup](https://developer.amazon.com/docs/fire-tv/connecting-adb-to-device)
- [Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools)
- [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)
- [Tauri Windows installer guide](https://v2.tauri.app/distribute/windows-installer/)
