# PhotoCraft app icon

The stable icon in this fork is **Edgework**, a flat fox by OmegaDarling, in blue and white with no
background. Up to 48 px it is drawn from a compact version with fewer, larger shapes.

## Palette

| Colour | Hex | Used for |
|---|---|---|
| Blue | `#2f7bf5` | the fox's silhouette, and the compact version's eye |
| White | `#ffffff` | the fox's face, chest and tail |

The original grey (`#584c58`) is close to the grey of the title bar, so the silhouette vanished there.

## Geometry

The fox fills a transparent 512-unit square (`viewBox="0 0 512 512"`). The macOS renders pad it onto
Apple's 824/1024 icon grid; the Windows and Linux renders use the whole square. The compact version is
drawn on a 16-unit grid, so its ears and eye land on whole pixels at 16 and 32 px.

## Provenance

`svg/PhotoCraft.svg` from [BetterIcon's Edgework pack](https://github.com/BinziiBinzet/bettericon-craft-apps/tree/7de33e0f47f9b4f90b9fe4fdefa0940f164e7b0d/Craft-Icons-OmegaDarling/Edgework),
by OmegaDarling. Changed here: recoloured and scaled, and redrawn with fewer shapes as
`photocraft-compact.svg`. License: see `LICENSE.txt`.

`photocraft-small.svg`, `photocraft.icns` and the nightly files are still the original nine-tailed
kitsune, the project owner's drawing made in ArtCraft: the macOS files can only be regenerated on a Mac.

## Files

- `photocraft.svg`: canonical master.
- `photocraft-compact.svg`: the version for 48 px and below; the title bar draws it directly.
- `photocraft-compact.png`: its 256 px render, the window icon on Windows.
- `photocraft-small.svg`: lighter trace (traced at 1024 px); source for the macOS DMG background.
- `photocraft-1024.png`: 1024 px render on the macOS grid.
- `photocraft.icns`: macOS bundle icon (`CFBundleIconFile`).
- `photocraft.ico`: Windows icon, 16–256 px, embedded in the `.exe` by `apps/photocraft/build.rs`.
- `documents/`: the Windows file type icons, a navy page with the fox: `document.ico` (`.pcraft`), `psd.ico`
  (PSD and PSB, labelled) and `image.ico` (other images, with a landscape). Each `.svg` is drawn for the
  size in its name; `page-*.svg` is shared by all three. `build.rs` embeds them in the `.exe` after the app
  icon, and `packaging/windows/photocraft.wxs` gives each file type its own.
- `hicolor/<size>/apps/ai.storyteller.photocraft.png` (16–512) and `hicolor/scalable/...svg`:
  Linux icon theme. The scalable slot wraps the 512 px render (same artwork) because QtSvg drops
  the trace's 319 KB ink path and draws only the silhouette in Qt-based launchers. The wrapper
  carries both `href` and `xlink:href` so Qt 5 and Qt 6 renderers load it.

The app also sets the window icon and Wayland app ID at runtime (`apps/photocraft/src/app_icon.rs`,
`main.rs`). On Windows the taskbar shows the icon of the Start Menu shortcut that launches the
exe, so the MSI's `<Icon Id>` keeps the `.exe` extension (ICE50); `app_icon.rs` documents the
details and tests the `.ico` sizes and the WiX icon references.

## Regenerate

Replace `photocraft.svg` and `photocraft-compact.svg` (and `photocraft-small.svg`), then run `packaging/icons.sh`. It needs
`resvg`, plus `iconutil` on macOS; the `.ico` is packed by `cargo xtask ico`.

## Nightly channel

The nightly derivatives keep the foreground artwork, alpha and Mac padding unchanged. Only the
background contribution changes from the stable blue to the selected deep background. There is
no letter badge or crescent; the app and Launcher also identify the channel in text.

`photocraft-nightly.png` and its nine-frame ICO use the existing own256 master. The separate
`photocraft-nightly-1024.png` and eleven-slot ICNS use the actual padded Mac1024 master, not an
upscale. Input/output hashes, the palette-fit recipe and container sizes are recorded in
[`nightly-provenance.json`](nightly-provenance.json). Stable source files are not recoloured.
The old N-marked private Windows isolation package is separate and is not rebuilt for this art.
