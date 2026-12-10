use crate::agent::{Paste, UserPrompt};

const INTERRUPTIONS: [&str; 4] = [
    "[Request interrupted by user for tool use]",
    "[Request interrupted by user]",
    "[Request interrupted for tool use]",
    "[Request interrupted]",
];
const OPENING: &str = "<pasted_content";

pub fn read_prompt(raw: &str) -> UserPrompt {
    let (interrupted, rest) = without_interruption(raw);
    let (kept, pastes) = without_pastes(rest);
    let text = if interrupted || !pastes.is_empty() {
        tidy(&kept)
    } else {
        raw.to_owned()
    };
    UserPrompt {
        text,
        interrupted,
        pastes,
    }
}

fn without_interruption(raw: &str) -> (bool, &str) {
    let start = raw.trim_start();
    INTERRUPTIONS
        .iter()
        .find_map(|marker| start.strip_prefix(marker))
        .map_or((false, raw), |rest| (true, rest))
}

fn without_pastes(text: &str) -> (String, Vec<Paste>) {
    let mut kept = String::new();
    let mut pastes = Vec::new();
    let mut rest = text;
    while let Some((before, paste, after)) = next_paste(rest) {
        kept.push_str(before);
        pastes.push(paste);
        rest = after;
    }
    kept.push_str(rest);
    (kept, pastes)
}

fn next_paste(text: &str) -> Option<(&str, Paste, &str)> {
    let mut from = 0;
    loop {
        let start = from + text[from..].find(OPENING)?;
        if let Some((paste, after)) = paste_at(&text[start..]) {
            return Some((&text[..start], paste, after));
        }
        from = start + OPENING.len();
    }
}

fn paste_at(text: &str) -> Option<(Paste, &str)> {
    let tag_end = text.find('>')?;
    let attributes = &text[OPENING.len()..tag_end];
    if !is_paste_id(attributes) {
        return None;
    }
    let closing = format!("</pasted_content{attributes}>");
    let body = &text[tag_end + 1..];
    let body_end = body.find(&closing)?;
    let after = without_leading_newline(&body[body_end + closing.len()..]);
    Some((paste(without_edge_newlines(&body[..body_end])), after))
}

fn is_paste_id(attributes: &str) -> bool {
    attributes.is_empty()
        || attributes
            .strip_prefix(" id=\"")
            .and_then(|rest| rest.strip_suffix('"'))
            .is_some_and(|id| !id.contains('"'))
}

fn paste(content: &str) -> Paste {
    let lines = if content.is_empty() {
        0
    } else {
        content.split('\n').count()
    };
    Paste {
        content: content.to_owned(),
        lines: u32::try_from(lines).unwrap_or(u32::MAX),
    }
}

fn without_edge_newlines(text: &str) -> &str {
    let text = without_leading_newline(text);
    text.strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text)
}

fn without_leading_newline(text: &str) -> &str {
    text.strip_prefix("\r\n")
        .or_else(|| text.strip_prefix('\n'))
        .unwrap_or(text)
}

