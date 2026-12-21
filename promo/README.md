# FolioQuest media kit

[![FolioQuest in light and dark themes](../.github/assets/social-preview.png)](../.github/assets/social-preview.png)

[Landscape teaser](../.github/assets/folioquest-demo.mp4) · [Vertical teaser](../.github/assets/folioquest-story.mp4) · [Still poster](../.github/assets/trailer-poster.webp) · [Animated preview](../.github/assets/folioquest-preview.webp)

Both 16-second films use the app’s Google Sans font and native captures of a sample cycling paper. The Android selection and Windows figure viewer are real app screens. The renderer maps the Paper theme colors to Blue Light for the light scenes and rebuilds the PNG and Windows icons from the SVG mark. The device frames, page shapes and bookmark are drawn for the film.

## Rebuild

Use Node.js, pnpm and FFmpeg with libx264, AAC and libwebp_anim. From this directory run

```sh
pnpm install --frozen-lockfile
pnpm start
pnpm run build:assets
```

The preview command renders four scene stills in `out/` and updates the 1280 × 640 social image and 1920 × 1080 poster. The full build adds both 30 fps films, a synthesized score and a 960 × 540 silent loop. The vertical cut has its own layout so the phone and headlines fit a 9∶16 screen.

When updating the screenshots, keep the capture dimensions and use a sample document without personal data. Check both cuts and the first frame of the loop before publishing.
