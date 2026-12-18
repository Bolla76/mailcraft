// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! Numbers and Latin words that read from the left inside text written from the right (#2909).
//!
//! egui 0.37 shapes each run of text in one font in the direction of its first letter, so in an
//! Arabic or Hebrew run a number or a Latin word comes out mirrored: 2026 as 6202, `2,800` as
//! `008,2`, a name `كشف 2026.pdf` as `fdp.6202 كشف`. Until the toolkit orders the runs of a line
//! itself (emilk/egui#8822, `mailcraft_html::ltr_runs`), such a part is handed to it already
//! turned round (and its brackets swapped, which the shaper swaps back), so that the shaper's
//! turn puts it the right way again. Which parts come out mirrored depends on the fonts (one that
//! has both the Arabic letters and the digits shapes them in one run; with a font for each, the
//! digits are a run of their own and come out right), so the text is laid out once to see: only
//! a part that the toolkit drew mirrored is turned. When the toolkit gets it right itself, none is.
//!
//! What is copied is the text as it was written: [`job`] gives it back beside the job it lays out.

use egui::epaint::text::FontsView;
use egui::text::{LayoutJob, TextWrapping};

/// `job` as it is to be handed to egui, the numbers and Latin words egui would draw mirrored turned
/// round, and the text as it was written when that differs (for a copy).
pub fn job(fonts: &mut FontsView<'_>, job: LayoutJob) -> (LayoutJob, Option<String>) {
    if !mailcraft_html::has_right_to_left(&job.text) {
        return (job, None);
    }
    let runs = mailcraft_html::ltr_runs(&job.text);
    if runs.is_empty() {
        return (job, None);
    }
    // Laid out with no wrapping, so that each line of the text is one row, in the order the
    // toolkit draws its glyphs. Glyphs that take no room are left out: the marks over a letter
    // (egui names each after its letter) and the empty glyphs egui adds after a run shaped from
    // the right (one for each character after the run's first, in written order, which would read
    // as the run the right way round).
    let probe = LayoutJob { wrap: TextWrapping::no_max_width(), ..job.clone() };
    let galley = fonts.layout_job(probe);
    let rows: Vec<String> = galley
        .rows
        .iter()
        .map(|row| {
            let glyphs = row.row.glyphs.iter();
            glyphs.filter(|g| g.advance_width > 0.0).map(|g| g.chr).collect()
        })
        .collect();
    let mut shown = job.text.clone();
    let mut turned = false;
    for run in runs {
        // The row the run is drawn on: one for each line break before it.
        let line = if job.break_on_newline { job.text.get(..run.start).map_or(0, |t| t.matches('\n').count()) } else { 0 };
        let Some(row) = rows.get(line) else { continue };
        // A run is shaped in pieces where it crosses from one section to the next.
        let first_section = job.sections.partition_point(|s| s.byte_range.end.0 <= run.start);
        for section in job.sections.iter().skip(first_section).take_while(|s| s.byte_range.start.0 < run.end) {
            let (from, to) = (run.start.max(section.byte_range.start.0), run.end.min(section.byte_range.end.0));
            let Some(piece) = job.text.get(from..to) else { continue };
            // Mirrored: the row has it the other way round and nowhere as written. When it has
            // both (the same number once each way), it is left as the toolkit draws it.
            let written: String = piece.chars().filter(|&c| !is_mark(c)).collect();
            let backwards: String = written.chars().rev().collect();
            if backwards == written || !stands_in(row, &backwards) || stands_in(row, &written) {
                continue;
            }
            // The same bytes in the same place: the turned piece is as long as the written one.
            if shown.is_char_boundary(from) && shown.is_char_boundary(to) {
                shown.replace_range(from..to, &turned_round(piece));
                turned = true;
            }
        }
    }
    if !turned {
        return (job, None);
    }
    let written = job.text.clone();
    (LayoutJob { text: shown, ..job }, Some(written))
}

/// [`job`] for a text in one font and colour: the text to hand to egui.
pub fn text(fonts: &mut FontsView<'_>, text: &str, font: egui::FontId) -> String {
    let format = egui::text::TextFormat { font_id: font, ..Default::default() };
    job(fonts, LayoutJob::single_section(text.to_string(), format)).0.text
}

/// Whether `piece` is drawn in `row` as a whole, not as the end of a longer number or word.
fn stands_in(row: &str, piece: &str) -> bool {
    row.match_indices(piece).any(|(at, _)| {
        let before = row.get(..at).and_then(|t| t.chars().next_back());
        let after = row.get(at + piece.len()..).and_then(|t| t.chars().next());
        !before.is_some_and(joins) && !after.is_some_and(joins)
    })
}

/// A digit or a letter that reads from the left: next to a number or a Latin word, it is part of it.
fn joins(c: char) -> bool {
    let mut utf8 = [0u8; 4];
    c.is_alphanumeric() && !mailcraft_html::has_right_to_left(c.encode_utf8(&mut utf8))
}

/// `piece` the other way round, a letter keeping the marks over it and each bracket the other
/// way about, as the shaper's own turn will undo it.
fn turned_round(piece: &str) -> String {
    let mut clusters: Vec<String> = Vec::new();
    for c in piece.chars() {
        match clusters.last_mut() {
            Some(last) if is_mark(c) => last.push(c),
            _ => clusters.push(mirrored(c).to_string()),
        }
    }
    clusters.into_iter().rev().collect()
}

/// A combining mark: it goes with the letter before it.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}' | '\u{FE00}'..='\u{FE0F}' | '\u{FE20}'..='\u{FE2F}')
}

/// The other half of a bracket (Bidi_Mirroring_Glyph, for the pairs a Latin run has).
fn mirrored(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '\u{00AB}' => '\u{00BB}',
        '\u{00BB}' => '\u{00AB}',
        '\u{2039}' => '\u{203A}',
        '\u{203A}' => '\u{2039}',
        _ => c,
    }
}
