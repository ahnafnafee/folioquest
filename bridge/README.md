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

Choose **Library → OpenTunnel** in FolioQuest or double-click **Start OpenTunnel.cmd** for a session without Tailscale. Review the selected directory and confirm before sharing. The bridge creates a public HTTPS route with a random name, bound to a new loopback-only port on the PC. Click **Show QR and code** and pair the phone. Anyone with the pairing code can list and download these PDFs while the window remains open. Do not put the code in a browser or share it publicly.

Close the window to disconnect its route and stop serving. Each launch requires a new pairing code. The local SDK profile named folioquest can retain its tunnel identity between launches. Only the route and access token are session-specific. **Stop Library.cmd** stops both modes, including any other active FolioQuest bridge window for this Windows user.

This option needs Node.js 24 on PATH and the supplied opentunnel.mjs. It uses the official [OpenTunnel client SDK](https://github.com/anomalyco/opentunnel/tree/dev/packages/client) and does not require the CLI. To rebuild from source, run `npm ci --ignore-scripts`, then `node build-tunnel.mjs`. Run `node test-tunnel.mjs` for isolated simulated route tests.
