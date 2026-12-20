# FolioQuest phone library

This Windows utility shares the PDFs directly in your selected FolioQuest library with paired devices on your Tailscale network. It runs only while its window is open. It does not share your notes, history, provider settings or subfolders.

## Pair a phone

1. Connect the PC and phone to Tailscale. In FolioQuest on Windows, choose **Library** and select the folder to share.
2. Double-click **Start Library.cmd**. Check the folder shown in the window. The chosen folder stays fixed until the bridge restarts.
3. Select **Show QR and code**. Scan from the phone's pairing screen if available, or select the full text and copy it into the phone app. The code disappears after 60 seconds. Treat it like a password. Avoid storing it in chat, screenshots or shared clipboard history.
4. Keep the PC awake and the window open while browsing. Opening a cloud-only PDF can trigger a OneDrive download on the PC and take longer.
5. Select **Stop sharing**, close the window, or run **Stop Library.cmd** to stop the bridge. **Replace code** revokes the previous code for future requests. Pair your phones again afterward. Files already downloaded remain on the phone.

## Requirements and troubleshooting

Use Windows with Python 3.12 or later, Tk and the Tailscale desktop client in its default Program Files location. Both python.exe and pythonw.exe must be on PATH. Optional Python packages qrcode and Pillow enable the in-memory QR image. The text code works without them.

The server binds only to the IPv4 address returned by Tailscale on TCP port 47836. It accepts Tailscale IPv4 clients with the pairing token. HTTP runs inside the Tailscale tunnel. Never forward the port to the public internet. If the phone cannot connect, check Tailscale connectivity and inbound access on that port from the phone. The utility does not edit firewall settings.

The token is generated locally and stored under %LOCALAPPDATA%\FolioQuest\library-token.dpapi using Windows current-user protection. The server reads the library path from preferences.json in that folder. Request logging is disabled.

## Verify

Run `python -B -m unittest -v` from the bridge folder. Tests use temporary files and an isolated loopback server. They do not share your real library.

## Optional OpenTunnel pairing

Choose **Library → Pair phone** in FolioQuest. Check the folder and choose **Start sharing**. Use **PC library → Scan QR** on Android or paste the full link from **Copy pairing link**. Closing the panel hides the QR and leaves sharing active. Reopen **Sharing** to show the QR again or stop the session. While sharing, closing the Windows reader keeps the same link active in the system tray. Click the tray icon or launch FolioQuest again to return. Choose **Sharing → Stop sharing** to disconnect. Android checks the saved connection when you return and retries while the PC status is visible. Restarting the PC or ending the process ends the session and requires a new link. This mode needs Python 3.12 or newer and Node.js 24 on PATH. FolioQuest draws the QR itself.

To use Windows providers, turn on **Allow PC models** before **Start sharing**. Pair with the new QR code. In an Android passage, choose **More → Explain → Options → Model → Use PC models**. Pick **Use PC selection** or choose a provider and model. Tap **Ask** to send the question and selected context through the PC. API keys stay on Windows. Anyone with the pairing link can spend provider credit while this option is on. The in-app session shares configured provider names and saved model IDs. Restart sharing and pair again to refresh them. Standalone launchers share PDFs only.

For a separate session that stays up after FolioQuest exits, use **Start OpenTunnel.cmd** and choose **Show QR and code** in its window. Both modes create a public HTTPS route with a random name, bound to a new loopback-only port. Anyone with the pairing link can browse and download the selected PDFs while sharing is active. Treat the link like a password.

Close the standalone bridge window to disconnect its route and stop serving. Each launch requires a new pairing code. The local SDK profile named folioquest can retain its tunnel identity between launches. Only the route and access token are session-specific. **Stop Library.cmd** stops both modes, including any other active FolioQuest bridge window for this Windows user.

This option needs Node.js 24 on PATH and the supplied opentunnel.mjs. It uses the official [OpenTunnel client SDK](https://github.com/anomalyco/opentunnel/tree/dev/packages/client) and does not require the CLI. To rebuild from source, run `npm ci --ignore-scripts`, then `node build-tunnel.mjs`. Run `node test-tunnel.mjs` for isolated simulated route tests.
