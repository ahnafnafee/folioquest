# FolioQuest user guide

[Project overview](../README.md) · [Android](../Android/README.md) · [Phone library](../bridge/README.md)

FolioQuest presents a research paper one passage at a time. The Windows reader uses Rust, Rune and PDFium. The Android reader uses Android's built-in PDF renderer. Both can read local files offline.

To pair a phone, open **Home → Pair phone** on Windows. Check the folder and choose **Start sharing**. On Android, use **Pair PC → Scan QR** or paste the link from **Copy pairing link**. Anyone with the link can browse and download PDFs while sharing is active. Closing the Windows reader pauses access to PDFs and models. The tunnel stays in the system tray. Click its icon or launch FolioQuest again to resume with the same link. Choose **Sharing → Stop sharing** to disconnect. Android checks the saved connection when you return and retries while the PC status is visible. Restarting the PC or ending the process ends the session and requires a new link. See the Phone Library README for the Python and Node.js setup.

Each new OpenTunnel pairing enables **PC models** by default. Anyone with the link can use the configured models and spend provider credit. Keys stay on the PC. Choose **PC models on** to disable model access before sharing. Paper sync still runs. With no models configured, sharing still works for PDFs. Android loads the PC selection when pairing. To change it, open **Settings → Models**. Changing the shared catalog on Windows requires a new sharing session.

**Android 15 and newer**  Install the APK and choose **Open a PDF** to read a document from your phone. To browse the PC library, launch **Start Library.cmd** in the **Phone Library** folder on the PC, then pair using **Pair PC** on the phone. Opened library papers sync their position, notes and annotations while paired. Open **More** for optional **Recall** or **Explain**. To use **Ask**, configure an OpenAI-compatible provider and model on the phone. The API key lasts for the session. See Android/README.md in the source tree or Phone Library/Android.md in the portable archive for setup.

Choose **Contents** or press **T** in the Windows reader to see the current section and jump to another. **Pages** shows page previews. On Android, tap the page counter or choose **More → Contents**. The **Passages** tab lists the current page’s text. Both readers keep your original position through multiple jumps. Use **Return** to go back. Headings are inferred from PDF text, so scans and unusual layouts may only have page links.

**Windows x64**  Extract the portable ZIP and open FolioQuest.exe. Keep pdfium.dll beside it. To build from source, follow the steps below.

## Focus mode

On Windows and Android, choose **More → Home** to leave a paper at your saved position, or **More → Open PDF** to choose another file. Canceling the picker keeps the current paper open. On Windows, you can also click the FolioQuest logo or press **Ctrl+Home** to go home. **Ctrl+O** opens the file picker.

On Windows, choose **Library** on Home or **More → Library** while reading and select a folder of PDFs. Press Enter to open the first result on the displayed page. You can also drop a folder on the executable.

On Windows and in the Android PC library, select the sort field and direction above the results. Use the page selector to jump to any page of 24 papers. Windows also supports Page Up and Page Down. Searching and browsing remember separate sort orders. Relevance prioritizes title matches. When Paper Library citation data is available, you can also search and sort by first author, publication year or venue. Missing values appear last.

Focus is the default for new installations. New papers start at the first passage after a recognized abstract heading. Existing papers resume at the saved passage. Open **More → Paper → Pages** for a short list of previews. The current page is marked. Choose a preview or move through earlier and later pages. To jump directly to page 12, press **Ctrl+F** and enter `#12`.

- Press **Right** to keep reading without interruptions. Recall is **On demand** by default. Choose **More → Reading → Recall this passage** to review the current idea. Typing is optional. Press **Enter** to see the original wording. For scheduled pauses, choose one, three or five passages under **More → Customize → Reading mode → Recall**.
- Press **R** to reread the current group. **H** brings up nearby context. Press **Esc** to return.
- Press **D** to step through a dense passage with the arrow keys. This splits the original wording using punctuation, connecting words and length. It can split a phrase in the middle. Use **Ctrl+F** to find other uses of a term, then **Return to place** after jumping.
- **Space** reads just the current passage in Focus. Other reading modes speak to the end of the page.

## Paper sync

While both apps are paired and the Android reader is in the foreground, FolioQuest checks for changes about every 15 seconds. Only opened library PDFs are copied to the phone. Open a paper from **PC library** to include an existing offline copy. The offline cache holds up to eight papers or 512 MiB. Free a slot if automatic downloads stop. Phone-only files are never uploaded.

