# FolioQuest for Android

For Android 15 or later, install the [signed universal APK](https://github.com/ahnafnafee/folioquest/releases/latest/download/folioquest-android-universal.apk). A local debug build has a different signature. Uninstalling it clears local copies and progress.

## Reading

Tap the page and passage counter or choose **More → Contents**. **Pages** shows detected headings under their page numbers. **Passages** lets you jump within the current text page. Scans still have page links. The reader keeps your starting place through multiple jumps. Tap **Return to page** in the header to go back.

Swipe left across a passage to advance and right to go back. Scroll vertically to read long passages. Start away from the screen edges. Swipes pause during text selection.

Long-press a word in a passage or phrase and adjust the selection handles. Tap **Annotate** to highlight or bookmark the quote, add a comment, or pin a sticky note. Sticky notes show a preview below the passage. Tap that preview or **More → Annotations** to review, edit, or remove saved items. Choose **Go to passage** to jump back to the quote. Annotations are saved separately from the original PDF and sync for opened papers in the paired library.

For an explanation, tap **Explain selection** in the selection toolbar. The highlighted text is the default context. Add an optional question and tap **Ask** when ready.

Choose **Theme** on the home screen or **More → Reading settings → Theme** while reading. In the original page view, choose **More → Theme**. The thirteen color choices match Windows, including high-contrast and blue variants. Your phone remembers its choice. Original PDF pages keep their printed colors.

The app drawer and Recents use the selected book icon. Android launchers control icon caching and pinned shortcuts. If an older home-screen shortcut disappears after a theme switch, drag FolioQuest back from the app drawer.

FolioQuest previews numbered figures and tables inline when it finds a clear caption and image on the current or adjacent page. Tap the image to enlarge it. Pinch to zoom, drag to pan, or use the zoom and fit controls. **View Figure** or **View Table** searches farther through the paper and opens the caption and related passage. Choose **Show full page** to check the crop. If detection is uncertain, the guide shows the original page. **Return to passage** restores your place. This works offline.

Choose **Open a PDF** to browse Files, or choose FolioQuest when opening a PDF in another app. While reading, use **More → Open PDF** to switch documents or **More → Home** to see recent papers. Canceling the picker returns to the same spot. Resume remembers the current phrase or original-page mode.

Back and Next move through the paper. **More → Break it down** shows one phrase at a time. **More → Page and paper** shows the original page or starts the page over. Android Back leaves a phrase, original page, recall or figure before leaving the reader. Pages with no extractable text open in the original view.

**More → Reading settings** adjusts passage text from 16 to 36 sp. Choose a local TTF or OTF file such as Verdana up to 16 MiB. The app keeps a private copy until you replace it or switch back to Google Sans.

**More → Recall this passage** hides the source while you write what you remember. Tap **Compare with passage** to see both versions. The answer stays on that screen. There is no score or automatic interruption.

**Resume** opens your last paper. **Recent papers** shows where you stopped in each offline PDF. Tap a title to continue. The phone keeps up to eight PDFs in private app storage, up to 512 MiB total and 256 MiB per file. Your previous offline PDF carries over when you update. Older copies drop off first when space runs out. Reopening the same PDF restores your position even if you renamed it.

Tap the **×** beside a title to remove its offline copy, or choose **Clear recent papers** to remove every listed copy. Both actions ask for confirmation. Your original PDFs and saved positions stay intact. Reopen the same PDF to resume. This version has no password prompt or OCR.

## Optional explanations

Open **More → Explain** while reading a passage. **Options → Question** opens the question field directly. Choose **What do you need?** for a step-by-step explanation, plain language, definitions, a cycling game example, a connection to FlowGate or a quick check. **Context** defaults to this passage. You can include the previous three passages, everything so far or the whole paper.

Use **Settings → Models** on Home or **More → Reading settings → Models** in a passage to enter an OpenAI-compatible API base, model ID and optional API key. The phone can reach an HTTPS endpoint or your own server at a Tailscale IPv4 address, for example `http://100.64.0.1:1234/v1`. Use the actual address and port of your model server. Use **Set up on phone** for this direct connection. The app remembers the base and model ID, and holds the API key in memory for this activity only.

**Got it** marks an idea without interrupting reading. Tap **Undo** on a marked passage to remove it. Tap the idea cue or **More → AI recap** to ask your selected model how the earlier idea connects to this passage. This sends the last earlier marked idea (or previous passage) and the current text to that model. A paired PC may use a remote provider. Gemini Nano runs on the phone. Without a model, **Recap** shows local excerpts. For a custom question, use **More → Explain** and tap **Ask**. For figures and tables, **Explain the text** uses available caption and reference text. The model receives no page images. Check its answers against the original. Large context requests are limited to 400,000 characters.

## PC library

New pairings use the Windows model selection when sharing includes models. To change this, open **Settings → Models → Use PC models**. Pick **Use PC selection** or choose a provider and model. Tap **Ask** to send the question and selected context through the PC. API keys stay on Windows. Anyone with the pairing link can spend provider credit while this option is on. A standalone library bridge only shares PDFs. If the PC model list changes, stop sharing and pair again.

The library shows 24 papers per page. Tap the page count to jump to a page. Tap the sort field to choose a paper number, title, first author, publication year or venue when available. The arrow reverses the order. Search includes filenames and citation details. Search starts with relevance and remembers its sort separately from browsing.

Start the FolioQuest library bridge on your PC. Choose one route.

- **Tailscale** requires both devices on the same tailnet. The app accepts Tailscale IPv4 addresses on port 47836. HTTP relies on the Tailscale tunnel for transport security. Debug builds also accept 10.0.2.2 on that port for emulator tests.
- **OpenTunnel** starts from **Home → Pair phone** in the Windows reader. Confirm the folder with **Start sharing**. Scan the QR code or use **Copy pairing link** on Windows. OpenTunnel is optional and routes library traffic through the tunnel provider. Keep the tunnel active. Paste the full link in the form `https://<route>.<id>.opentunnel.xyz#<token>` with lowercase hostname labels and no explicit port, slash, path or query. HTTPS uses port 443.

Tap **Pair PC** and choose **Scan QR** to scan the code shown on the PC. Google Play services handles scanning without giving FolioQuest camera access. If the scanner is unavailable, paste the link and tap **Check link**. Confirm the displayed address matches the PC, then tap **Connect**. Filter titles and tap one to download that PDF. Keep the PC awake to open other papers.

**PC library** checks the saved link when you return to Home and periodically while the status is visible. **Paused** means you can reopen FolioQuest on Windows to restore access. **Offline** means the phone cannot reach the bridge. It will retry automatically and keep your pairing and PC model choice. If the PC rejects the pairing code, tap **Pair again** and scan the current QR code. To switch to another PC or route, choose **Forget PC** and pair again. This clears the link and PC model choice while keeping downloaded papers. The app refuses redirects and never switches routes automatically.

The pairing link contains a bearer credential. Keep it private. The app stores it in private preferences with backup disabled.

## Build

Use JDK 17, Android SDK platform 36, build tools 36, NDK 28.2.13676358 and rustup. From this folder on Windows, run the following commands.

```powershell
rustup toolchain install 1.99.1 --profile minimal --target aarch64-linux-android,x86_64-linux-android
cargo +1.99.1 test --locked --manifest-path rune/Cargo.toml --target-dir ../target/android-rune
./gradlew.bat assembleDebug
```

The APK appears at `build/outputs/apk/debug/FolioQuest-debug.apk`. Gradle builds the pinned Rune dependency and bundles arm64-v8a and x86_64 in one APK. The first build needs network access for uncached dependencies.

The app uses Rune element trees and the Rune layout engine through JNI. Rust declares the home screen, passage and original-page reader, navigation, reading tools, text settings, pairing and recall. For dynamic screens such as the PC library, recent papers, themes, figures and explanations, Java supplies the live controls and Rune lays out the rows and columns. Android draws the widgets and handles accessibility, text selection, the keyboard, scrolling, zoom gestures, system pickers, PDF rendering, storage and connections.

Run the offline pairing and passage checks in PowerShell from this folder.

```powershell
$sdkJar = "$env:ANDROID_HOME/platforms/android-36/android.jar"
& "$env:JAVA_HOME/bin/javac.exe" -encoding UTF-8 -d build/check -cp $sdkJar src/Library.java src/Passages.java src/Figures.java src/Model.java src/PageQuality.java src/MathText.java tests/MathTextTest.java tests/PairingTest.java tests/PassagesTest.java tests/FiguresTest.java tests/ModelTest.java
& "$env:JAVA_HOME/bin/java.exe" -cp "build/check;$sdkJar" app.folioquest.reader.PairingTest
& "$env:JAVA_HOME/bin/java.exe" -cp "build/check;$sdkJar" app.folioquest.reader.PassagesTest
& "$env:JAVA_HOME/bin/java.exe" -cp "build/check;$sdkJar" app.folioquest.reader.MathTextTest
& "$env:JAVA_HOME/bin/java.exe" -cp "build/check;$sdkJar" app.folioquest.reader.FiguresTest
& "$env:JAVA_HOME/bin/java.exe" -cp "build/check;$sdkJar" app.folioquest.reader.ModelTest
& "$env:JAVA_HOME/bin/javac.exe" -encoding UTF-8 -d build/check src/Palette.java tests/PaletteTest.java
& "$env:JAVA_HOME/bin/java.exe" -cp build/check app.folioquest.reader.PaletteTest
```

## Pixel layout matrix

With the eight synthetic PDFs under target/papers, a running test emulator, cached Gradle dependencies, agent-device, adb and Python with Pillow, run `python Android/tests/matrix.py emulator-5554` from the repository root. This creates a separate test application ID, opens the fixtures in the native reader and saves scaled view captures under Android/build/matrix. Inspect contact.png and interactions.png alongside log.txt. Page and passage indices in the log start at zero.

The reader shows the original page when it detects a persistent center gutter between two text blocks. This heuristic can miss irregular columns. Use More to check the original whenever the extracted order looks wrong. Tap the original page to open a full-screen viewer. Pinch or use the zoom buttons, then drag to pan. With a mouse, scroll the wheel to zoom around the pointer and drag with the primary button to pan. Fit restores the full page. Close or use Android Back to return to the same position.

## Equations

LaTeX in passages and explanations renders offline. Supported delimiters are `$...$`, `$$...$$`, `\(...\)` and `\[...\]`. Tap a formula in selectable text to enlarge it, then swipe across a wide formula. Selecting and copying text preserves its LaTeX. Unsupported expressions remain as text. A PDF text layer may contain only printed symbols, so open the original page to check the typeset equation.

## Paper sync

While both apps are paired and the Android reader is in the foreground, FolioQuest checks for changes about every 15 seconds. Only opened library PDFs are copied to the phone. Open a paper from **PC library** to include an existing offline copy. The offline cache holds up to eight papers or 512 MiB. Free a slot if automatic downloads stop. Phone-only files are never uploaded.

Progress, notes, highlights, bookmarks, comments and **Got it** marks sync separately from the PDF. Reopen a paper to resume at the newest position. Windows also offers **Continue from phone** while you read. Different PDF text layouts can shift the exact passage. Offline edits retry after reconnection. Independent notes merge, and the most recent timestamp wins for the same item. Keep both clocks accurate.

Anyone with the pairing link can read and change shared notes and progress. Protect the link. Closing the Windows reader pauses its embedded bridge. Stopping sharing disconnects it but leaves downloaded papers and local notes intact.

### On-device explanations

On a supported phone, choose **Settings → Models → Gemini Nano**. Confirm the model download if Android needs it. Use **Ask → Plain language** for a short summary or include the previous three passages to connect ideas. AICore runs the request on the phone. This choice persists across PC pairing and never retries a failed request through a remote provider. For long papers, narrow the context if the model runs out of space. Paired paper sync is independent of the model choice.