fn tidy(text: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in text.split('\n') {
        let blank = line.trim_end_matches('\r').is_empty();
        let after_blank = lines
            .last()
            .is_some_and(|previous| previous.trim_end_matches('\r').is_empty());
        if !(blank && after_blank) {
            lines.push(line);
        }
    }
    lines
        .join("\n")
        .trim_start_matches(['\r', '\n'])
        .trim_end()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasted(content: &str, lines: u32) -> Paste {
        Paste {
            content: content.into(),
            lines,
        }
    }

    #[test]
    fn a_plain_prompt_is_kept_as_it_is() {
        assert_eq!(
            read_prompt("  indented\n\n\n\nstep 2"),
            UserPrompt::plain("  indented\n\n\n\nstep 2")
        );
    }

    #[test]
    fn an_interruption_marker_becomes_a_flag() {
        let prompt = read_prompt("[Request interrupted by user]tas testé ?");
        assert!(prompt.interrupted);
        assert_eq!(prompt.text, "tas testé ?");
    }

    #[test]
    fn every_interruption_marker_is_recognized_even_after_blank_lines() {
        for marker in INTERRUPTIONS {
            let prompt = read_prompt(&format!("\n{marker}ok"));
            assert!(prompt.interrupted, "{marker}");
            assert_eq!(prompt.text, "ok");
        }
    }

    #[test]
    fn a_text_that_only_looks_like_an_interruption_is_kept() {
        assert_eq!(
            read_prompt("[Request interrupted by the cat]"),
            UserPrompt::plain("[Request interrupted by the cat]")
        );
    }

    #[test]
    fn pasted_content_is_taken_out_of_the_prompt() {
        let raw = "regarde ça\n\n<pasted_content id=\"b8d1\">\nServer exited\nNode.js v26\n</pasted_content id=\"b8d1\">\nmerci";
        assert_eq!(
            read_prompt(raw),
            UserPrompt {
                text: "regarde ça\n\nmerci".into(),
                interrupted: false,
                pastes: vec![pasted("Server exited\nNode.js v26", 2)],
            }
        );
    }

    #[test]
    fn the_blank_lines_left_by_a_paste_are_folded() {
        let raw = "avant\n\n<pasted_content>\nx\n</pasted_content>\n\n\naprès";
        assert_eq!(read_prompt(raw).text, "avant\n\naprès");
    }

    #[test]
    fn several_pastes_are_read_with_or_without_an_id() {
        let raw = "<pasted_content>\none\n</pasted_content>\n<pasted_content id=\"a4d7\">\ntwo\n</pasted_content id=\"a4d7\">";
        let prompt = read_prompt(raw);
        assert_eq!(prompt.pastes, vec![pasted("one", 1), pasted("two", 1)]);
        assert_eq!(prompt.text, "");
    }

    #[test]
    fn a_paste_ends_only_at_its_own_closing_tag() {
        let raw = "<pasted_content id=\"a\">\ncode: \"</pasted_content>\" end\n</pasted_content id=\"a\">\nmerci";
        let prompt = read_prompt(raw);
        assert_eq!(
            prompt.pastes,
            vec![pasted("code: \"</pasted_content>\" end", 1)]
        );
        assert_eq!(prompt.text, "merci");
    }

    #[test]
    fn a_paste_that_never_ends_stays_in_the_text() {
        assert_eq!(
            read_prompt("<pasted_content id=\"x\">\nhalf"),
            UserPrompt::plain("<pasted_content id=\"x\">\nhalf")
        );
        assert_eq!(
            read_prompt("<pasted_content"),
            UserPrompt::plain("<pasted_content")
        );
    }

    #[test]
    fn windows_line_endings_are_read() {
        let prompt =
            read_prompt("<pasted_content id=\"a\">\r\nx\r\ny\r\n</pasted_content id=\"a\">\r\nok");
        assert_eq!(prompt.pastes, vec![pasted("x\r\ny", 2)]);
        assert_eq!(prompt.text, "ok");
    }

    #[test]
    fn a_stray_opening_tag_does_not_hide_the_pastes_after_it() {
        let prompt = read_prompt(
            "why does <pasted_content appear? <pasted_content>\nlog\n</pasted_content>",
        );
        assert_eq!(prompt.pastes, vec![pasted("log", 1)]);
        assert_eq!(prompt.text, "why does <pasted_content appear?");
    }

    #[test]
    fn a_tag_that_only_looks_like_a_paste_is_kept() {
        assert_eq!(
            read_prompt("compare <pasted_contents>a</pasted_contents> with b"),
            UserPrompt::plain("compare <pasted_contents>a</pasted_contents> with b")
        );
        assert_eq!(
            read_prompt("<pasted_content foo>a</pasted_content foo>"),
            UserPrompt::plain("<pasted_content foo>a</pasted_content foo>")
        );
    }

    #[test]
    fn trailing_blank_lines_of_a_paste_are_counted() {
        assert_eq!(
            read_prompt("<pasted_content>\na\n\n</pasted_content>").pastes,
            vec![pasted("a\n", 2)]
        );
    }

    #[test]
    fn windows_blank_lines_left_by_a_paste_are_folded() {
        let raw = "avant\r\n\r\n<pasted_content>\r\nx\r\n</pasted_content>\r\n\r\n\r\naprès";
        assert_eq!(read_prompt(raw).text, "avant\r\n\r\naprès");
    }

    #[test]
    fn the_indentation_after_an_interruption_is_kept() {
        assert_eq!(
            read_prompt("[Request interrupted by user]\n    indented code").text,
            "    indented code"
        );
    }

    #[test]
    fn an_empty_paste_has_no_lines() {
        assert_eq!(
            read_prompt("<pasted_content>\n</pasted_content>").pastes,
            vec![pasted("", 0)]
        );
    }
}
