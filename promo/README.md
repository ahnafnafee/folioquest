# FolioQuest artwork and teaser

The [product shot](../.github/assets/folioquest-preview.webp) and [20-second film](../.github/assets/folioquest-demo.mp4) use native Windows and Android emulator captures from a synthetic cycling paper. The frames show a real mouse selection, figure zoom and pan, and Android text selection. The cut holds each interaction long enough to read it.

From this directory, with Node.js, pnpm and FFmpeg with libwebp on PATH, run

```sh
pnpm install --frozen-lockfile
pnpm run build:assets
```

Use `pnpm start` to preview the compositions. Remotion can fetch its own browser or use a Chrome Headless Shell executable specified by `REMOTION_BROWSER_EXECUTABLE` for the build.

The build stages the app fonts and mark, renders the stills and 1080p film, synthesizes the score at 120 BPM and writes the MP4, looping GIF, poster, README artwork and social preview to `.github/assets/`. Each scene lasts eight beats. The GIF has an 8 MB size check.

To refresh the captures in `public/frames`, keep the numbered interaction order and use 900 × 629 Windows images including the 31-pixel title bar and 1280 × 2856 Android screenshots. Check that no personal documents, paths or notifications are visible before publishing.
