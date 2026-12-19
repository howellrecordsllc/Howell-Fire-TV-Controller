# Windows 11 checks for version 1.1.0

Check the installed build before sharing the release. The automated tests use simulated devices.

### Automated checks for this build

- The Rust host build and 24 tests passed on Linux. Tests used isolated local TCP listeners and a temporary executable to cover unresponsive, missing, owned, and borrowed servers, ADB version conflicts, lost processes and approval errors.
- The Windows x64 release cross-compiled with the Windows job object APIs. The unsigned NSIS installer was extracted and the executable, loader, supplied documents and setup artwork were checked against the build inputs.
- The UI tests passed against the source page and the packaged interface with a simulated ADB bridge. Release screenshots use sample data.

### Browser Remote

Automated tests used the real HTTP service on loopback, simulated ADB and a test bridge in place of native Windows IPC. Playwright decoded the panel QR, exercised Chromium and WebKit, and checked the actions recorded for each fake device. The Rust fixture marked ignored is invoked separately by tests/browser.cjs.

- [ ] Check that startup opens no Browser Remote listener. Verify both saved TVs on the PC and confirm edited names appear in the browser.
- [ ] Use the home adapter, allow private network access only, scan the QR with iPhone Safari and rotate, fold and unfold. Try a new manual code in Android Chrome. Check that guest Wi-Fi cannot reach your home devices.
- [ ] Keep Windows on Living Room and select Bedroom on the phone. Press Right once. Only Bedroom should move one tile. Switch the phone to Living Room and launch YouTube. Check the other room remains unchanged and try desktop navigation again.
- [ ] Test mute, volume, text entry and microphone remain unavailable. Check real TV playback, Fire TV Home and linked Howell Home.
- [ ] Take the TV offline, then disconnect phone Wi-Fi and restore it. Check status and no delayed inputs. Revoke one browser and verify the other still works. Turn Off, retry the old address, restart Windows controller and verify sharing remains off.

### Windows checks still required

Installation, process cleanup on a real Windows exit or crash, and physical Fire TV connections still need to be verified. Run these checks before publishing.

- [ ] Close any older controller. Run the x64 installer under the same Windows account. Open the help menu and check for version 1.1.0.
- [ ] Check the Howell Records crest on the installer, welcome and finish pages, the taskbar, desktop, Start menu, and app header. Check Howell Records LLC and 1.1.0 in Installed apps.
- [ ] Check your saved theme, ADB setup and room settings. A clean Windows profile should show blank TV addresses. On a new profile, set up ADB before connecting.
- [ ] Confirm the physical Bedroom TV's current address and identity. Approve only your own PC. Verify Living Room separately before using it.
- [ ] Put both launchers on tiles with space to move right. Select Bedroom and tap Right once. Verify that only Bedroom moves one spot.
- [ ] With Bedroom connected, confirm the keyboard, microphone and three sound controls show Coming soon. Click the disabled areas several times. Check for no dialog, no volume change, no crash and no lost connection. Tap Left and verify that Bedroom responds once without reconnecting.
- [ ] Switch from Media to Apps to Channels and back. Verify those five controls remain disabled. Check playback with a non-sensitive video. Try a locally installed app from All apps.
- [ ] Switch to the verified Living Room. Check the other TV stays put when navigating. Confirm the disabled controls remain unavailable.
- [ ] Open Themes → Room names. Confirm TV 1 and TV 2 show the expected addresses. Set TV 1 to Studio with the title Howell Records Studio. Set TV 2 to Lounge with the title Family Lounge. Cancel once, verify the original names and repeat using Apply changes.
- [ ] Check the tabs, selected title, other room status, All apps and address prompts. Make sure the physical TVs did not change during editing. Select Studio, tap Right and verify that only TV 1 moves. Repeat on Lounge for TV 2.
- [ ] Try a duplicate tab name. Saving should be disabled. Cancel and confirm existing names persist. Try Reset names and cancel to leave the names unchanged.
- [ ] Change a theme, save it and restart. Confirm both names and titles are still correct. Check that it persisted and that the remote requires verification before sending input again.
- [ ] Check the downloaded installer SHA-256 against the release notes. Review the public files and the included artwork and notices before publishing. Keep room data, private keys and personal screenshots out of the repository.

## ADB connection checks for v1.1.0

Use a trusted Windows 11 x64 PC and a TV you own. Confirm its current IP and identity for every connection. Observe the process IDs in Task Manager → Details. Never end a process owned by another program.

- [ ] **Cold start.** With no adb.exe running, open the controller and test the chosen ADB installation. No server should start until Connect → Check identity. Connect, approve, navigate once, then close the app. No adb.exe should remain once the controller exits.
- [ ] **Reuse.** Start a compatible ADB server in another tool. Note its PID. Connect and close the controller. Confirm that the same PID is still running and that the other tool still works. If versions conflict, confirm the controller asks for a matching adb.exe without shutting the server down.
- [ ] **Approval.** On a TV that has not authorized the PC, leave the prompt pending. Confirm the controller asks you to allow USB debugging. Only approve your own PC. Then reconnect, verify identity, and test navigation.
- [ ] **Lost server.** In the isolated cold-start case, end only the controller's adb.exe. Press Right once. Expect recovery or a clear reconnect message within about 15 seconds, with no delayed or duplicate press. Reconnect and check that one new press moves only the selected TV.
- [ ] **Tool change.** Switch to another trusted copy in Set up ADB. Check that the prior owned process exits and both rooms require verification. The new process should use the newly selected path.
- [ ] **Unexpected exit.** In the cold-start case end HowellFireTV.exe in Task Manager. Confirm its ADB process disappears. Repeat while borrowing a server and confirm the borrowed PID survives.
- [ ] **Unresponsive server.** Run the automated silent-listener test on a development machine. Confirm the local restart message is distinct from the TV timeout and approval messages. Do not deliberately exhaust Windows network ports.
- [ ] **Packaging.** Check the owl/play icon at 100% and 150% display scale and verify Howell Records artwork on the welcome, progress and finish screens. Confirm version 1.1.0 and unchanged rooms, theme and shortcuts after updating.
