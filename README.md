<div align="center"><a name="readme-top"></a>

<img src="./assets/folioquest.png" alt="" height="72">

# FolioQuest

**Read a paper one idea at a time.**<br>
Follow a passage, inspect its figures, and pick up where you left off. Read local PDFs offline on Windows and Android.

[![Windows installer][windows-badge]](https://github.com/ahnafnafee/folioquest/releases/latest/download/folioquest-windows-x64-setup.exe)
[![Portable ZIP][portable-badge]](https://github.com/ahnafnafee/folioquest/releases/latest/download/folioquest-windows-x64.zip)
[![Download Android APK][android-badge]](https://github.com/ahnafnafee/folioquest/releases/latest/download/folioquest-android-universal.apk)

**[Download latest APK](https://github.com/ahnafnafee/folioquest/releases/latest/download/folioquest-android-universal.apk)** · [Quick Start](#quick-start) · [Phone library](#phone-library) · [Supported platforms](#supported-platforms) · [Features](#features) · [Screenshots](docs/user-guide.md#screenshots) · [Contributing](#contributing)

<a href="./.github/assets/folioquest-demo.mp4"><img src="./.github/assets/folioquest-preview.webp" alt="Watch FolioQuest select a phrase on Android, zoom into a figure on Windows and resume the same paper on a phone" width="100%"></a>

[Watch with sound](.github/assets/folioquest-demo.mp4) · [Vertical teaser](.github/assets/folioquest-story.mp4) · [Still image](.github/assets/trailer-poster.webp)

[![Windows build][ci-shield]][ci-link]
[![Star on GitHub][stars-shield]][stars-link]

</div>

<a id="quick-start"></a>

## 🚀 Quick Start

The download links point to the latest published release. This checkout uses [Rune](https://github.com/anomalyco/rune). The Windows reader uses Rune for its desktop interface. On Android, Rune lays out the reading screens and Android draws the text and controls. The screenshots and feature descriptions below cover the published reader. See [build and verification notes](CHECKS.md) for the migration.

<a id="windows"></a>

**Windows x64**

Run the [installer](https://github.com/ahnafnafee/folioquest/releases/latest/download/folioquest-windows-x64-setup.exe) to add Start menu and desktop shortcuts for your account. For a portable copy, download the [portable ZIP](https://github.com/ahnafnafee/folioquest/releases/latest/download/folioquest-windows-x64.zip). Extract it and keep `FolioQuest.exe` beside `pdfium.dll`. Open a PDF and press **Right** to advance or **H** to see the surrounding context.

To build locally, install [rustup for Windows MSVC](https://rustup.rs/), Git and [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with Desktop development with C++ and the Windows SDK. The repository selects Rust 1.99.1. The first build downloads the pinned Rune revision and PDFium runtime, runs the Windows tests and launches the reader.

```powershell
git clone https://github.com/ahnafnafee/folioquest.git
cd folioquest
.\Build.cmd
```

<a id="android"></a>

**Android 15 or newer**

Install the [signed universal APK](https://github.com/ahnafnafee/folioquest/releases/latest/download/folioquest-android-universal.apk). Tap **Open a PDF** to read a local file. Choose **Recent papers** to pick up where you stopped.

For development, install JDK 17, rustup and the Android SDK command-line tools. Set `ANDROID_HOME` to the SDK directory. From the repository root in PowerShell, install the SDK components and both Rust targets, then run Gradle.

```powershell
& "$env:ANDROID_HOME\cmdline-tools\latest\bin\sdkmanager.bat" "platforms;android-36" "build-tools;36.0.0" "ndk;28.2.13676358"
rustup toolchain install 1.99.1 --profile minimal --target aarch64-linux-android,x86_64-linux-android
cd Android
.\gradlew.bat assembleDebug
```

Gradle invokes Cargo and packages the native library for both ARM64 phones and x86-64 emulators in one APK under `Android/build/outputs/apk/debug/`. The debug APK uses a different signing key. Switching from debug to release requires uninstalling the debug app, which clears its local copies and progress. Keep your original PDFs.

<a id="phone-library"></a>

### Phone library

Choose a folder in the Windows library. Open **Phone Library → Start Library.cmd** on the PC, then **Pair PC** on Android to pair over Tailscale. For OpenTunnel, choose **Home → Pair phone → Start sharing** on Windows. Scan the QR with **Pair PC → Scan QR** on Android, or use **Copy pairing link**. Closing the Windows reader pauses access to PDFs and models. The tunnel stays in the system tray. Click its icon or launch FolioQuest again to resume with the same link. Choose **Sharing → Stop sharing** to disconnect. Android checks the saved connection when you return and retries while the PC status is visible. Restarting the PC or ending the process ends the session and requires a new link. See [pairing instructions](bridge/README.md) for prerequisites. The phone downloads a copy of the selected PDF. Opened library papers sync their position, notes and annotations while paired.

Each new OpenTunnel pairing enables **PC models** by default. Anyone with the link can use the configured models and spend provider credit. Keys stay on the PC. Choose **PC models on** to disable model access before sharing. Paper sync still runs. With no models configured, sharing still works for PDFs. Android loads the PC selection when pairing. To change it, open **Settings → Models**. Changing the shared catalog on Windows requires a new sharing session.

[Paper sync](docs/user-guide.md#paper-sync) copies only opened library papers. Anyone with the pairing link can read and edit their notes and progress.

<a id="supported-platforms"></a>

## Supported platforms

| | Windows x64 | Android 15+ |
| --- | --- | --- |
| Reading | Local PDFs and folders | Local PDFs and a paired PC library |
| Figures | Linked figure crops and original pages | Original pages with pinch zoom |
| Reading tools | Search, notes, bookmarks, speech, OCR and HTML export | Passage and phrase views, page tools and offline resume |
| Optional explanations | Text and supported image requests | Text and captions |

<a id="features"></a>

## ✨ Features

- [Focus mode](docs/user-guide.md#focus-mode) keeps one passage in view. Recall stays optional.
- **Equations** render offline in passages and explanations. Use `\(x_i^2\)` for inline math or `\[\frac{x\cdot y}{\|x\|\|y\|}\]` for a separate equation. Windows offers **Select LaTeX** for the source. On Android, tap an equation in a passage to enlarge it. PDFs often store positioned glyphs without LaTeX source. Use the original page to check those formulas.
- [Got it and Recap](docs/user-guide.md#pick-up-the-thread) let you mark an idea and ask your selected model how it connects to the current passage.
- [Explain selection](docs/user-guide.md#explain-selection) lets you highlight just the words you want help with and add a question.
- [Resume a paper](docs/user-guide.md#resume-a-paper) from your local history without changing the original PDF.
- [Explanations](docs/user-guide.md#optional-explanations) can start with one sentence or use earlier passages or the entire paper. Choose a model and review the context before sending.
- [Reading preferences](docs/user-guide.md#first-reading-session) include 13 themes (Blue Light by default), high-contrast options, adjustable text size and separate typography for page counters.
- [Keyboard shortcuts](docs/user-guide.md#shortcuts) let you reread a passage, follow a reference and get back to your place.

[User guide](docs/user-guide.md) · [Android guide](Android/README.md) · [Data and limitations](docs/user-guide.md#data-and-limitations)

<a id="contributing"></a>

## License

FolioQuest is source-available under [MITNC-1.0](LICENSE). The license excludes Anthropic, PBC and the related parties defined in Section 2. Third-party components retain their own licenses.

## Contributing

Each push or merge to `main` builds both readers. After the tests pass, the [release workflow][ci-link] publishes the [downloads](https://github.com/ahnafnafee/folioquest/releases/latest), SHA-256 checksums and build provenance. Pull requests run the builds without publishing.

For a reading or layout issue, include your platform, reading mode, theme, and the steps that led to it. A small synthetic PDF or a cropped screenshot helps reproduce the problem. Keep private papers, credentials and pairing codes out of reports.

[Browse open issues](https://github.com/ahnafnafee/folioquest/issues) · [Build and test notes](CHECKS.md) · [Reader walkthrough](UX-CHECKS.md)

### Top contributors

[![Top contributors](https://contrib.rocks/image?repo=ahnafnafee/folioquest&max=8&columns=8)](https://github.com/ahnafnafee/folioquest/graphs/contributors)

[See all contributors on GitHub](https://github.com/ahnafnafee/folioquest/graphs/contributors)

[Star on GitHub][stars-link] · [Back to top](#readme-top)

[windows-badge]: https://img.shields.io/badge/Windows-Setup-003F78?style=for-the-badge
[portable-badge]: https://img.shields.io/badge/Windows-Portable-003F78?style=for-the-badge
[android-badge]: https://img.shields.io/badge/Android-Download_APK-0757BD?logo=android&logoColor=white&style=for-the-badge
[ci-shield]: https://img.shields.io/github/actions/workflow/status/ahnafnafee/folioquest/windows.yml?branch=main&label=Windows&style=flat-square
[ci-link]: https://github.com/ahnafnafee/folioquest/actions/workflows/windows.yml
[stars-shield]: https://img.shields.io/github/stars/ahnafnafee/folioquest?style=flat-square
[stars-link]: https://github.com/ahnafnafee/folioquest/stargazers
