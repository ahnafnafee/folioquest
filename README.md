<div align="center"><a name="readme-top"></a>

<img src="./assets/folioquest.png" alt="" height="72">

# FolioQuest

**Read a paper one idea at a time.**<br>
Follow a passage, inspect its figures, and pick up where you left off. Read local PDFs offline on Windows and Android.

[![Windows x64][windows-badge]](#windows)
[![Android 15+][android-badge]](#android)

[Quick Start](#quick-start) · [Phone library](#phone-library) · [Supported platforms](#supported-platforms) · [Features](#features) · [Screenshots](docs/user-guide.md#screenshots) · [Contributing](#contributing)

<a href="docs/user-guide.md#screenshots"><img src="./docs/screenshots/windows.png" alt="Windows reader showing a figure alongside the passage that cites it" width="74%"></a>
<a href="docs/user-guide.md#screenshots"><img src="./docs/screenshots/android.png" alt="Android reader showing one passage in the GitHub Dark theme" width="24%"></a>

[![Windows build][ci-shield]][ci-link]
[![Star on GitHub][stars-shield]][stars-link]

</div>

<a id="quick-start"></a>

## 🚀 Quick Start

<a id="windows"></a>

**Windows x64**

Download the artifact from a successful [Windows build][ci-link]. Extract the portable ZIP and keep `FolioQuest.exe` beside `pdfium.dll`. Open a PDF and press **Right** to advance or **H** to see the surrounding context.

To build locally, install [Rust for Windows MSVC](https://rustup.rs/) and [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with Desktop development with C++ and a Windows SDK containing `fxc.exe`.

```powershell
git clone https://github.com/ahnafnafee/FolioQuest.git
cd FolioQuest
.\Build.cmd
```

<a id="android"></a>

**Android 15 or newer**

From the same checkout, use JDK 17 and Android SDK 36 to build the debug APK.

```powershell
cd Android
.\gradlew.bat assembleDebug
```

Install `build/outputs/apk/debug/FolioQuest-debug.apk` on your phone. Tap **Open a PDF** to read a local file. Use **More** when you want help with a passage.

<a id="phone-library"></a>

### Phone library

Choose a folder in the Windows library. Open **Phone Library → Start Library.cmd** on the PC, then **PC library** on Android to pair over Tailscale. [Pairing instructions](bridge/README.md) also cover an optional OpenTunnel connection. The phone downloads a copy of the selected PDF. Each device keeps its own reading position.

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
- [Explanations](docs/user-guide.md#optional-explanations) can start with one sentence or use earlier passages or the entire paper. Choose a model and review the context before sending.
- [Reading preferences](docs/user-guide.md#first-reading-session) include 13 themes, high-contrast options, adjustable text size and separate typography for page counters.
- [Keyboard shortcuts](docs/user-guide.md#shortcuts) let you reread a passage, follow a reference and get back to your place.

[User guide](docs/user-guide.md) · [Android guide](Android/README.md) · [Data and limitations](docs/user-guide.md#data-and-limitations)

<a id="contributing"></a>

## Contributing

For a reading or layout issue, include your platform, reading mode, theme, and the steps that led to it. A small synthetic PDF or a cropped screenshot helps reproduce the problem. Keep private papers, credentials and pairing codes out of reports.

[Browse open issues](https://github.com/ahnafnafee/FolioQuest/issues) · [Build and test notes](CHECKS.md) · [Reader walkthrough](UX-CHECKS.md)

### Top contributors

[![Top contributors](https://contrib.rocks/image?repo=ahnafnafee/FolioQuest&max=8&columns=8)](https://github.com/ahnafnafee/FolioQuest/graphs/contributors)

[See all contributors on GitHub](https://github.com/ahnafnafee/FolioQuest/graphs/contributors)

[Star on GitHub][stars-link] · [Back to top](#readme-top)

[windows-badge]: https://img.shields.io/badge/Windows-x64-21523C?style=for-the-badge
[android-badge]: https://img.shields.io/badge/Android-15%2B-27221F?logo=android&logoColor=white&style=for-the-badge
[ci-shield]: https://img.shields.io/github/actions/workflow/status/ahnafnafee/FolioQuest/windows.yml?branch=main&label=Windows&style=flat-square
[ci-link]: https://github.com/ahnafnafee/FolioQuest/actions/workflows/windows.yml
[stars-shield]: https://img.shields.io/github/stars/ahnafnafee/FolioQuest?style=flat-square
[stars-link]: https://github.com/ahnafnafee/FolioQuest/stargazers
