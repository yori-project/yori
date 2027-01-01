//! A pane's drawn rows as runs of cells that look the same, for `state` when asked.

use super::super::pane::SeenPane;
use super::super::render::{CellView, RowView};
use serde_json::{Value, json};
use yori_vt::{Color, Rgb, Underline, Width};

/// A run of cells that look the same: its first cell, its column in the
/// pane, its text, and how many cells wide it is.
type Run = (CellView, usize, String, usize);

/// A pane's drawn rows (cropped as drawn) as runs of cells that look the
/// same: their text, resolved colours and attributes. `state` adds them
/// when asked (`"styles": true`), since they're big.
pub fn styled_rows(p: &SeenPane) -> Value {
    let (left, top) = p.crop();
    let (cols, rows) = (usize::from(p.cells.cols), usize::from(p.cells.rows));
    let palette = &p.frame.colors.palette;
    let out: Vec<Value> = p
        .frame
        .rows
        .iter()
        .skip(usize::from(top))
        .take(rows)
        .map(|row| Value::from(row_runs(row, usize::from(left), cols, palette)))
        .collect();
    Value::from(out)
}

/// The runs of `cols` cells of `row` from column `left`, without the
/// blank, unstyled ones at its end.
fn row_runs(row: &RowView, left: usize, cols: usize, palette: &[Rgb; 256]) -> Vec<Value> {
    let mut runs: Vec<Value> = Vec::new();
    let mut current: Option<Run> = None;
    for (col, cell) in row.cells.iter().enumerate().skip(left).take(cols) {
        if cell.width == Width::SpacerTail {
            if let Some(run) = current.as_mut() {
                run.3 += 1;
            }
            continue;
        }
        let text = match row.cell_text(cell) {
            "" => " ",
            t => t,
        };
        let same = current.as_ref().is_some_and(|(c, ..)| looks_same(c, cell));
        if !same && let Some(run) = current.take() {
            runs.push(run_json(run, palette));
        }
        match current.as_mut() {
            Some(run) => {
                run.2.push_str(text);
                run.3 += 1;
            }
            None => current = Some((*cell, col - left, text.to_string(), 1)),
        }
    }
    if let Some(run) = current.take() {
        runs.push(run_json(run, palette));
    }
    // Trailing blank, unstyled cells say nothing.
    while runs.last().is_some_and(is_blank) {
        runs.pop();
    }
    runs
}

/// Whether two cells look the same: one run holds both.
fn looks_same(a: &CellView, b: &CellView) -> bool {
    a.style == b.style && a.fg == b.fg && a.bg == b.bg && a.hyperlink == b.hyperlink
}

/// Whether a run says nothing: blank text, no background, no attributes
/// and no underline.
fn is_blank(r: &Value) -> bool {
    r["text"].as_str().is_some_and(|t| t.trim().is_empty())
        && r["bg"].is_null()
        && r["attrs"].as_array().is_some_and(|a| a.is_empty())
        && r["underline"].is_null()
}

/// One run: its column, text, width, colours and attributes, with the
/// pane's palette resolving a palette colour.
fn run_json((cell, col, text, width): Run, palette: &[Rgb; 256]) -> Value {
    let hex = |c: Option<Rgb>| c.map(|c| format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b));
    let s = cell.style;
    let mut attrs = Vec::new();
    for (on, name) in [
        (s.bold, "bold"),
        (s.italic, "italic"),
        (s.faint, "faint"),
        (s.blink, "blink"),
        (s.inverse, "inverse"),
        (s.invisible, "invisible"),
        (s.strikethrough, "strikethrough"),
        (s.overline, "overline"),
        (cell.hyperlink, "hyperlink"),
    ] {
        if on {
            attrs.push(name);
        }
    }
    let underline_color = match s.underline_color {
        Color::Default => None,
        Color::Palette(i) => hex(Some(palette[usize::from(i)])),
        Color::Rgb(c) => hex(Some(c)),
    };
    json!({
        "col": col,
        "text": text,
        "cells": width,
        "fg": hex(cell.fg),
        "bg": hex(cell.bg),
        "attrs": attrs,
        "underline": underline_word(s.underline),
        "underline_color": underline_color,
    })
}

/// An underline's word, `None` for none.
fn underline_word(underline: Underline) -> Option<&'static str> {
    match underline {
        Underline::None => None,
        Underline::Single => Some("single"),
        Underline::Double => Some("double"),
        Underline::Curly => Some("curly"),
        Underline::Dotted => Some("dotted"),
        Underline::Dashed => Some("dashed"),
    }
}
