//! `kmark-engine` (L3): Multi-tab document session, command registry, armed inline
//! formatting, smart structural editing, 2D table manipulation, find/replace, and crash recovery.

pub mod commands;
pub mod format;
pub mod input;
pub mod recovery;
pub mod reference;
pub mod sample;
pub mod search;
pub mod session;
pub mod table_import;

pub use commands::{ArmedStyle, COMMAND_CATALOG, Command, CommandDescriptor};
pub use format::format_markdown_document;
pub use input::{KeyCode, KeyModifiers};
pub use kmark_syntax::ImageSize;
pub use recovery::{RecoveryDraft, RecoveryStore};
pub use reference::{MARKDOWN_REFERENCE_DE, MARKDOWN_REFERENCE_EN};
pub use sample::{MARKDOWN_GUIDE_DE, MARKDOWN_GUIDE_EN, UiLanguage};
pub use search::{SearchOptions, SearchState};
pub use session::{
    ActiveToolbarState, DocumentTab, EngineError, ExternalDiskState, ImageAtPoint,
    LayoutOptionsUpdate, PointerAction, RenderStateStamp, Session,
};
pub use table_import::{
    ImportedTable, convert_html_to_markdown_table, convert_text_to_markdown_table,
    parse_foreign_table, parse_html_table,
};

#[cfg(test)]
mod tests {
    use kmark_layout::ViewMode;
    use kmark_syntax::{BlockKind, ColumnAlign};

    use super::*;