Progress, notes, highlights, bookmarks, comments and **Got it** marks sync separately from the PDF. Reopen a paper to resume at the newest position. Windows also offers **Continue from phone** while you read. Different PDF text layouts can shift the exact passage. Offline edits retry after reconnection. Independent notes merge, and the most recent timestamp wins for the same item. Keep both clocks accurate.

Anyone with the pairing link can read and change shared notes and progress. Protect the link. Closing the Windows reader pauses its embedded bridge. Stopping sharing disconnects it but leaves downloaded papers and local notes intact.

## Resume a paper

Windows saves your position as you read. Use **Ctrl+S** or **More → Paper → Save place** for confirmation. Open **Recent** to see the last ten paths and their saved positions. Select × beside a title to remove just that paper. Undo restores the entry. Hover over a shortened title to read it in full. Clearing the list keeps each paper's journal. Reopen the same PDF to use it again.

Android keeps up to eight private offline copies within 512 MiB. Use **Recent papers** to switch papers. Removing an entry also removes its offline copy and saved position. The original stays where you opened it. Opened library papers sync their position, notes and annotations while paired.

## Pick up the thread

Tap **Got it** when an idea clicks. The reader saves it with this paper and leaves you on the same passage. Tap again to undo. As you keep reading, use the short cue to bring that idea back alongside the new passage. A shared term is a hint about what to look for, not evidence that the authors made a particular claim.

**AI recap** asks your selected model for two short sentences. **Earlier** reminds you of your last **Got it** idea, or the previous passage if you have no earlier mark. **Now** explains what the current passage adds. Tapping the recap or its idea cue sends those excerpts to the selected model, which may run remotely. Your notes and the rest of the PDF stay out of this request. If the model is unavailable, you get short local excerpts. Returning to the reader keeps your place. You can keep reading without marking anything or answering questions.

## Annotate a selection

Drag across a phrase in the Windows reader. On Android, long-press the text, adjust the handles and tap **Annotate**.

- **Highlight** adds a gold background.
- **Bookmark** underlines the selection and saves a place to revisit.
- **Comment** keeps your thoughts with the quote in the annotations list.
- **Sticky note** highlights the quote and shows a note below the passage.

On Windows, use **More → Paper → Annotations & notes**. On Android, use **More → Annotations**. Choose an entry to return to the passage, edit your writing or remove the annotation. With text selected on Windows, **B** bookmarks the quote and **N** writes a sticky note.

Annotations leave the original PDF unchanged. Windows includes them in exported HTML. Pairing also shares annotations for opened library papers.

## Explain selection

Drag across words on Windows and choose **Explain selection** or press **E**. Press **Esc** to clear the highlight. On Android, long-press a word, adjust the handles and choose **Explain selection**. Add a question if you want, check the model and context, then choose **Ask**. The default context is the selected text alone.

![A highlighted phrase and the Explain selection action](screenshots/selection.png)

## Optional explanations

Choose **AI recap** for a brief reminder or **Recap** for local excerpts when no model is configured. Press **E** to explain the current passage, or press **D** and then **E** to focus on one part. Choose **Ask** to send the displayed context. You can add your own question first. Use **Settings → Models** to configure a provider separately.

Build up shows one step at a time. Use **Next step** and **Previous step** or the arrow keys to move within an answer. **Back** or **Esc** returns to the prior explanation or the reading view that opened it. If a model ignores the requested format, read the plain response and check it against the original.

On Android, tap an inline image to enlarge it. Pinch to zoom and drag to pan. Open **View Figure** or **View Table** to see the caption and check the full PDF page. The guide shows the original page when it cannot isolate the image.

When FolioQuest detects a figure or table on Windows, click the preview or **Enlarge** to inspect it locally. Point to a detail and roll the mouse wheel to zoom there. You can also use **+** and **−** to zoom and drag to pan. Select **Fit** or press **0** to reset the view. Click outside the image, choose **Close** or press **Esc** to return.

Choose **Explain figure** and review the selected provider and context. **Ask with text only** sends the caption and selected text context without the image. For a caption-based explanation, keep the scope at the current passage. **Ask with image** also uploads the preview to the chosen provider. Check the whole preview first, since it can include the entire page. Zooming in does not change what gets sent.

