# Changelog

All notable changes to **KMark** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.2] - 2026-12-02

### Added
- **Folio & Rag Appearance Presets & Tinted Blockquotes (`#348`)**:
  - Adapted three tactile editorial presets from the Obsidian theme *Folio and Rag* (MIT, Grant Floyd): **Folio & Rag — Cotton (Light)** (`#FAF6EE`), **Folio & Rag — Vellum (Warm)** (`#F5EDE0`), and **Folio & Rag — Espresso (Dark)** (`#1E1B17`) with terracotta ink accents, literary serif typography (`17 px`, line spacing `1.68`, `700 px` column), and clean headings without margin bars.
  - Added optional **Quote fill** (`ThemePalette::quote_bg` / `AppearanceColors::quoteBg`) rendering warm rounded cards with accent sidebars behind blockquotes in both the editor viewport and the live *Settings* preview (customizable and right-click resettable in *Settings -> Colors*).

## [0.2.1] - 2026-12-01

### Added
- **Full Window Width View Option (`#413`)**:
  - Added `View -> Full Window Width` (`Ansicht -> Volle Fensterbreite`, `Command::ToggleFullWindowWidth`) and a corresponding checkbox in *Settings -> Editor & Behavior* so formatted prose in `Formatted (WYSIWYG)` and `Live Preview` modes can expand across the entire window width while preserving the configured `max_prose_width` column setting when toggled off.

### Changed
- **WYSIWYG Soft-Break Paragraph Reflow & `<br>` Line-Break Support (`#414`)**:
  - Pre-wrapped paragraphs (soft `\n` breaks without trailing `"  "`, unescaped `'\\'`, or `<br>`) now flow seamlessly together as continuous prose in `Formatted (WYSIWYG)` mode per CommonMark while preserving exact `Rope` byte offsets and multi-line inline formatting (`Live Preview`, `Source`, and `TXT` keep physical source lines).
  - Explicit HTML `<br>`, `<br/>`, and `<br />` tags (outside inline code and escapes) now hide their raw markup and render as real visual line breaks in `Formatted` mode — including inside **GFM table cells** — with single-keypress `Left` / `Right` / `Backspace` traversal and clean `<br>` output in HTML5 export.
  - `Format -> Format Markdown Document` (`Ctrl+Shift+F`, `kmark-cli format`) now idempotently joins soft-wrapped paragraph lines into continuous prose and converts `<br>` tags inside paragraphs into canonical `"  \n"` Markdown hard breaks while preserving `` `<br>` `` in inline code, `\<br>`, and `<br>` inside GFM table cells.

## [0.2.0] - 2026-11-21

### Added
- **Automatic Bare URL & Autolink Recognition (`#323`)**:
  - Recognizes bare URLs (`https://…`, `http://…`, `ftp://…`, `file:///…`, `mailto:…`, `www.…` -> `https://www.…`) and angle-bracket autolinks (`<https://…>`, `<user@domain.tld>`) with balanced-bracket and sentence-punctuation handling across **all** view modes (`Formatted`, `Live Preview`, `Source`, and `TXT`), fenced code blocks, and HTML5 export.
  - Opens links via `Ctrl+Click` (keeping `Shift+Click` for text selection) and jumps directly to in-document `#anchor` headings, with immediate `Ctrl` hand-cursor feedback, hover tooltips, and *Open Link* / *Copy Link Address* actions in the right-click context menu.
- **Foreign Table Recognition & Conversion (`#324`)**:
  - Converts Unicode console box-drawing tables (`┌─┬─┐`, `│ … │`, `├─┼─┤`, `└─┴─┘`, including multi-line wrapped cells and blank lines), ASCII `+---+---+` / `psql` grids, RFC-4180 CSV / semicolon-CSV / TSV, and clipboard HTML `<table>` markup into clean GFM Markdown tables.
  - Added explicit actions `Table -> Convert to Markdown Table` (`Ctrl+Alt+T`), `Edit / Table -> Paste as Markdown Table` (`Ctrl+Alt+V`), contextual right-click menu entries, and `kmark-cli convert-table <file> [-o out.md]` while keeping `Ctrl+V` unaltered.