    #[test]
    fn armed_bold_formatting_never_inserts_empty_asterisks() {
        let mut session = Session::new_headless();
        session.execute_command(Command::ToggleBold);

        // Buffer is STILL completely empty until the user actually types a character!
        assert_eq!(session.active_doc().unwrap().rope.to_string_lossless(), "");
        assert!(session.toolbar_state().bold);

        session.insert_text("K");
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "**K**"
        );
        session.insert_text("lar");
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "**Klar**"
        );
    }

    #[test]
    fn smart_list_continuation_and_exit_on_empty_item() {
        // 1. Exiting a top-level list with 2x Enter starts a clean column-0 Paragraph (#316)
        //    without needing an artificial blank line (`Absatz vorher\n- Aufzählung\nAbsatz danach`).
        let mut session = Session::new_headless();
        session.insert_text("Absatz vorher\n1. Erster Punkt");
        session.handle_key(KeyCode::Enter, KeyModifiers::default());
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "Absatz vorher\n1. Erster Punkt\n2. "
        );

        session.handle_key(KeyCode::Enter, KeyModifiers::default());
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "Absatz vorher\n1. Erster Punkt\n"
        );

        session.insert_text("Absatz danach");
        let doc = session.active_doc().unwrap();
        assert_eq!(
            doc.rope.to_string_lossless(),
            "Absatz vorher\n1. Erster Punkt\nAbsatz danach"
        );
        assert_eq!(doc.blocks.len(), 3, "{:#?}", doc.blocks);
        assert!(matches!(doc.blocks[0].kind, BlockKind::Paragraph { .. }));
        assert!(matches!(
            doc.blocks[1].kind,
            BlockKind::ListItem { ref continuation_lines, .. } if continuation_lines.is_empty()
        ));
        assert!(matches!(doc.blocks[2].kind, BlockKind::Paragraph { .. }));

        // 2. Nested sublists: Enter on empty sub-item outdents one level first; a second Enter exits.
        let mut nested = Session::new_headless();
        nested.insert_text("1. Hauptpunkt\n  - Unterpunkt");
        nested.handle_key(KeyCode::Enter, KeyModifiers::default());
        assert_eq!(
            nested.active_doc().unwrap().rope.to_string_lossless(),
            "1. Hauptpunkt\n  - Unterpunkt\n  - "
        );
        nested.handle_key(KeyCode::Enter, KeyModifiers::default());
        assert_eq!(
            nested.active_doc().unwrap().rope.to_string_lossless(),
            "1. Hauptpunkt\n  - Unterpunkt\n2. "
        );
        nested.handle_key(KeyCode::Enter, KeyModifiers::default());
        nested.insert_text("Absatz danach");
        assert_eq!(
            nested.active_doc().unwrap().rope.to_string_lossless(),
            "1. Hauptpunkt\n  - Unterpunkt\nAbsatz danach"
        );
        assert!(matches!(
            nested.active_doc().unwrap().blocks.last().map(|b| &b.kind),
            Some(BlockKind::Paragraph { .. })
        ));

        // 3. Shift+Enter inside a list item inserts an indented continuation line inside that item.
        let mut cont = Session::new_headless();
        cont.insert_text("- Punkt eins");
        cont.handle_key(
            KeyCode::Enter,
            KeyModifiers {
                shift: true,
                ..KeyModifiers::default()
            },
        );
        cont.insert_text("Zeile im selben Punkt");
        let cont_doc = cont.active_doc().unwrap();
        assert_eq!(
            cont_doc.rope.to_string_lossless(),
            "- Punkt eins  \n  Zeile im selben Punkt"
        );
        assert_eq!(cont_doc.blocks.len(), 1);
        assert!(matches!(
            cont_doc.blocks[0].kind,
            BlockKind::ListItem { ref continuation_lines, .. } if continuation_lines.len() == 1
        ));
    }

    #[test]
    fn table_insert_tab_navigation_and_alignment_preserve_markdown() {
        let mut session = Session::new_headless();
        session.execute_command(Command::InsertTable { cols: 2, rows: 1 });
        session.insert_text("Produkt");
        session.handle_key(KeyCode::Tab, KeyModifiers::default());
        session.insert_text("Preis");
        session.handle_key(KeyCode::Tab, KeyModifiers::default());
        session.insert_text("KMark");
        session.handle_key(KeyCode::Tab, KeyModifiers::default());
        session.insert_text("0 €");

        // Align second column right
        session.execute_command(Command::TableSetAlign(ColumnAlign::Right));
        let md = session.active_doc().unwrap().rope.to_string_lossless();
        assert!(md.contains("Produkt"));
        assert!(md.contains("0 €"));
        assert!(md.contains("---:"));
        assert_eq!(md.lines().count(), 3);

        // Pressing Tab at the very end of the table appends a brand new row!
        session.handle_key(KeyCode::Tab, KeyModifiers::default());
        let md_after = session.active_doc().unwrap().rope.to_string_lossless();
        assert_eq!(md_after.lines().count(), 4);
    }

    #[test]
    fn wysiwyg_left_right_skips_hidden_markers_and_undo_restores_all() {
        let mut session = Session::new_headless();
        session.insert_text("Vor **Fett** Nach");
        session.execute_command(Command::SetViewMode(ViewMode::Wysiwyg));

        // Walk all the way left from the end: caret never lands on a half-marker byte
        for _ in 0..20 {
            session.handle_key(KeyCode::Left, KeyModifiers::default());
            let head = session.active_doc().unwrap().selection.head;
            assert!(session.active_doc().unwrap().rope.is_char_boundary(head));
        }

        session.execute_command(Command::Undo);
        assert_eq!(session.active_doc().unwrap().rope.to_string_lossless(), "");
        session.execute_command(Command::Redo);
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "Vor **Fett** Nach"
        );
    }

    #[test]
    fn code_fence_language_command_and_complete_reference_tabs_work() {
        let mut session = Session::new_headless();
        session.execute_command(Command::InsertCodeFence {
            language: "rust".to_owned(),
        });
        session.insert_text("let x = 42;");
        assert!(session.toolbar_state().in_code_block);
        assert_eq!(session.toolbar_state().code_language, "rust");

        session.execute_command(Command::SetCodeFenceLanguage {
            open_line_start: None,
            language: "python".to_owned(),
        });
        assert_eq!(session.toolbar_state().code_language, "python");
        assert!(
            session
                .active_doc()
                .unwrap()
                .rope
                .to_string_lossless()
                .starts_with("```python\n")
        );

        session.set_ui_language(UiLanguage::English);
        let idx_en = session.open_reference_tab();
        assert!(session.tabs()[idx_en].outline.len() >= 8);

        session.set_ui_language(UiLanguage::German);
        let idx_de = session.open_reference_tab();
        assert!(session.tabs()[idx_de].outline.len() >= 8);
    }

    #[test]
    fn image_context_commands_caption_replace_and_size_work_with_undo() {
        let mut session = Session::new_headless();
        session.execute_command(Command::InsertImage {
            alt: "Foto".to_owned(),
            url: "alt.png".to_owned(),
            caption: None,
            size: None,
        });
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "![Foto](alt.png)"
        );

        let _ = session.render_viewport_fallback(900.0, 600.0);
        // Find the rendered image badge in the viewport and verify `image_at` hits it!
        let row = &session
            .active_doc()
            .unwrap()
            .last_frame
            .as_ref()
            .unwrap()
            .visual_rows[0];
        let hit = session
            .image_at(row.spans[0].x + 5.0, row.y_doc + 5.0)
            .expect("expected image_at hit");
        assert_eq!(hit.src, "alt.png");
        assert_eq!(hit.caption, None);
        assert_eq!(hit.size, None);

        // 1. Add caption & set 50% relative size
        session.execute_command(Command::UpdateImage {
            range: hit.range,
            alt: hit.alt,
            url: hit.src,
            caption: Some("Abbildung 1: Übersicht".to_owned()),
            size: Some(ImageSize::Percent(50)),
        });
        let updated = session.active_doc().unwrap().rope.to_string_lossless();
        assert_eq!(
            updated,
            "![Foto](alt.png \"Abbildung 1: Übersicht\"){width=50%}"
        );

        // 2. Replace image while keeping caption & size
        session.execute_command(Command::UpdateImage {
            range: 0..updated.len(),
            alt: "Foto".to_owned(),
            url: "neu.png".to_owned(),
            caption: Some("Abbildung 1: Übersicht".to_owned()),
            size: Some(ImageSize::Percent(50)),
        });
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "![Foto](neu.png \"Abbildung 1: Übersicht\"){width=50%}"
        );

        // 3. Undo reverts cleanly step by step
        session.execute_command(Command::Undo);
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "![Foto](alt.png \"Abbildung 1: Übersicht\"){width=50%}"
        );
        session.execute_command(Command::Undo);
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "![Foto](alt.png)"
        );
    }

    #[test]
    fn callout_type_switcher_preserves_custom_title_and_supports_plain_quote_and_undo() {
        let mut session = Session::new_headless();
        session.insert_text("> [!NOTE] Wichtiges Detail\n> Zweite Zeile.");

        let frame = session.render_viewport_fallback(900.0, 600.0).unwrap();
        assert_eq!(frame.callout_badges.len(), 1);
        let badge_rect = frame.callout_badges[0].rect_doc;

        let action = session.handle_pointer_press(
            badge_rect.x + 4.0,
            badge_rect.y + 4.0,
            1,
            KeyModifiers::default(),
        );
        assert_eq!(
            action,
            PointerAction::EditCalloutKind {
                open_line_start: 0,
                current_kind: kmark_syntax::AlertKind::Note,
            }
        );

        // Switch from NOTE -> WARNING while preserving custom title
        session.execute_command(Command::SetCalloutKind {
            open_line_start: Some(0),
            kind: Some(kmark_syntax::AlertKind::Warning),
        });
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "> [!WARNING] Wichtiges Detail\n> Zweite Zeile."
        );

        // Convert Callout to plain blockquote
        session.execute_command(Command::SetCalloutKind {
            open_line_start: Some(0),
            kind: None,
        });
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "> Wichtiges Detail\n> Zweite Zeile."
        );

        // Undo restores WARNING callout
        session.execute_command(Command::Undo);
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "> [!WARNING] Wichtiges Detail\n> Zweite Zeile."
        );
    }

    #[test]
    fn replace_all_across_400_paragraphs_keeps_blocks_outline_and_tables_exact() {
        for target_indices in [[5usize, 130, 260, 385], [50usize, 80, 110, 140]] {
            let mut md = String::new();
            for i in 0..400 {
                if target_indices.contains(&i) {
                    md.push_str(&format!("TODO Abschnitt {i}\n\n"));
                } else {
                    md.push_str(&format!(
                        "Absatz Nummer {i} mit normalem Fließtext ohne Treffer.\n\n"
                    ));
                }
            }
            md.push_str("| Spalte A | Spalte B |\n| --- | --- |\n| Zelle 1 | Zelle 2 |\n");

            let mut session = Session::new_headless();
            if let Some(tab) = session.active_doc_mut() {
                let rope = kmark_buffer::Rope::from_str(&md);
                tab.saved_rope = rope.clone();
                tab.rope = rope;
                tab.saved_revision = Some(tab.revision);
                tab.reparse();
            }
            assert!(!session.active_doc().unwrap().is_dirty());

            session.set_search_query("TODO", SearchOptions::default());
            let replaced = session.replace_all_matches("# TODO");
            assert_eq!(replaced, 4);

            let doc = session.active_doc().unwrap();
            assert!(doc.is_dirty());
            assert_eq!(
                doc.outline.len(),
                4,
                "all 4 scattered headings must appear in outline"
            );
            assert_eq!(doc.blocks, kmark_syntax::parse_blocks(&doc.rope));

            // Verify table byte ranges at the end of the document remain 100% accurate for table ops!
            let tbl_pos = doc.rope.to_string_lossless().find("Zelle 1").unwrap();
            session.jump_to_byte_offset(tbl_pos);
            session.execute_command(Command::TableInsertRowBelow);

            let doc_after_tbl = session.active_doc().unwrap();
            assert_eq!(
                doc_after_tbl.blocks,
                kmark_syntax::parse_blocks(&doc_after_tbl.rope)
            );
            let table_count = doc_after_tbl
                .blocks
                .iter()
                .filter(|b| {
                    matches!(b.kind, kmark_syntax::BlockKind::Table(ref t) if t.body_rows.len() == 2)
                })
                .count();
            assert_eq!(table_count, 1);

            // Two Undos return cleanly to the original saved state (`is_dirty() == false` in O(1)).
            session.execute_command(Command::Undo);
            session.execute_command(Command::Undo);
            assert!(!session.active_doc().unwrap().is_dirty());
        }
    }

    #[test]
    fn crash_recovery_persists_all_dirty_tabs_restores_orphans_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let rec_dir = dir.path().join("recovery");
        let existing_file = dir.path().join("article.md");
        std::fs::write(&existing_file, "# Saved On Disk\n\nOriginal paragraph.\n").unwrap();

        // Simulate Session A (crashed PID 999_999_991, guaranteed dead) with TWO dirty tabs:
        // Tab 0: opened from `existing_file` with unsaved edits (and NOT the active tab at flush time!)
        // Tab 1: untitled new tab with unsaved notes (active tab)
        {
            let mut crashed = Session::new_headless();
            crashed.recovery = RecoveryStore::with_directory_and_pid(&rec_dir, 999_999_991);
            crashed.open_file(&existing_file).unwrap();
            crashed.jump_to_byte_offset(crashed.active_doc().unwrap().rope.len_bytes());
            crashed.insert_text("\nUnsaved crash paragraph in file tab.\n");

            crashed.new_empty_tab();
            crashed.insert_text("# Scratch Idea\n\nUnsaved untitled tab.");

            // Flush must persist BOTH dirty tabs, not only the active one!
            crashed.flush_recovery_draft();
            let draft_files: Vec<_> = std::fs::read_dir(&rec_dir)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .collect();
            assert_eq!(
                draft_files.len(),
                2,
                "both dirty tabs must be written to recovery store"
            );
            // Drop `crashed` WITHOUT calling `clear_all_recovery_drafts()` to simulate SIGKILL/crash.
        }

        // Simulate Session B starting up afterwards:
        let mut restarted = Session::new_headless();
        restarted.recovery = RecoveryStore::with_directory_and_pid(&rec_dir, std::process::id());
        let recovered = restarted.recover_crash_drafts();
        assert_eq!(recovered, 2);
        assert_eq!(restarted.tab_count(), 2);

        // Both restored tabs are marked dirty, keep their paths/titles/contents, and dead-PID files are gone!
        restarted.set_active_tab(0);
        let t0 = restarted.active_doc().unwrap();
        assert!(t0.is_dirty());
        assert_eq!(
            t0.path.as_deref(),
            Some(std::fs::canonicalize(&existing_file).unwrap().as_path())
        );
        assert!(
            t0.rope
                .to_string_lossless()
                .contains("Unsaved crash paragraph")
        );

        restarted.set_active_tab(1);
        let t1 = restarted.active_doc().unwrap();
        assert!(t1.is_dirty());
        assert!(t1.path.is_none());
        assert_eq!(
            t1.rope.to_string_lossless(),
            "# Scratch Idea\n\nUnsaved untitled tab."
        );

        // Saving Tab 0 writes to the original file and removes its draft; clean shutdown removes remaining drafts.
        restarted.set_active_tab(0);
        restarted.save_active_tab().unwrap();
        assert!(
            std::fs::read_to_string(&existing_file)
                .unwrap()
                .contains("Unsaved crash paragraph")
        );

        restarted.clear_all_recovery_drafts();
        let leftover: Vec<_> = std::fs::read_dir(&rec_dir).unwrap().flatten().collect();
        assert!(
            leftover.is_empty(),
            "recovery directory must be empty after clean shutdown"
        );
    }

    #[test]
    fn large_document_above_2_mib_starts_with_exact_batched_word_count() {
        // 45,000 lines × 52 bytes ≈ 2.34 MiB (> 2 MiB), 8 words per line = 360,000 words.
        let line = "Kapitel Eins mit genau acht deutschen Wörtern hier.\n";
        let line_count = 45_000_usize;
        let big_md = line.repeat(line_count);
        assert!(big_md.len() > 2 * 1024 * 1024);

        let tab = DocumentTab::from_markdown_text(1, "big.md", &big_md);
        assert_eq!(tab.word_count, line_count * 8);

        let mut session = Session::new_headless();
        *session.active_doc_mut().unwrap() = tab;
        session.jump_to_byte_offset(0);
        session.insert_text("Zusatzwort Eins Zwei ");
        assert_eq!(session.active_doc().unwrap().word_count, line_count * 8 + 3);

        session.execute_command(Command::Undo);
        assert_eq!(session.active_doc().unwrap().word_count, line_count * 8);

        session.execute_command(Command::Redo);
        assert_eq!(session.active_doc().unwrap().word_count, line_count * 8 + 3);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn crash_recovery_recovers_reused_non_kmark_pid_and_spares_live_kmark_pid() {
        let dir = tempfile::tempdir().unwrap();
        let rec_dir = dir.path().join("recovery");

        // 1. Draft from PID 1 (init / systemd — alive on Linux, `/proc/1/comm` != `kmark*`):
        //    Simulates OS reusing a crashed KMark PID for a non-KMark process -> MUST recover!
        let reused_pid_store = RecoveryStore::with_directory_and_pid(&rec_dir, 1);
        reused_pid_store
            .save_draft(&RecoveryDraft {
                tab_id: 1,
                original_path: None,
                title: "PID Reused Draft".to_owned(),
                content: "# Reused PID\n\nMust be recovered.".to_owned(),
                timestamp_unix_secs: 100,
                cursor_byte: 0,
            })
            .unwrap();

        // 2. Draft from current test runner PID (`kmark_engine-*` -> starts with `"kmark"`):
        //    Simulates a concurrently running live KMark window -> MUST NOT steal!
        let live_kmark_pid = std::process::id();
        let live_kmark_store = RecoveryStore::with_directory_and_pid(&rec_dir, live_kmark_pid);
        live_kmark_store
            .save_draft(&RecoveryDraft {
                tab_id: 2,
                original_path: None,
                title: "Live KMark Window".to_owned(),
                content: "# Still Open\n\nBelongs to another KMark window.".to_owned(),
                timestamp_unix_secs: 200,
                cursor_byte: 0,
            })
            .unwrap();

        let observer_store = RecoveryStore::with_directory_and_pid(&rec_dir, 999_999_993);
        let orphans = observer_store.load_orphaned_drafts();
        assert_eq!(
            orphans.len(),
            1,
            "only the non-KMark reused PID draft should be treated as orphaned"
        );
        assert_eq!(orphans[0].1.title, "PID Reused Draft");
    }

    #[test]
    fn open_file_replaces_untouched_welcome_guide_and_deduplicates_tabs() {
        let dir = tempfile::tempdir().unwrap();
        let file_a = dir.path().join("alpha.md");
        let file_b = dir.path().join("beta.md");
        std::fs::write(&file_a, "# Alpha\n").unwrap();
        std::fs::write(&file_b, "# Beta\n").unwrap();

        let mut session = Session::new_headless();
        session.open_guide_tab();
        assert_eq!(session.tab_count(), 1);
        assert!(!session.active_doc().unwrap().rope.is_empty());

        // First real file opened into an untouched Welcome Guide window replaces tab 0.
        let idx_a = session.open_file(&file_a).unwrap();
        assert_eq!(idx_a, 0);
        assert_eq!(session.tab_count(), 1);
        assert_eq!(session.active_doc().unwrap().title, "alpha.md");

        // Second file opens as a second tab and becomes active.
        let idx_b = session.open_file(&file_b).unwrap();
        assert_eq!(idx_b, 1);
        assert_eq!(session.tab_count(), 2);
        assert_eq!(session.active_tab_index(), 1);
        assert_eq!(session.active_doc().unwrap().title, "beta.md");

        // Opening an already-open file focuses its existing tab without duplicating it.
        let idx_a_again = session.open_file(&file_a).unwrap();
        assert_eq!(idx_a_again, 0);
        assert_eq!(session.tab_count(), 2);
        assert_eq!(session.active_tab_index(), 0);

        // If a Welcome Guide tab was edited by the user, opening a file must preserve it.
        let mut dirty_guide_session = Session::new_headless();
        dirty_guide_session.open_guide_tab();
        dirty_guide_session.insert_text("Eigene Notiz\n");
        let idx_after_dirty = dirty_guide_session.open_file(&file_a).unwrap();
        assert_eq!(idx_after_dirty, 1);
        assert_eq!(dirty_guide_session.tab_count(), 2);
    }

    #[test]
    fn external_file_change_detection_reload_undo_ignore_and_deletion_work() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("watched.md");
        std::fs::write(&file, "# Version 1\n\nUrsprünglicher Text.\n").unwrap();

        let mut session = Session::new_headless();
        let idx = session.open_file(&file).unwrap();
        assert_eq!(
            session.check_tab_external_change(idx),
            ExternalDiskState::Unchanged
        );

        // 1. Re-writing identical content on disk must NOT trigger a false-positive banner.
        std::fs::write(&file, "# Version 1\n\nUrsprünglicher Text.\n").unwrap();
        assert_eq!(
            session.check_tab_external_change(idx),
            ExternalDiskState::Unchanged
        );

        // 2. External modification on disk + local unsaved edit -> Modified conflict;
        //    reloading loads disk content while keeping local edit reachable via Undo!
        session.jump_to_byte_offset(session.active_doc().unwrap().rope.len_bytes());
        session.insert_text("\nLokaler Entwurf.\n");
        assert!(session.active_doc().unwrap().is_dirty());

        std::fs::write(&file, "# Version 2\n\nExtern aktualisiert.\n").unwrap();
        assert_eq!(
            session.check_tab_external_change(idx),
            ExternalDiskState::Modified
        );

        session.reload_tab(idx).unwrap();
        assert_eq!(
            session.active_doc().unwrap().external_state,
            ExternalDiskState::Unchanged
        );
        assert!(!session.active_doc().unwrap().is_dirty());
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "# Version 2\n\nExtern aktualisiert.\n"
        );

        // Pressing Ctrl+Z (Undo) restores the pre-reload local draft!
        session.execute_command(Command::Undo);
        assert!(
            session
                .active_doc()
                .unwrap()
                .rope
                .to_string_lossless()
                .contains("Lokaler Entwurf.")
        );
        session.execute_command(Command::Redo);
        assert!(!session.active_doc().unwrap().is_dirty());

        // 3. Clicking Ignore dismisses the banner until a subsequent external change,
        //    and marks the buffer dirty relative to disk.
        std::fs::write(&file, "# Version 3\n\nDritte Änderung.\n").unwrap();
        assert_eq!(
            session.check_tab_external_change(idx),
            ExternalDiskState::Modified
        );
        session.ignore_external_change(idx);
        assert_eq!(
            session.check_tab_external_change(idx),
            ExternalDiskState::Unchanged
        );
        assert!(session.active_doc().unwrap().is_dirty());

        // Another external write re-triggers Modified!
        std::fs::write(&file, "# Version 4\n\nVierte Änderung.\n").unwrap();
        assert_eq!(
            session.check_tab_external_change(idx),
            ExternalDiskState::Modified
        );

        // Saving our own version overwrites disk and clears external_state + dirty flag.
        session.save_active_tab().unwrap();
        assert!(!session.active_doc().unwrap().is_dirty());
        assert_eq!(
            session.check_tab_external_change(idx),
            ExternalDiskState::Unchanged
        );

        // 4. External deletion marks tab Deleted and dirty so user cannot lose in-memory text.
        std::fs::remove_file(&file).unwrap();
        assert_eq!(
            session.check_tab_external_change(idx),
            ExternalDiskState::Deleted
        );
        assert!(session.active_doc().unwrap().is_dirty());
    }

    #[test]
    fn wysiwyg_enter_starts_paragraph_shift_enter_breaks_line_and_backspace_merges() {
        let mut session = Session::new_headless();
        session.execute_command(Command::SetViewMode(ViewMode::Wysiwyg));

        // Enter in Wysiwyg creates a real Markdown paragraph (`\n\n`)
        session.insert_text("Erster Absatz");
        session.handle_key(KeyCode::Enter, KeyModifiers::default());
        session.insert_text("Zweiter Absatz");
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "Erster Absatz\n\nZweiter Absatz"
        );
        assert_eq!(
            session
                .active_doc()
                .unwrap()
                .blocks
                .iter()
                .filter(|b| matches!(b.kind, BlockKind::Paragraph { .. }))
                .count(),
            2
        );

        // Shift+Enter inside a paragraph inserts a hard line break (`  \n`) within the SAME paragraph
        session.handle_key(
            KeyCode::Enter,
            KeyModifiers {
                shift: true,
                ..KeyModifiers::default()
            },
        );
        session.insert_text("Zweite Zeile im zweiten Absatz");
        assert_eq!(
            session
                .active_doc()
                .unwrap()
                .blocks
                .iter()
                .filter(|b| matches!(b.kind, BlockKind::Paragraph { .. }))
                .count(),
            2
        );

        // Left / Right and Backspace step across the hidden `\n\n` paragraph separator in 1 press!
        let second_start = "Erster Absatz\n\n".len();
        session.jump_to_byte_offset(second_start);
        session.handle_key(KeyCode::Left, KeyModifiers::default());
        assert_eq!(
            session.active_doc().unwrap().selection.head,
            "Erster Absatz".len()
        );
        session.handle_key(KeyCode::Right, KeyModifiers::default());
        assert_eq!(session.active_doc().unwrap().selection.head, second_start);

        session.handle_key(KeyCode::Backspace, KeyModifiers::default());
        assert!(
            session
                .active_doc()
                .unwrap()
                .rope
                .to_string_lossless()
                .starts_with("Erster AbsatzZweiter Absatz")
        );
    }

    #[test]
    fn apply_heading_inserts_blank_lines_around_headings_except_line_zero() {
        let mut session = Session::new_headless();
        session.insert_text("Titel oben\nAbsatz mitte\nUnterabschnitt\nAbsatz unten");

        // Line 0 heading: no blank line above, 1 blank line inserted below
        session.jump_to_byte_offset(2);
        session.execute_command(Command::SetHeading(1));
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "# Titel oben\n\nAbsatz mitte\nUnterabschnitt\nAbsatz unten"
        );

        // Mid-document heading: blank line inserted both above and below, no duplicates on level change
        let sub_pos = session
            .active_doc()
            .unwrap()
            .rope
            .to_string_lossless()
            .find("Unterabschnitt")
            .unwrap()
            + 3;
        session.jump_to_byte_offset(sub_pos);
        session.execute_command(Command::SetHeading(2));
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "# Titel oben\n\nAbsatz mitte\n\n## Unterabschnitt\n\nAbsatz unten"
        );

        // Changing H2 -> H3 preserves existing blank lines without adding duplicates
        session.execute_command(Command::SetHeading(3));
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            "# Titel oben\n\nAbsatz mitte\n\n### Unterabschnitt\n\nAbsatz unten"
        );
    }

    #[test]
    fn format_markdown_document_normalizes_headings_lists_tables_frontmatter_and_preserves_code_fences()
     {
        let messy = "\
---
title: Notiz
tags: [kde, markdown]
---
#   Haupttitel   
Absatz vorher   
-   Erster Punkt
    Folgezeile   
- [X]  Erledigt
Absatz danach


1. Eins
1. Zwei
9. Drei
##   Tabelle & Code
|Name|Wert|
|:---|---:|
|KMark|42|
```rust
fn demo() {
    let keep_trailing = 1;   
}
```
>   [!note]  Wichtiger Hinweis  
>Text im Callout   


";
        let mut session = Session::new_headless();
        session.insert_text(messy);

        assert!(session.format_active_document());
        let formatted = session.active_doc().unwrap().rope.to_string_lossless();

        let expected = "\
---
title: Notiz
tags: [kde, markdown]
---

# Haupttitel

Absatz vorher

- Erster Punkt
  Folgezeile
- [x] Erledigt

Absatz danach

1. Eins
2. Zwei
3. Drei

## Tabelle & Code

| Name  | Wert |
| ----- | ---: |
| KMark | 42   |

```rust
fn demo() {
    let keep_trailing = 1;   
}
```

> [!NOTE] Wichtiger Hinweis
> Text im Callout
";
        assert_eq!(formatted, expected);

        // Idempotence: formatting an already-clean document reports `false` (no-op)
        assert!(!session.format_active_document());

        // Undo restores the exact original unformatted text in a single step!
        session.execute_command(Command::Undo);
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            messy
        );
    }

    #[test]
    fn bare_urls_are_clickable_with_ctrl_across_all_modes_while_shift_selects() {
        let mut session = Session::new_headless();
        session.insert_text(
            "# Zielabschnitt\n\nBesuche www.kde.org/plasma und [Oben](#zielabschnitt).",
        );
        let mut measurer = kmark_layout::FallbackMeasurer;

        for mode in [
            ViewMode::Wysiwyg,
            ViewMode::LivePreview,
            ViewMode::Source,
            ViewMode::PlainText,
        ] {
            session.execute_command(Command::SetViewMode(mode));
            let frame = session
                .render_viewport(900.0, 600.0, &mut measurer)
                .unwrap();

            // Locate the glyph span carrying `https://www.kde.org/plasma`
            let mut url_hit_point: Option<(f32, f32)> = None;
            let mut row_y_mid = 0.0f32;
            for row in &frame.visual_rows {
                for span in &row.spans {
                    if span.link_url.as_deref() == Some("https://www.kde.org/plasma") {
                        url_hit_point = Some((
                            span.x + span.width * 0.5 - frame.scroll_x,
                            row.y_doc + row.height * 0.5 - frame.scroll_y,
                        ));
                        row_y_mid = row.y_doc + row.height * 0.5 - frame.scroll_y;
                        break;
                    }
                }
            }
            let (ux, uy) = url_hit_point.unwrap_or_else(|| {
                panic!("Expected clickable www.kde.org/plasma span in mode {mode:?}");
            });

            // 1. Hovering reports the normalized URL and enables the hand cursor only with Ctrl
            assert_eq!(
                session.link_at(ux, uy).as_deref(),
                Some("https://www.kde.org/plasma")
            );
            assert!(!session.hover_interactive_at(ux, uy, false));
            assert!(session.hover_interactive_at(ux, uy, true));

            // 2. Empty margin to the right and empty canvas below never falsely report a link
            assert_eq!(session.link_at(880.0, row_y_mid), None);
            assert_eq!(session.link_at(ux, 550.0), None);

            // 3. Ctrl+Click opens the external URL without altering selection/text
            let ctrl_res = session.handle_pointer_press(
                ux,
                uy,
                1,
                KeyModifiers {
                    ctrl: true,
                    ..KeyModifiers::default()
                },
            );
            assert_eq!(
                ctrl_res,
                PointerAction::OpenExternalUrl("https://www.kde.org/plasma".to_owned())
            );

            // 4. Plain click places the caret; Shift+Click extends text selection instead of opening!
            let _ = session.handle_pointer_press(ux - 20.0, uy, 1, KeyModifiers::default());
            let shift_res = session.handle_pointer_press(
                ux + 10.0,
                uy,
                1,
                KeyModifiers {
                    shift: true,
                    ..KeyModifiers::default()
                },
            );
            assert_eq!(shift_res, PointerAction::Handled);
            assert!(!session.active_doc().unwrap().selection.is_empty());
        }

        // 5. `#zielabschnitt` jumps to the target heading in-document
        assert!(session.jump_to_anchor("#zielabschnitt"));
        let head = session.active_doc().unwrap().selection.head;
        assert_eq!(head, "# ".len());
    }

    #[test]
    fn converts_console_box_tables_with_multiline_cells_and_blank_lines_plus_csv_tsv_and_html() {
        // 1. Exact real-world terminal box-drawing sample from Ordo #324 (including blank lines
        //    between rows and multi-line word-wrapped cells inside `├───┼───┤` bands!)
        let console_box = "\
Einleitung vorher

┌───────┬──────────────────────────────────────┬──────────────────────────────────────────────────────────────────────┐

│ # │ Punkt │ Bewertung │

├───────┼──────────────────────────────────────┼──────────────────────────────────────────────────────────────────────┤

│ 1 │ DDC-Zustand „vorher“ beim Verwerfen │ Doppelt abgesichert: copy.deepcopy(disp) für den Controller plus │

│ │ und in der A/B-Vorschau │ (Worker verändert GUI-Daten) erledigt. │

├───────┼──────────────────────────────────────┼──────────────────────────────────────────────────────────────────────┤

│ 8, │ │ │

│ 13, │ Warnungen │ Alles-clippt-Warnung in 1a | DDC-Readback nach 1c sind drin. │

│ 14 │ │ │

└───────┴──────────────────────────────────────┴──────────────────────────────────────────────────────────────────────┘

Absatz danach";

        let mut session = Session::new_headless();
        session.insert_text(console_box);

        // Place collapsed cursor right inside the middle of the console box table (no selection needed!)
        let mid_offset = console_box.find("Warnungen").unwrap();
        session.jump_to_byte_offset(mid_offset);
        assert!(session.can_convert_to_table());
        assert!(session.convert_to_markdown_table());

        let doc = session.active_doc().unwrap();
        let converted = doc.rope.to_string_lossless();
        assert!(converted.starts_with("Einleitung vorher\n\n| #"));
        assert!(converted.ends_with("|\n\nAbsatz danach"));

        // Verify parsed GFM Table AST has 2 merged body rows, 3 columns, and escaped `\|`
        let tbl = doc
            .blocks
            .iter()
            .find_map(|b| match &b.kind {
                BlockKind::Table(t) => Some(t),
                _ => None,
            })
            .expect("Expected converted Markdown Table block");
        assert_eq!(tbl.col_count, 3);
        assert_eq!(tbl.body_rows.len(), 2);
        assert_eq!(
            doc.rope
                .slice_to_string(tbl.body_rows[0].cells[1].trimmed_range.clone()),
            "DDC-Zustand „vorher“ beim Verwerfen und in der A/B-Vorschau"
        );
        assert_eq!(
            doc.rope
                .slice_to_string(tbl.body_rows[1].cells[0].trimmed_range.clone()),
            "8, 13, 14"
        );
        assert!(
            doc.rope
                .slice_to_string(tbl.body_rows[1].cells[2].trimmed_range.clone())
                .contains("\\|")
        );

        // Single-step Undo restores the exact original console dump
        session.execute_command(Command::Undo);
        assert_eq!(
            session.active_doc().unwrap().rope.to_string_lossless(),
            console_box
        );

        // 2. `psql` output with single header separator and `(2 rows)` footer
        let psql = "\
 id |  name  | role
----+--------+-------
  1 | Alice  | admin
  2 | Bob    | user
(2 rows)";
        let psql_tbl = parse_foreign_table(psql).expect("Expected psql table");
        assert_eq!(psql_tbl.cols, 3);
        assert_eq!(psql_tbl.rows.len(), 3);
        assert_eq!(psql_tbl.rows[0], vec!["id", "name", "role"]);
        assert_eq!(psql_tbl.rows[2], vec!["2", "Bob", "user"]);

        // 3. RFC-4180 CSV & semicolon-CSV with quoted commas, escaped `""`, and multi-line cells
        let csv = "Produkt,Beschreibung,Preis\n\"KMark \"\"Pro\"\"\",\"Editor,\nLinux/KDE\",0 €\n";
        let csv_tbl = parse_foreign_table(csv).expect("Expected RFC-4180 CSV table");
        assert_eq!(csv_tbl.cols, 3);
        assert_eq!(
            csv_tbl.rows[1],
            vec!["KMark \"Pro\"", "Editor, Linux/KDE", "0 €"]
        );

        // 4. HTML `<table>` clipboard paste via `paste_as_markdown_table`
        let mut html_sess = Session::new_headless();
        html_sess.insert_text("Notiz:");
        let html_clip = "<table><tr><th>Taste</th><th>Aktion</th></tr><tr><td>Strg+Alt+T</td><td>Tabelle &amp; Grid | Konverter</td></tr></table>";
        assert!(Session::can_paste_as_table("", html_clip));
        assert!(html_sess.paste_as_markdown_table("", html_clip));
        let html_out = html_sess.active_doc().unwrap().rope.to_string_lossless();
        assert!(html_out.contains("| Taste"));
        assert!(html_out.contains("Tabelle & Grid \\| Konverter"));

        // 5. Normal prose with commas is never falsely classified as a convertible table
        let prose = "Hallo zusammen,\ndas ist ein ganz normaler längerer deutscher Satz, der zwar ein Komma pro Zeile hat, aber natürlich Fließtext ist.";
        let mut prose_sess = Session::new_headless();
        prose_sess.insert_text(prose);
        prose_sess.jump_to_byte_offset(10);
        assert!(!prose_sess.can_convert_to_table());
    }

    #[test]
    fn toggles_full_window_width_while_preserving_configured_max_prose_width() {
        let mut session = Session::new_headless();
        session.insert_text(&"Breiter Fließtext über die gesamte Fensterbreite. ".repeat(24));
        let mut measurer = kmark_layout::FallbackMeasurer;

        // Default: capped at max_prose_width_px (880 px), centered in a 1600 px viewport
        assert!(!session.layout_config().full_window_width);
        assert_eq!(session.layout_config().max_prose_width_px, 880.0);
        let capped_rows = {
            let frame = session
                .render_viewport(1600.0, 900.0, &mut measurer)
                .unwrap();
            assert!(!frame.visual_rows.is_empty());
            assert!(frame.visual_rows[0].spans[0].x > 200.0);
            frame.visual_rows.len()
        };

        // Toggle Full Window Width ON: prose expands to full viewport width (~1504 px) and wraps into fewer rows
        session.execute_command(Command::ToggleFullWindowWidth);
        assert!(session.layout_config().full_window_width);
        assert_eq!(session.layout_config().max_prose_width_px, 880.0);
        {
            let frame = session
                .render_viewport(1600.0, 900.0, &mut measurer)
                .unwrap();
            assert!(frame.visual_rows[0].spans[0].x < 100.0);
            assert!(frame.visual_rows.len() < capped_rows);
        }

        // Toggle Full Window Width OFF: original max_prose_width_px (880 px) is restored intact
        session.execute_command(Command::ToggleFullWindowWidth);
        assert!(!session.layout_config().full_window_width);
        assert_eq!(session.layout_config().max_prose_width_px, 880.0);
        {
            let frame = session
                .render_viewport(1600.0, 900.0, &mut measurer)
                .unwrap();
            assert!(frame.visual_rows[0].spans[0].x > 200.0);
            assert_eq!(frame.visual_rows.len(), capped_rows);
        }
    }

    #[test]
    fn wysiwyg_reflows_soft_wrapped_paragraphs_and_renders_br_and_hard_breaks() {
        let mut measurer = kmark_layout::FallbackMeasurer;

        // 1. Soft-wrapped 3-line paragraph reflows onto 1 visual row on a wide WYSIWYG viewport,
        //    including inline bold spanning across a soft `\n`, while LivePreview keeps 3 physical rows!
        let mut session = Session::new_headless();
        session.execute_command(Command::SetViewMode(ViewMode::Wysiwyg));
        session.execute_command(Command::ToggleFullWindowWidth);
        session.insert_text("Kurze erste Zeile\nmit **fettem\nText** am Ende.");

        let wysiwyg_frame = session
            .render_viewport(1600.0, 900.0, &mut measurer)
            .unwrap();
        assert_eq!(wysiwyg_frame.visual_rows.len(), 1);

        session.execute_command(Command::SetViewMode(ViewMode::LivePreview));
        let live_frame = session
            .render_viewport(1600.0, 900.0, &mut measurer)
            .unwrap();
        assert_eq!(live_frame.visual_rows.len(), 3);

        // 2. Explicit hard breaks (`  \n`, `\\\n`, `<br>`, `<br/>`, `<br />`) and `<br>` in GFM table cells
        let mut hb_sess = Session::new_headless();
        hb_sess.execute_command(Command::SetViewMode(ViewMode::Wysiwyg));
        hb_sess.execute_command(Command::ToggleFullWindowWidth);
        hb_sess.insert_text("Zeile 1  \nZeile 2\\\nZeile 3<br>Zeile 4<br />\nZeile 5");

        let hb_frame = hb_sess
            .render_viewport(1600.0, 900.0, &mut measurer)
            .unwrap();
        assert_eq!(hb_frame.visual_rows.len(), 5);

        // Stepping Left / Right and Backspace across hidden `<br>` in WYSIWYG takes 1 keypress
        let z4_pos = hb_sess
            .active_doc()
            .unwrap()
            .rope
            .to_string_lossless()
            .find("Zeile 4")
            .unwrap();
        hb_sess.jump_to_byte_offset(z4_pos);
        hb_sess.handle_key(KeyCode::Left, KeyModifiers::default());
        assert_eq!(hb_sess.active_doc().unwrap().selection.head, z4_pos - 4); // right before `<br>`
        hb_sess.handle_key(KeyCode::Right, KeyModifiers::default());
        assert_eq!(hb_sess.active_doc().unwrap().selection.head, z4_pos); // right after `<br>`
        hb_sess.handle_key(KeyCode::Backspace, KeyModifiers::default());
        assert!(
            hb_sess
                .active_doc()
                .unwrap()
                .rope
                .to_string_lossless()
                .contains("Zeile 3Zeile 4")
        );

        // GFM table cell with `<br>` splits into 2 visual rows inside the cell
        let mut tbl_sess = Session::new_headless();
        tbl_sess.execute_command(Command::SetViewMode(ViewMode::Wysiwyg));
        tbl_sess.insert_text("| Spalte |\n| --- |\n| Oben<br>Unten |");
        let tbl_frame = tbl_sess
            .render_viewport(900.0, 600.0, &mut measurer)
            .unwrap();
        // 1 header row + 2 sub-rows inside the body cell = 3 visual rows
        assert_eq!(tbl_frame.visual_rows.len(), 3);
    }

    #[test]
    fn format_markdown_document_reflows_paragraphs_and_converts_br_except_in_tables_and_code() {
        let input = "\
Dies ist ein fertig bei 72 Zeichen
umgebrochener Absatz, der wieder
als sauberer Fließtext zusammengefügt wird.

Zeile A<br>Zeile B <br/> Zeile C<br />
Zeile D und Inline-Code `<br>` sowie \\<br> maskiert.

Erste mit Space-Break  
Zweite mit Backslash\\
Dritte weich
weitergeführt.

| Spalte A | Spalte B |
| --- | --- |
| Eins<br>Zwei | `<br/>` bleibt |
";

        let mut session = Session::new_headless();
        session.insert_text(input);
        assert!(session.format_active_document());

        let formatted = session.active_doc().unwrap().rope.to_string_lossless();
        let expected = "\
Dies ist ein fertig bei 72 Zeichen umgebrochener Absatz, der wieder als sauberer Fließtext zusammengefügt wird.

Zeile A  
Zeile B  
Zeile C  
Zeile D und Inline-Code `<br>` sowie \\<br> maskiert.

Erste mit Space-Break  
Zweite mit Backslash\\
Dritte weich weitergeführt.

| Spalte A     | Spalte B       |
| ------------ | -------------- |
| Eins<br>Zwei | `<br/>` bleibt |
";
        assert_eq!(formatted, expected);

        // Formatter must remain 100% idempotent on already formatted output
        assert!(!session.format_active_document());
    }

    #[test]
    fn renders_tinted_blockquote_card_when_palette_quote_bg_is_configured() {
        let mut measurer = kmark_layout::FallbackMeasurer;
        let mut session = Session::new_headless();
        session.insert_text("> Literarisches Zitat im Stil von Folio & Rag.");

        let count_quote_bg_rects = |frame: &kmark_layout::ViewportFrame,
                                    target: kmark_layout::Rgba| {
            frame
                .draw_cmds
                .iter()
                .filter(|cmd| {
                    matches!(
                        cmd,
                        kmark_layout::DrawCmd::FillRect { color, rect, .. }
                            if *color == target && rect.w > 100.0
                    )
                })
                .count()
        };

        // Default Breeze palette (`quote_bg.a == 0`): no background card drawn behind plain blockquote
        let folio_quote_bg = kmark_layout::Rgba::rgba(0xEA, 0xE2, 0xD3, 145);
        let frame_default = session
            .render_viewport(900.0, 600.0, &mut measurer)
            .unwrap();
        assert_eq!(count_quote_bg_rects(frame_default, folio_quote_bg), 0);

        // Folio & Rag Cotton palette (`quote_bg` configured): warm tinted card is emitted behind blockquote
        let mut folio_pal = kmark_layout::ThemePalette::breeze_light();
        folio_pal.canvas_bg = kmark_layout::Rgba::rgb(0xFA, 0xF6, 0xEE);
        folio_pal.text_fg = kmark_layout::Rgba::rgb(0x2C, 0x25, 0x1D);
        folio_pal.accent = kmark_layout::Rgba::rgb(0xB8, 0x5A, 0x3A);
        folio_pal.quote_bar = kmark_layout::Rgba::rgb(0xB8, 0x5A, 0x3A);
        folio_pal.quote_bg = folio_quote_bg;
        session.set_palette(folio_pal);

        let frame_folio = session
            .render_viewport(900.0, 600.0, &mut measurer)
            .unwrap();
        assert_eq!(count_quote_bg_rects(frame_folio, folio_quote_bg), 1);
    }
}
