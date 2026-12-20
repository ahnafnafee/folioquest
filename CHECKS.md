# Verification record

## Rune development builds

The Windows application and Android native library use Rust 1.99.1. The Windows manifest and `Android/rune/Cargo.toml` pin the same Rune commit. Keep both lockfiles in sync with their respective manifests. The steps below describe the checks for the migration. The earlier test counts and screenshots in the historical record apply to the previous interface.

Local verification on December 20, 2026 passed 50 Windows release tests plus the two synthetic PDF and diagram suites. The Rune layout test exercised five panels across thirteen themes at two window sizes. The Android emulator matrix covered eight synthetic papers and thirteen themes. The Android build included both 64-bit architectures. OpenTunnel verification used a simulated route, a loopback PDF transfer and a manual check of the confirmation dialog. No public tunnel was opened.

### Windows x64

Install the [build prerequisites](README.md#windows). From the repository root, run the following command to test and build without launching the reader.

```powershell
pwsh -File tools/Build.ps1
```

The script checks the PDFium wheel digest, sets `FOLIO_TEST_DLL` and runs the locked release tests before building `dist/FolioQuest/FolioQuest.exe`. The Windows workflow checks the portable ZIP for the reader, PDFium, the phone library, OpenTunnel client and launcher. It also installs and removes the per-user package and compares the installed files with the portable build.

For a desktop walkthrough, open a fixture, advance to a new passage, save the place and restart. Check that Resume restores that passage. Compare text and control contrast in light and dark themes, inspect an original PDF page, and check the smallest supported window. Record any issues with the theme, window size and fixture name.

### Android

Use the [Android setup instructions](README.md#android) to install the SDK, NDK 28.2.13676358 and both Rust targets. Run the host tests from the repository root, then build the debug APK.

```powershell
cargo +1.99.1 test --locked --manifest-path Android/rune/Cargo.toml --target-dir target/android-rune
python Android/tests/launcher.py
cd Android
.\gradlew.bat assembleDebug
```

The workflow also runs the Java tests. Gradle cross-compiles the Rune library for `aarch64-linux-android` and `x86_64-linux-android`. The workflow verifies one `libfolioquest_android.so` per required ABI in the unsigned APK. It reads each ELF header to distinguish ARM64 from x86-64 even if the directories are mislabeled. The signing job validates the pinned certificate and checks both entries again in the signed APK. To verify runtime loading, open a paper on each architecture and exercise Home, Back, Next and More.

### Phone library

From `bridge/`, run `python -B -m unittest -v` for local library tests and `node test-tunnel.mjs` for the simulated OpenTunnel route. See [phone library setup](bridge/README.md) for dependencies and pairing.

Run `python -B Android/tests/paired_bridge.py` with a JDK, Android SDK and org.json in the Gradle cache to exercise phone provider selection against a loopback bridge. On Windows, run `cargo test --locked --release --target x86_64-pc-windows-msvc inline_pairing -- --ignored` to exercise the desktop side with a synthetic tunnel and model.

## Historical verification before the Rune migration

The development host ran the PDFium reference check in tools/check_pdf.py using Linux PDFium 153.0.7999.0 from pypdfium2 5.13.0. This exercises the C library, independently of the Rust interface.

| Check | Observed result |
|---|---|
| Supplied 20-page paper, held outside this source package | 20 pages rendered, 80,393 extracted characters including whitespace. The DOI and four numeric markers were present. |
| Sample with two columns | Left-column marker preceded right-column marker. |
| Image-only sample | Text layer empty. PDFium rendered the page. |
| Password fixture | PDFium returned error 4 without the password, then read the protected text with the correct password. |
| Project and workflow manifests | TOML and YAML parsed in the development environment. |

Local verification on December 20, 2026 passed 50 Windows release tests plus the two synthetic PDF and diagram suites. The Rune layout test exercised five panels across thirteen themes at two window sizes. The Android emulator matrix covered eight synthetic papers and thirteen themes. The Android build included both 64-bit architectures. OpenTunnel verification used a simulated route, a loopback PDF transfer and a manual check of the confirmation dialog. No public tunnel was opened.

### Windows x64 verification

The Windows release passed 35 standard tests with FOLIO_TEST_DLL pointing to the packaged PDFium DLL. Coverage includes extraction, rendering, password handling, passage parsing, OCR position remapping, HTML export, page previews, zoom anchoring, explanation history, editable text, recall prompts and offline image request construction.

Desktop checks covered folder listing, filename search, opening a real PDF at the abstract, stepping through phrases, recall and reveal, resuming after restart and rereading the group. Windows OCR, speech, interactive password entry and the full export dialog remain unverified.


### Windows paper matrix

The separate PDFium test covered eight synthetic PDFs (17 pages) and three local PDFs (54 pages). It checked page coverage and ordering, then rendered all synthetic pages and the first page of each local document for 20 raster checks. These checks verify that images have positive dimensions. They cannot establish visual fidelity or correct reading order for every page.

Existing journals without a layout version retain the original passage order to preserve note, pin and resume positions. New papers use layout 1 to separate formulas and links and correct clear two-column prose. Reordering requires an empty central 2% strip across the page and at least five interleaved rows with five or more words on each side. Both columns must account for all extracted lines. Spanning headings, asymmetric columns and tables can leave the original PDF order in place. Check the source page when the sequence looks wrong.

Run from the project root in PowerShell with Python, ReportLab and Pillow installed. For the local extension, set `FOLIO_TEST_PAPERS` to semicolon-separated absolute PDF paths before running Cargo. The default run uses only the synthetic set.

```powershell
python tools/paper_fixtures.py
$env:FOLIO_TEST_DLL = (Resolve-Path dist/FolioQuest/pdfium.dll).Path
cargo test --locked --release --target x86_64-pc-windows-msvc matrix -- --ignored --nocapture
```

The diagram test rendered two synthetic crops and, with `FOLIO_TEST_GAME` set to the local GAME2AWE PDF path, four additional crops. It checked detection counts and aspect ratios locally. A crop can include surrounding text or fall back to the full page. Inspect it before sharing.

The previous interface's source and font metrics check covered 17,915,040 factored combinations of 13 themes, six fonts, four modes, sizes, line spacings, column widths and viewport widths with zero warnings. That check depended on the previous layout code. Long tokens, scrolling and GPU rendering need separate visual checks with Rune.

### Reading interface and provider checks

The Windows reader was checked at full and compact sizes. The final Focus view contains Back, Next or Recall, Explain and More. Button text contrast is checked against normal and hover backgrounds in all 13 palettes. The desktop review included a locally saved multiple-choice question, revealing the rationale, switching themes, and selecting a configured model. The local guides are personal files and are excluded from the portable build.

The opt-in live test used a synthetic example about adjusting game difficulty. A configured OpenCode model returned a six-part explanation. The live test requires FOLIO_TEST_PROVIDER and FOLIO_TEST_MODEL and is excluded from ordinary builds. Provider availability, context limits and output formatting can vary. No real paper was sent during these tests.

### Android and phone library

The signed development APK was installed on a Pixel 10 Pro emulator. Tests included selecting a standalone PDF from Downloads, listing and downloading a fixture through the bridge, resuming the same paper, and confirming that the pairing alert shows the destination. The final emulator test used the PC's Tailscale address and a temporary token for the two test files. It did not exercise a separate physical phone. QR scanning with a physical camera and a live public OpenTunnel route are unverified.

## Reading design references

[Microsoft Immersive Reader](https://support.microsoft.com/en-us/education/onenote/use-line-focus-in-immersive-reader-for-office-for-the-web-and-onenote) lets readers narrow visible text. FolioQuest uses an adjustable reading column and a single passage with optional context. [Readwise Ghostreader](https://docs.readwise.io/reader/guides/ghostreader/custom-prompts) distinguishes prompt scopes, which informed the explicit passage and document choices here. [ScholarPhi](https://people.ischool.berkeley.edu/~hearst/papers/scholarphi_chi2021.pdf) provides definitions in context. FolioQuest offers term explanations and search with a return point.

The optional recall prompts draw on [Karpicke and Roediger's retrieval experiment](https://pubmed.ncbi.nlm.nih.gov/18276894/). That study tested vocabulary learning. Recall is on demand by default. Scheduled pauses are optional, with no claim of a validated interval or clinical benefit.

## Local PDF regression

Use a private folder outside the checkout for input. The manifest contains local paths. Windows diagnostic JSON contains extracted text. Keep those files, the comparison PNGs and the reports in ignored build directories. A fresh run replaces prior reports. Run the commands from the repository root on Windows with the packaged PDFium DLL, Python 3.11+ with PyMuPDF, NumPy and Pillow, and an Android test emulator. The Android harness uses a separate test package, verifies SHA-256 for each private copy, and removes the test package when finished.

```powershell
python tools/corpus_manifest.py "E:\Example\Papers"
python tools/corpus_reference.py
$env:FOLIO_TEST_DLL = (Resolve-Path dist/FolioQuest/pdfium.dll).Path
cargo test --locked --release --target x86_64-pc-windows-msvc corpus_pdfium -- --ignored
$env:FOLIO_CORPUS_DEVICE = "emulator-5554"
python Android/tests/corpus_android.py target/corpus/manifest.json
python tools/corpus_report.py
cargo test --locked --release --target x86_64-pc-windows-msvc corpus_original_pages -- --ignored
python tools/corpus_compare.py
```

The manifest includes subfolders and gives each file a numeric ID. Both Windows tests accept zero-based `FOLIO_SHARD` and a common `FOLIO_SHARDS` count for disjoint processes. Run all shards before reporting. Use `FOLIO_CROP_CASES` with comma-separated IDs to keep selected figure crops for inspection. Set `FOLIO_PRINT_CASES` the same way to keep printed passage previews. The harness renders damaged passages and image-only pages even when previews are discarded. A glyph warning records the original extraction defect and remains visible after a successful preview. The Android harness accepts `--adb-harness` if the device driver cannot start and `--resume` for interrupted runs of the same code.

The report compares page counts, rendered ink, extracted character counts, figure targets and caption candidates. A zero character count may indicate a scan. A text count below 65% of the reference flags possible truncation. A caption-like line may be an inline citation. Read `target/corpus/review.csv` alongside the original PDF before classifying a warning. The second Windows test renders one deterministic page per file plus flagged outliers at reader resolution. The final comparison checks a 24 by 24 grid of regional darkness values, flagging a mean difference over 8 on a 0–255 scale or three missing dark tiles. Passing these checks cannot establish exact glyphs, reading order, caption semantics or crop boundaries.