**FlowGate** lets you edit the research question. It asks for a method you might borrow and evidence for or against your hypothesis. **Q** starts a quick check. Pick an answer with 1, 2 or 3 and explain your choice aloud or in the window. Enter reveals the reasoning. Typed practice answers stay in memory and are never included in requests. Press Esc to return.

On Windows, **Settings → Models** lists the current provider’s models. Choose **Change provider** to switch. To connect the Anthropic API, put the absolute path of a local env file in `%LOCALAPPDATA%\FolioQuest\anthropic-key-path.txt`. The env file should contain `CLAUDE_API_KEY` or `ANTHROPIC_API_KEY`. Restart FolioQuest. The first time the file is configured, the reader selects Sonnet 5.5. Later model choices are preserved. Keep the env file private.

The provider menu includes LM Studio, Ollama, a configurable local port and OpenAI. Use Refresh models or enter an exact model ID. Select a text generation model. The local connectors use a loopback server with a compatible /v1/chat/completions endpoint. The default ports are 3002, 11434 and 1234. The hosted connector uses the Responses API. Set OPENAI_API_KEY in the environment before starting the app. FOLIO_LOCAL_API_KEY is optional for local servers.

FolioQuest also reads provider and model entries from ~/.config/opencode/opencode.json and the providers sections of ~/.dsh/profiles/{desktop,headless,web}/cordis.patch.yml when opening Explain. These entries depend on the corresponding local key files or environment variables and reachable endpoints. A configured model can still be offline or incompatible. Refresh queries only the selected provider. There is no automatic fallback.

The default scope includes the current passage. Previous 3 adds up to three preceding passages. All so far includes everything up to the current passage. Whole paper includes all extracted text including OCR, without figures. The target is repeated separately. The app rejects inputs over 2 MB and the selected model can have a smaller context limit. Try a smaller scope if a request fails. Cancel stops waiting but a server may continue processing.

## Build on Windows

