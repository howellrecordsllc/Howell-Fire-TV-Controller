# Howell Fire TV Controller v1.1.0

**Browser Remote** lets you control saved Fire TVs from a phone, tablet or computer on the same private network. The Windows app still handles ADB using the v1.0.1 server management logic.

1. Close the previous version and run the unsigned Windows 11 x64 installer under the same account. Keep your existing WebView2 and Google Platform-Tools setup.
2. Verify each TV in Windows. Open **Browser Remote → Enable Browser Remote**. Keep the PC awake and the app running.
3. Scan the QR or enter the displayed address and eight-digit code. Choose a room above the D-pad. Each browser has its own selection. Navigation, playback, linked homes and searchable apps are available.

Sharing starts off. Each invitation lasts two minutes and works once. Five wrong guesses lock manual entry. Revoke browsers individually or use **Turn Off** to end all sessions. Failed taps are never queued. Volume, mute, microphone and TV text entry remain disabled.

**Use trusted private Wi-Fi only.** Local HTTP is unencrypted. Allow private networks only if Windows prompts. Never forward the port.

**Verification** · 24 Rust tests passed. Chromium and WebKit tested the local server with simulated TVs, including QR and manual pairing, routing, disconnection, revocation and shutdown. The installer was cross-compiled and extracted for inspection. Windows installation, real LAN access, iPhone Safari folded and unfolded, Android Chrome and physical TV response still need home testing. See docs/TESTING.md in the source ZIP.

**Installer SHA-256**

`2f421560ebd79f97a52bf025593b3ee69286fa472b6f01af2731bc6d1c45a994`
