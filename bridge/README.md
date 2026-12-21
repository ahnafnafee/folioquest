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

Choose **Library → Pair phone** in FolioQuest. Check the folder and choose **Start sharing**. Use **PC library → Scan QR** on Android or paste the full link from **Copy pairing link**. Closing the panel hides the QR and leaves sharing active. Reopen **Sharing** to show the QR again or stop the session. Closing the Windows reader pauses access to PDFs and models. The tunnel stays in the system tray. Click its icon or launch FolioQuest again to resume with the same link. Choose **Sharing → Stop sharing** to disconnect. Android checks the saved connection when you return and retries while the PC status is visible. Restarting the PC or ending the process ends the session and requires a new link. This mode needs Python 3.12 or newer and Node.js 24 on PATH. FolioQuest draws the QR itself.

Each new OpenTunnel pairing enables **PC models** by default. Anyone with the link can use the configured models and spend provider credit. Keys stay on the PC. Choose **PC models on** to disable model access before sharing. Paper sync still runs. With no models configured, sharing still works for PDFs. Android loads the PC selection when pairing. To change it, open **Settings → Models**. Changing the shared catalog on Windows requires a new sharing session.

For a separate session that stays up after FolioQuest exits, use **Start OpenTunnel.cmd** and choose **Show QR and code** in its window. Both modes create a public HTTPS route with a random name, bound to a new loopback-only port. Anyone with the pairing link can browse and download the selected PDFs while sharing is active. Treat the link like a password.

Close the standalone bridge window to disconnect its route and stop serving. Each launch requires a new pairing code. The local SDK profile named folioquest can retain its tunnel identity between launches. Only the route and access token are session-specific. **Stop Library.cmd** stops both modes, including any other active FolioQuest bridge window for this Windows user.

This option needs Node.js 24 on PATH and the supplied opentunnel.mjs. It uses the official [OpenTunnel client SDK](https://github.com/anomalyco/opentunnel/tree/dev/packages/client) and does not require the CLI. To rebuild from source, run `npm ci --ignore-scripts`, then `node build-tunnel.mjs`. Run `node test-tunnel.mjs` for isolated simulated route tests.

## Paper sync

While both apps are paired and the Android reader is in the foreground, FolioQuest checks for changes about every 15 seconds. Only opened library PDFs are copied to the phone. Open a paper from **PC library** to include an existing offline copy. The offline cache holds up to eight papers or 512 MiB. Free a slot if automatic downloads stop. Phone-only files are never uploaded.

Progress, notes, highlights, bookmarks, comments and **Got it** marks sync separately from the PDF. Reopen a paper to resume at the newest position. Windows also offers **Continue from phone** while you read. Different PDF text layouts can shift the exact passage. Offline edits retry after reconnection. Independent notes merge, and the most recent timestamp wins for the same item. Keep both clocks accurate.

Anyone with the pairing link can read and change shared notes and progress. Protect the link. Closing the Windows reader pauses its embedded bridge. Stopping sharing disconnects it but leaves downloaded papers and local notes intact.
