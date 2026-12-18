# Howell Fire TV Controller · First public release

**Windows 11 x64 · v1.0.0**

Control a Fire TV from a Windows PC on the same home network. Choose a room, open apps and navigate using a mouse or keyboard. Customize the remote with 24 themes or mix your own colors and gradients.

## Make it yours

Open **Themes → Room names**. Give each room a short tab name and a longer display name. For example, your tab can say **Studio** while your controller screen says **Howell Records Studio**. Choose **Apply changes** to keep the labels on your PC. Pairing, app links, saved colors and the TV launcher stay in place.

## Install

Download `Howell-Fire-TV-Controller-1.0.0-x64-Setup.exe` from the release assets. Close the controller first if you're upgrading. Run Setup under the same Windows account to retain your preferences. The installer is unsigned.

You need Microsoft Edge WebView2 and a compatible Fire TV with network ADB enabled. Under the gear, use **Set up ADB** to select an existing copy or import the official Windows Platform-Tools ZIP from Google. Confirm the TV address and identity before enabling commands.

## Known limitations

- **Coming soon** · TV text entry, microphone, volume up, volume down and mute are disabled. A volume command could cause a crash and delay reconnection in an earlier build. Version 1.0.0 blocks these commands. The root cause remains open.
- Arrow keys, Enter, Esc and typing in local fields remain available. Use the TV remote for sound.
- The PC screen displays command status. It does not mirror video. Device support for channel, playback and power buttons varies.

## Make it yours

Open **Themes → Room names**. Give each room a short tab name and a longer display name. For example, your tab can say **Studio** while your controller screen says **Howell Records Studio**. Choose **Apply changes** to keep the labels on your PC. Pairing, app links, saved colors and the TV launcher stay in place.

## Installer SHA-256

```text
99be46206017310377d13c13a40648dd2edfa86c1cdf3114997b918b86a682de
```

To compare your copy, open PowerShell in the download folder and run

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath '.\Howell-Fire-TV-Controller-1.0.0-x64-Setup.exe'
```

If you report an issue, include your Fire TV model, Fire OS version and steps to reproduce it. Remove IP addresses, serial numbers, account details and debugging keys from reports.
