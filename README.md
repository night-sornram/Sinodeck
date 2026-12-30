# Sinodeck · 汉匣

Local-first cross-platform (mobile, foldable, and desktop) Chinese flashcard and calligraphy scratchpad application built with **Tauri v2**, **Rust (`sinodeck-core` + bundled SQLite WAL + FTS5)**, and **React 19 + TypeScript**.

## Key Capabilities

- **100% Offline Local-First Engine (`crates/sinodeck-core`)**:
  - Embedded SQLite (`user.db` in WAL mode) owns decks, notes, sibling Recognition (`认读`) & Writing (`默写`) cards, and append-only `review_logs`.
  - **FSRS v5 Spaced Repetition** with real-time 4-button next-interval previews (`Again`, `Hard`, `Good`, `Easy`) and deterministic state replay from review history.
  - **CRDT / Hybrid Logical Clock (HLC) Sync**: UUIDv7 keys + monotonic HLC timestamps (`sync_oplog`) allow offline edits and concurrent reviews across devices to merge commutatively via `.sinodeck` archives, shared folders (Syncthing / iCloud Drive), or direct LAN / Tailscale peer exchange.
- **Dual-Mode Handwriting Scratchpad**:
  - **Guided Stroke-Order Mode**: Evaluates drawn strokes offline against 9,574 *Make Me a Hanzi* median vectors (catching reversed directions, wrong stroke positions, and pulsing progressive single-stroke hints) with multi-character word boxes (`1 | 2 | 3 | 4`).
  - **Freehand Calligraphy Brush Mode**: High-DPI `<canvas>` with `PointerEvent.getCoalescedEvents()` + `perfect-freehand` pressure/velocity brush tapering, Mǐzìgé (`米字格`) / Tiánzìgé (`田字格`) / Jiǔgōnggé (`九宫格`) grids, and post-flip cinnabar reference glyph comparison.
- **Bundled Offline Dictionary & Character Studio (`lexical.db`)**:
  - Compiles **123,700+ CC-CEDICT entries** (FTS5 indexed by Hanzi, numbered/marked/toneless Pinyin, and English, plus Thai `ภาษาไทย` for the 256 core entries that have a Thai gloss; the rest fall back to English), **9,574 stroke & radical SVG profiles**, and curated bilingual **Thai + English** (*HSK 1*, *HSK 2*, *Radical Mastery*, and *Chengyu*) starter decks.
- **Full Thai (`ภาษาไทย`) & English Bilingual Support**:
  - Instant `ไทย | EN` switcher in the header localizes the entire interface, scratchpad stroke feedback, character memory hooks, flashcard meanings, example translations, and Thai-script search over the core entries that have Thai glosses.

## Development & Cross-Platform Builds

```bash
# 1. Install frontend dependencies
pnpm install --allow-build=esbuild

# 2. Compile offline lexical.db (9,574 Hanzi strokes + 123k CC-CEDICT entries + starter decks)
pnpm build:data

# 3. Run unit & integration tests (Vitest + Rust workspace tests)
pnpm test
pnpm test:rust

# 4a. Run native Tauri v2 desktop app (macOS / Windows / Linux)
pnpm tauri dev
pnpm tauri build

# 4b. Run Tauri v2 mobile targets (Android / iOS)
# (projects already live in src-tauri/gen; do not re-run `init`, it can overwrite the signing and inset changes)
pnpm tauri android dev
pnpm tauri ios dev

# 5. Production builds
APPLE_SIGNING_IDENTITY=- pnpm tauri build --bundles app       # Mac, this machine only (not notarized)
pnpm tauri ios build --export-method debugging                # iPad; a free Apple ID expires after 7 days
pnpm tauri android build --apk --target aarch64               # needs JAVA_HOME (JDK 17), ANDROID_HOME, NDK_HOME
                                                              # and src-tauri/gen/android/keystore.properties

# 4c. Run browser / LAN dev server backed by the same Rust SQLite engine
pnpm dev:server   # listens on http://127.0.0.1:3456
pnpm dev:ui       # opens http://localhost:1420 proxied to :3456
```

## Keyboard Shortcuts (Desktop)

| Key | Action |
| :--- | :--- |
| `Space` | Reveal flashcard answer |
| `1` / `2` / `3` / `4` | Submit FSRS rating (`Again` / `Hard` / `Good` / `Easy`) |
| `Z` / `C` | Undo last stroke / Clear active character box |
| `G` / `H` / `S` | Toggle ghost trace / Pulse single-stroke hint / Animate stroke order |
| `A` | Pronounce active Chinese word |
| `Cmd/Ctrl + K` | Jump to Offline CC-CEDICT Dictionary |

## Syncing Your Devices

1. Keep Sinodeck open on the Mac and go to **Sync & Stats**. Card 3 shows this Mac's address.
2. On a phone or iPad on the same Wi-Fi, type that address into the same card and press **Exchange Now**.

Both sides end up with the same decks and progress. The address contains a secret code: anyone who has it and is on your network can read and change your study data. Traffic is plain HTTP, so sync only on networks you trust (or over Tailscale). To get a new code, delete `sync-code` from the app's data folder and reopen the app.

## Data Sources & Licenses

- Dictionary: [CC-CEDICT](https://www.mdbg.net/chinese/dictionary?page=cc-cedict), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), converted to SQLite with Thai glosses added for core entries.
- Stroke data: [Make Me a Hanzi](https://github.com/skishore/makemeahanzi) via [hanzi-writer-data](https://github.com/chanind/hanzi-writer-data), derived from Arphic fonts under the [Arphic Public License](licenses/ARPHICPL.TXT).