## [0.1.3] - 2026-11-20

### Added
- **Format Markdown Document (`Format -> Format Markdown Document` / `Markdown neu formatieren`, `Ctrl+Shift+F`, `kmark-cli format`)**:
  - Losslessly normalizes blank lines around headings (`MD022`), lists (`MD032`), fenced code blocks (`MD031`), blockquotes, and tables (`MD058`), aligns GFM table columns, renumbers ordered lists, collapses duplicate blank lines (`MD012`), and strips accidental trailing spaces while keeping YAML frontmatter and code-fence contents untouched (fully undoable with `Ctrl+Z`).
  - Applying `H1`–`H6` (`Ctrl+1`–`Ctrl+6` / toolbar buttons) now automatically ensures a blank line before (unless on line 1) and after the heading.

### Changed
- **Paragraph & Heading Toolbar Icon Buttons**: Replaced the toolbar heading dropdown with 7 checkable, HiDPI vector icon buttons (`¶`, `H1`–`H6`) highlighting the active block level (`Ctrl+0`–`Ctrl+6`).
- **Typographic Paragraph Spacing & WYSIWYG `Enter` / `Shift+Enter`**: Paragraphs and list boundaries now render with clear vertical paragraph spacing (`~0.58×` line height) without a dead blank cursor row between paragraphs; in Formatted (`WYSIWYG`) mode, `Enter` starts a new paragraph (`\n\n`) while `Shift+Enter` inserts a soft-spaced line break (`  \n`) inside the same paragraph.

### Fixed
- **Unindented Paragraphs After Lists (`#316`)**: Only indented lines (`>= 2` columns) continue a list item; unindented column-0 text after a list (`Absatz vorher\n- Aufzählung\nAbsatz danach`) starts a new paragraph directly without requiring a blank line (`Shift+Enter` inside a list item inserts an indented continuation line; `Enter` on an empty nested item outdents one level).

## [0.1.2] - 2026-11-18

### Added
- **Soft Wrap & Horizontal Scrolling in Source / TXT Mode**: Long lines follow *Dynamic Word Wrap* (`F10`); with wrap off the view scrolls horizontally (scrollbar, `Shift`+wheel, caret follow).
- **Ardoise Appearance Presets**: *Ardoise (Light)* and *Ardoise (Dark)*, adapted from the MIT-licensed Obsidian theme by generalentropy.
- **Heading & Inline-Code Colors**: Optional text colors for H1–H3 and inline code in *Settings -> Colors* (right-click resets to the text color).
- Double-clicking the empty tab bar area opens a new document.
- **External File Modification Detection & Kate-Style Reload**:
  - Watches all open files and their parent directories via `QFileSystemWatcher` (surviving atomic `rename` saves by `git`, `vim`, `sed -i`, or sync tools) and re-verifies open tabs on window activation and tab switches without false alarms on identical-content rewrites.
  - Displays a non-modal Kate-style inline notification banner above the editor viewport with **Reload** (*Neu laden*), **Overwrite** (*Überschreiben*) / **Save Again** (*Erneut speichern*), and **Ignore** (*Ignorieren*), highlighting edit conflicts and deleted/moved files with tab warning badges.
  - Added `File -> Reload from Disk` (`F5`), recording the pre-reload buffer in `DocumentHistory` so every reload remains undoable with `Ctrl+Z`.

### Fixed
- Bold/italic text containing an inline code span is now rendered correctly instead of showing literal `**`.
- Indented and lazy continuation lines stay inside their list item instead of becoming separate paragraphs.

## [0.1.1] - 2026-11-12

### Added
- **Single-Instance Tab Opening**:
  - Opening additional `.md` / `.txt` files from Dolphin (`Exec=kmark %U`) or the command line now opens them as tabs in the already-running KMark window and activates the window on both Wayland (`XDG_ACTIVATION_TOKEN`) and X11.
  - Added `-n` / `--new-window` CLI flag, a *New Window* / *Neues Fenster* desktop action in `de.colorcube.kmark.desktop`, and a *Settings -> Editor & View* toggle (*Open files in existing window as tabs*).