1. Extract the entire archive to a short local path, for example `C:\FolioQuest`. Do not run scripts inside the ZIP.
2. Install [Visual Studio Build Tools 2022](https://visualstudio.microsoft.com/downloads/) with **Desktop development with C++**, the MSVC x64 tools and a Windows SDK. Install [rustup for Windows MSVC](https://rustup.rs/) and Git. The repository selects Rust 1.99.1. Reopen the terminal after installing.
3. Double-click `Build.cmd`. The first build needs internet access, disk space for Cargo dependencies, and time to compile Rune. The build downloads the pinned Windows PDFium wheel from PyPI, checks its SHA-256 digest, copies the DLL and notices, checks the supplied Cargo lockfile, runs native tests, and builds the application. If PowerShell script execution is restricted, use the workflow below or an approved development environment.
4. After a successful build, launch `dist\FolioQuest\FolioQuest.exe`. Keep the DLL beside the executable. The folder is portable. The build also writes `dist\folioquest-windows-x64.zip`.

For a terminal build use `powershell.exe -NoProfile -File .\tools\Build.ps1`. The script stops on build or test failure. Keep the supplied Cargo.lock for repeat builds.

### Alternative Windows build

The [Windows build](https://github.com/ahnafnafee/folioquest/actions/workflows/windows.yml) runs on push and manual dispatch. Download the artifact from a successful run, then extract the portable ZIP.

## First reading session

Open a PDF, or drop it onto the executable in File Explorer. If you see a **Start at Abstract** button, use it to skip the title page. The **Return to place** button preserves the prior location on a jump.

- **Guided** keeps earlier text visible. **I'm lost** shows the preceding passage and earlier passages with shared terms. Links use literal overlap and may be unrelated. They are suggestions, not generated scientific explanations.
- **Quiet** removes secondary controls. Switch back through **Customize**. The **Previous passage** setting independently controls the previous text.
- **Clue hunt** offers an optional missing-word challenge. The original passage is always available. Pick a round length of 1, 3, 5 or 8 distinct clues. There is no timer or missed-answer penalty. A matching word does not establish full understanding.
- **Customize** adjusts font, size, width, line spacing, theme, reading style, Windows voice rate, and word pace. Google Sans is the default. Select **Verdana** under **Text and spacing** to switch back.
- Open **Customize → Theme** to see light and dark previews. Slack uses plum accents and GitHub uses blue on neutral backgrounds. **High Contrast** adds stronger outlines. **Blue** uses shades of one hue. A checkmark identifies your current choice.
- **Source** renders the original page. Check this for superscripts, equations, pictures, table cells and multi-column ordering. Zoom and scroll to inspect details.
- **OCR** reads the current page or all pages with no text layer. Windows OCR uses an installed profile language. Pages that could not be recognized keep their source. Review OCR against the page. Restore the PDF text layer in Source if needed. OCR and speech require Windows PowerShell and supported local Windows components.
- **Listen** uses the default Windows System.Speech voice. Moving to a different passage stops speech. **One word** offers self-paced centered playback. One-word view uses the extracted text, so pictures and formula images require Source.
- **Export** saves a standalone HTML reading edition with the full extracted text, saved notes, current type settings and a copy of the original PDF. Open it in a browser. Use its print button to save a PDF of the reading text. The original source button uses the embedded PDF in a new tab. A printed copy does not embed the source. If your browser blocks a new tab, use the source file in the desktop app.

## Shortcuts

| Key | Action |
|---|---|
| Ctrl+O | Open a PDF |
| Left and right | Move one passage |
| Page Up and Page Down | Move one page |
| Ctrl+F | Find words or type #12 to jump to page 12 |
| B / N | Bookmark / edit note |
| H | Pick up the thread |
| Space | Start or stop speech, or play and pause in One word |
| Esc | Return to the reader |
| Enter | Confirm search, password or note |

While editing, use **Left** and **Right** to move the caret, hold **Ctrl** to move by word, or press **Home** and **End** to jump to either end. Hold **Shift** with those keys to select text. **Ctrl+A** selects everything. Use **Ctrl+C**, **Ctrl+X** and **Ctrl+V** to copy, cut and paste. Passwords cannot be copied or cut. Save a blank note to remove it. Search lists up to 30 matches.

## Data and limitations

- PDF extraction, reading, phrase splitting, saved guides and notes work offline. Model discovery contacts the selected server. Sending an explanation request shares the text in the selected scope, target, prompt and optional question with that provider. FlowGate also sends your research question. Even a loopback server may forward requests. The app does not attach PDF files, paths or saved notes to requests. Preferences save provider and model identifiers and the research question, without credentials. There is no cloud synchronization.
- Recently opened paths and preferences are in `%LOCALAPPDATA%\FolioQuest\preferences.json`. Progress, paths, bookmarks, clues, annotations and recognized OCR are stored in a per-document JSON file there. Editing a source PDF creates a new content ID. Clearing recent paths leaves the per-document journal. Close the app and delete that directory to erase all saved state.
- Passwords are used for opening and rendering, not written to the journal. Journals, notes, temporary render files and exported reading text are **not encrypted**. Temporary page images normally disappear when the book closes. A crash may leave them in the Windows temp folder. Use trusted PDFs and protect sensitive exports. This build has no separate PDF sandbox.
- Some files have missing fonts, image-only formulas, hidden text, custom encodings, rotations or complex layouts. No automated extraction guarantees perfect ordering or all visual information. Compare with Source. File permissions and unsupported encryption may prevent access. OCR can be slow and imperfect. Very large files may exhaust memory. The app does not create a summary or an AI-authored game narrative.
- This is an experimental accessibility tool. It has not been clinically validated.

## Verification

Build.ps1 runs Cargo tests with the packaged PDFium DLL. The test fixtures are `tests/layout.pdf` (two columns, image-only text, then a final page) and `tests/locked.pdf` (test password `paper`). After building, manually check OCR on page 2, local speech, search for #3, note saving, closing and reopening, an export, and the original PDF button. See CHECKS.md for the tests completed before packaging.

Developer-only reference check, independent of the Rust app, requires Python and pypdfium2 5.13.0. Run `python tools/check_pdf.py` to exercise the same PDFium C calls on the included fixtures.


## Screenshots

These examples use a synthetic paper about cycling. [Watch the 16-second teaser with sound](../.github/assets/folioquest-demo.mp4).

![Selecting a phrase, zooming in on a figure and reading on Android](../.github/assets/folioquest-preview.webp)

### Reading a passage

![A single abstract passage with Explain, Back and Next](screenshots/passage.png)

### Following a figure

![The reader shows a chart below the passage](screenshots/windows.png)

![The expanded figure with zoom, fit and close controls](screenshots/zoom.png)

### Android

<img src="screenshots/android.png" alt="Reading on Android in a dark theme" width="320">
