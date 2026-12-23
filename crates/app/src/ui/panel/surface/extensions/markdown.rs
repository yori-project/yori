//! A deliberately inert subset of Markdown: headings, lists, paragraphs
//! and code become plain text to draw. Links stay as written, and lines
//! with HTML or an embedded picture are left out.

#[derive(Debug, PartialEq)]
pub(super) enum Block {
    Heading {
        level: usize,
        text: String,
    },
    Item {
        marker: String,
        text: String,
    },
    Paragraph(String),
    /// Lines kept apart as written: a code block's, or a table's rows.
    Code(Vec<String>),
}

pub(super) fn parse(text: &str) -> Vec<Block> {
    let mut blocks = vec![];
    let mut fenced = false;
    // Whether the line before may go on in this one.
    let mut open = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("```") {
            fenced = !fenced;
            open = false;
        } else if fenced {
            add(&mut blocks, open, Block::Code(vec![raw.trim_end().replace('\t', "    ")]));
            open = true;
        } else if line.is_empty() || is_rule(line) {
            open = false;
        } else if !line.contains('<') && !line.contains("![") {
            let block = block(line);
            let heading = matches!(block, Block::Heading { .. });
            add(&mut blocks, open, block);
            open = !heading;
        }
    }
    blocks
}

/// Put `block` after the others, or on the end of the last when that is
/// `open` and `block` only carries it on.
fn add(blocks: &mut Vec<Block>, open: bool, block: Block) {
    match (blocks.last_mut().filter(|_| open), block) {
        (Some(Block::Paragraph(text) | Block::Item { text, .. }), Block::Paragraph(more)) => {
            text.push(' ');
            text.push_str(&more);
        }
        (Some(Block::Code(lines)), Block::Code(more)) => lines.extend(more),
        (_, block) => blocks.push(block),
    }
}

fn block(line: &str) -> Block {
    let title = line.trim_start_matches('#');
    if title.len() < line.len() {
        return Block::Heading { level: line.len() - title.len(), text: plain(title.trim()) };
    }
    if line.starts_with('|') {
        return Block::Code(vec![line.into()]);
    }
    if let Some((marker, text)) = line.split_once(' ') {
        let numbered = marker.strip_suffix('.').is_some_and(|n| n.parse::<u16>().is_ok());
        if numbered || matches!(marker, "-" | "*" | "+") {
            let marker = if numbered { marker } else { "•" };
            return Block::Item { marker: marker.into(), text: plain(text.trim()) };
        }
    }
    Block::Paragraph(plain(line))
}

fn is_rule(line: &str) -> bool {
    line.len() >= 3 && ['-', '*', '_'].iter().any(|&mark| line.chars().all(|c| c == mark))
}

fn plain(text: &str) -> String {
    text.replace("**", "").replace('`', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraph(text: &str) -> Block {
        Block::Paragraph(text.into())
    }

    fn item(marker: &str, text: &str) -> Block {
        Block::Item { marker: marker.into(), text: text.into() }
    }

    #[test]
    fn publisher_copy_is_never_an_active_control() {
        assert!(parse("![x](https://example.org/track)").is_empty());
        assert!(parse("<script>evil()</script>").is_empty());
        assert_eq!(parse("- [x](file:///x)"), [item("•", "[x](file:///x)")]);
    }

    #[test]
    fn blocks_keep_their_kind_and_wrapped_lines_join() {
        let text =
            "## **Heading**\nOne line\ngoes on.\n\nAnother.\n- first\n  still first\n- second\n1. counted\n---\nEnd";
        assert_eq!(
            parse(text),
            [
                Block::Heading { level: 2, text: "Heading".into() },
                paragraph("One line goes on."),
                paragraph("Another."),
                item("•", "first still first"),
                item("•", "second"),
                item("1.", "counted"),
                paragraph("End"),
            ]
        );
    }

    #[test]
    fn code_and_tables_keep_their_lines() {
        assert_eq!(
            parse("```sh\nrun  this\n\n  # not a heading\n```\n| a | b |\n| c | d |"),
            [
                Block::Code(vec!["run  this".into(), "".into(), "  # not a heading".into()]),
                Block::Code(vec!["| a | b |".into(), "| c | d |".into()]),
            ]
        );
    }
}