## [0.1.0] - 2026-11-11

### Added
- **Single-Buffer Projected Editor (`L0`–`L5`)**:
  - Persistent Copy-on-Write UTF-8 `Rope` (`kmark-buffer`) with encoding detection (`UTF-8`, `UTF-16 LE/BE`, `Windows-1252`), atomic file writes, and coalesced Undo/Redo.
  - Incremental CommonMark + GitHub Flavored Markdown parser (`kmark-syntax`) with exact byte offsets, 2D table AST, heading outline, and standalone HTML5 export.
  - Virtualized 2D layout engine (`kmark-layout`) supporting **Formatted (`WYSIWYG`)**, **Live Preview**, **Markdown Source**, and **Plain Text (`TXT`)** modes.
  - Multi-tab document session (`kmark-engine`) with armed inline formatting, smart list/quote continuation, RegEx Find & Replace, and crash recovery drafts.
  - Native C++20 Qt6 / KDE Frameworks 6 desktop application (`qt-shell`) with `KXmlGuiWindow`, Breeze Light/Dark palette sync, dockable *Outline* & *Folder Tree*, and PDF/CUPS print preview.
- **Clickable Code Block Language & Callout Type Selectors**:
  - Top-right `rust ▾` / `Code ▾` badge on every fenced code block in Formatted and Live Preview modes (`Ctrl+Alt+L`), plus a matching clickable `Note ▾` / `Hinweis ▾` badge on every Callout (`[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]`) to switch Callout types or convert to a plain blockquote.
- **Folder Tree Reveal & Open Recent Files**:
  - Full filesystem navigation (`↑` Parent, `~` Home, context menu *Set as Root Folder*) and a PhpStorm-style top-right **Select Opened File** action in the Folder Tree dock (`F7`), plus persistent **Open Recent** (`File -> Open Recent`) history.
- **Unified Settings Dialog, Appearance Presets & Persistent State**:
  - Persistent `QSettings` (`~/.config/colorcube/kmark.conf`) storage for fonts, colors, heading indicator style, default view mode, word wrap, line numbers, focus/typewriter modes, recent files, folder tree root, and window/dock state.
  - Unified KDE Settings Dialog (`Settings -> Configure KMark…`, `Ctrl+Shift+,`) with live WYSIWYG preview card, body/code font selectors, **Heading Indicators** (*Slanted Bars*, *`#` Hash*, *None*), and 8 customizable editor color swatches.
  - 6 built-in Appearance Presets (*System (KDE Breeze)*, *Modern*, *Classic* / *Klassisch*, *Calm* / *Ruhig*, *Dark (Night Studio)*, *Technical*) plus custom user presets selectable directly from `Settings -> Appearance Presets`.
- **Contextual Table Toolbar & Balanced 2D Table Column Sizing**:
  - Automatically displays table row, column, and alignment actions in the main toolbar whenever the caret enters a Markdown table, highlighting the active column alignment (`Left` / `Center` / `Right`).
  - `min-content`-aware column width solver with damped flex distribution so single-word columns (e.g. *Bereich* / *Scope*) never break mid-word alongside wide text columns.
- **Inline Images, Captions, Relative Sizing & Context Menu**:
  - Drop images or paste clipboard screenshots directly into the viewport; supports CommonMark image captions (`![alt](img.png "Caption")`), relative widths (`{width=50%}`), HTML5 figure/caption export, and a right-click context menu (*Add/Edit Caption*, *Replace Image*, *Size*).
- **Bilingual UI & Built-in Documentation (`English` & `Deutsch`)**:
  - Automatic KDE/system locale detection, **Markdown Quick Reference** (`F1`), and **Markdown Complete Reference** (`Shift+F1`).
- **Local Install & Linux Release Packaging**:
  - `scripts/install-local.sh`, AppStream metadata, CPack/native `.deb`, `.rpm`, and `.tar.gz` packaging, plus GitHub Actions CI & Release workflows.
