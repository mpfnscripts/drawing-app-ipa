# Free Paint Studio

A free painting app (brushes, layers, selections, adjustments, symmetry, animation) written in Rust + egui.

## iPad build

Every push to `main` runs **Build iPad IPA** on GitHub Actions. Download `FreePaintStudio.ipa` from the
[latest release](../../releases/tag/latest) (or the run's artifacts), then install it with a sideloading tool
such as Sideloadly or AltStore using your Apple ID. A free Apple ID install lasts 7 days; a paid developer
account removes that limit.

Saved paintings and exports go to **Files → On My iPad → Free Paint Studio**. Put images there to open them.

## Desktop

```
cd app
cargo run --release
```
