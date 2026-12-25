//! Presentation-layer text cleaner and incremental sentence chunker for streaming TTS.
//!
//! Homefellow's Ask invariant forbids parsing user questions or semantically rewriting model
//! answers. This module operates strictly on visual presentation syntax — removing `<think>`
//! reasoning blocks and Markdown punctuation (`**`, `*`, `` ` ``, `#`, list markers, link URLs)
//! and splitting visible prose on natural sentence boundaries so Pocket TTS can start speaking
//! within ~100 ms of the first completed clause.

/// Maximum soft length (in bytes) before breaking a long sentence on a clause separator.
const SOFT_CLAUSE_LIMIT: usize = 120;
/// Hard ceiling (in bytes) so a run-on line without punctuation still streams cleanly.
const HARD_CHUNK_LIMIT: usize = 220;

/// Abbreviations that precede a word (often capitalized) and do not end a sentence.
const NON_BREAKING_PREFIXES: &[&str] = &[
    "dr.", "mr.", "mrs.", "ms.", "prof.", "st.", "vs.", "e.g.", "i.e.", "jan.", "feb.", "mar.",
    "apr.", "jun.", "jul.", "aug.", "sep.", "sept.", "oct.", "nov.", "dec.", "mon.", "tue.",
    "wed.", "thu.", "fri.", "sat.", "sun.",
];

/// Abbreviations that may either appear mid-sentence (`8 a.m. tomorrow`) or close a sentence
/// before a new capitalized sentence (`at 9:30 a.m. Bring shin guards`).
const MAY_END_SENTENCE: &[&str] = &["a.m.", "p.m.", "jr.", "sr.", "etc."];

/// Strips `<think>...</think>` blocks (including an unclosed trailing `<think>` while Ask is
/// still streaming its reasoning) and returns only the visible answer text.
pub fn strip_thinking(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find("<think>") {
        out.push_str(&rest[..start]);
        let after = &rest[start + "<think>".len()..];
        if let Some(end) = after.find("</think>") {
            rest = &after[end + "</think>".len()..];
        } else {
            // Still inside an unclosed thinking block: emit nothing from here onward.
            return out;
        }
    }
    out.push_str(rest);
    out
}

/// Cleans visual Markdown syntax from visible Ask prose for speech synthesis without altering
/// words, names, dates, or meaning.
pub fn clean_for_speech(raw: &str) -> String {
    let visible = strip_thinking(raw);
    let mut lines_out = Vec::new();
    let mut in_fence = false;

    for line in visible.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }

        // Strip leading Markdown heading markers (`#`, `##`, ...), blockquotes (`>`), and bullets.
        let mut s = trimmed;
        while let Some(after) = s.strip_prefix('#') {
            s = after.trim_start();
        }
        if let Some(after) = s.strip_prefix('>') {
            s = after.trim_start();
        }
        for bullet in ["- ", "* ", "+ ", "• ", "– ", "— "] {
            if let Some(after) = s.strip_prefix(bullet) {
                s = after.trim_start();
                break;
            }
        }
        // Strip leading checkbox syntax `[ ] ` or `[x] `.
        for box_prefix in ["[ ] ", "[x] ", "[X] "] {
            if let Some(after) = s.strip_prefix(box_prefix) {
                s = after.trim_start();
                break;
            }
        }

        let cleaned = strip_inline_markdown(s);
        let collapsed = collapse_spaces(&cleaned);
        if !collapsed.is_empty() {
            lines_out.push(collapsed);
        }
    }

    // Separate visual list/paragraph lines cleanly so adjacent lines do not fuse words together.
    let mut joined = String::new();
    for (idx, line) in lines_out.iter().enumerate() {
        if idx > 0 {
            if !joined.ends_with(['.', '?', '!', ':', ';']) {
                joined.push('.');
            }
            joined.push(' ');
        }
        joined.push_str(line);
    }
    joined
}

fn strip_inline_markdown(s: &str) -> String {
    // First convert Markdown links `[label](url)` -> `label`.
    let mut unlinked = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open_b) = rest.find('[') {
        let before = &rest[..open_b];
        let after_b = &rest[open_b + 1..];
        if let Some(close_b) = after_b.find("](") {
            let label = &after_b[..close_b];
            let after_lp = &after_b[close_b + 2..];
            if let Some(close_p) = after_lp.find(')') {
                unlinked.push_str(before);
                unlinked.push_str(label);
                rest = &after_lp[close_p + 1..];
                continue;
            }
        }
        unlinked.push_str(before);
        unlinked.push('[');
        rest = after_b;
    }
    unlinked.push_str(rest);

    // Strip emphasis/code delimiters (`**`, `__`, `*`, `` ` ``, `~~`) while keeping underscores
    // inside identifiers intact.
    let mut out = String::with_capacity(unlinked.len());
    let chars: Vec<char> = unlinked.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '*' || c == '`' {
            i += 1;
            continue;
        }
        if c == '~' && i + 1 < chars.len() && chars[i + 1] == '~' {
            i += 2;
            continue;
        }
        if c == '_' {
            let prev_alnum = i > 0 && chars[i - 1].is_alphanumeric();
            let next_alnum = i + 1 < chars.len() && chars[i + 1].is_alphanumeric();
            if !(prev_alnum && next_alnum) {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Incremental sentence chunker that consumes Ask's streaming `partial` snapshots and yields
/// ready-to-speak chunks as soon as each sentence or clause completes.
#[derive(Debug, Default, Clone)]
pub struct SentenceChunker {
    /// Cleaned visible text already emitted as speech chunks.
    emitted_bytes: usize,
    /// Latest cleaned visible text seen so far.
    latest_cleaned: String,
}

impl SentenceChunker {
    /// Creates a fresh chunker for one Ask answer turn.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds the latest cumulative `partial` string from `ask_step` (which may include `<think>`
    /// tags and Markdown) and returns any newly completed spoken chunks ready for TTS.
    pub fn push_cumulative(&mut self, raw_partial: &str) -> Vec<String> {
        let cleaned = clean_for_speech(raw_partial);
        // Guard against a rare rewrite/reset of the partial buffer (e.g., retry after cutoff).
        if !cleaned
            .starts_with(&self.latest_cleaned[..self.emitted_bytes.min(self.latest_cleaned.len())])
        {
            self.emitted_bytes = 0;
        }
        self.latest_cleaned = cleaned;
        self.drain_ready(false)
    }

    /// Flushes any remaining unspoken text once `ask_step` reports `Progress::Done`.
    pub fn finish(&mut self, final_raw: &str) -> Vec<String> {
        let cleaned = clean_for_speech(final_raw);
        if !cleaned
            .starts_with(&self.latest_cleaned[..self.emitted_bytes.min(self.latest_cleaned.len())])
        {
            self.emitted_bytes = 0;
        }
        self.latest_cleaned = cleaned;
        self.drain_ready(true)
    }

    fn drain_ready(&mut self, flush_all: bool) -> Vec<String> {
        let mut ready = Vec::new();
        loop {
            let remaining = self.latest_cleaned[self.emitted_bytes..].trim_start();
            let leading_ws = self.latest_cleaned[self.emitted_bytes..].len() - remaining.len();
            if remaining.is_empty() {
                self.emitted_bytes = self.latest_cleaned.len();
                break;
            }

            if let Some(split_at) = find_sentence_break(remaining, flush_all) {
                let piece = remaining[..split_at].trim();
                self.emitted_bytes += leading_ws + split_at;
                if !piece.is_empty() {
                    ready.push(piece.to_owned());
                }
            } else if flush_all {
                let piece = remaining.trim();
                self.emitted_bytes = self.latest_cleaned.len();
                if !piece.is_empty() {
                    ready.push(piece.to_owned());
                }
                break;
            } else {
                break;
            }
        }
        ready
    }
}

fn find_sentence_break(s: &str, flush_all: bool) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if matches!(b, b'.' | b'?' | b'!') {
            // Skip past closing quotes/parens right after sentence punctuation.
            let mut end = i + 1;
            while end < bytes.len() && matches!(bytes[end], b'"' | b'\'' | b')' | b']') {
                end += 1;
            }
            let at_boundary = end < bytes.len() && bytes[end].is_ascii_whitespace();
            let at_eof_flush = flush_all && end == bytes.len();
            if (at_boundary || at_eof_flush) && !is_non_breaking_period(s, i) {
                return Some(end);
            }
        }
        i += 1;
    }

    // Long run-on sentence: break softly on a comma/semicolon once past SOFT_CLAUSE_LIMIT.
    if s.len() >= SOFT_CLAUSE_LIMIT {
        for (idx, ch) in s.char_indices() {
            if idx >= SOFT_CLAUSE_LIMIT / 2 && matches!(ch, ',' | ';' | ':') {
                let after = idx + ch.len_utf8();
                if s[after..].starts_with(' ') {
                    return Some(after);
                }
            }
        }
    }

    // Hard fallback on whitespace if a model streams a very long unpunctuated clause.
    if s.len() >= HARD_CHUNK_LIMIT {
        if let Some(ws) = s[..HARD_CHUNK_LIMIT].rfind(' ') {
            if ws > 0 {
                return Some(ws);
            }
        }
    }

    None
}

fn is_non_breaking_period(s: &str, dot_idx: usize) -> bool {
    let bytes = s.as_bytes();
    if bytes[dot_idx] != b'.' {
        return false;
    }
    // Decimal or version number like `9.5` or `v1.0`
    if dot_idx > 0
        && dot_idx + 1 < bytes.len()
        && bytes[dot_idx - 1].is_ascii_digit()
        && bytes[dot_idx + 1].is_ascii_digit()
    {
        return true;
    }
    // Common title / time / month abbreviations (`Dr.`, `p.m.`, `Mar.`).
    let prefix = &s[..=dot_idx];
    let token = prefix
        .rsplit(|c: char| c.is_whitespace() || c == '(' || c == '"')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if NON_BREAKING_PREFIXES.contains(&token.as_str()) {
        return true;
    }
    if MAY_END_SENTENCE.contains(&token.as_str()) {
        let next_char = s[dot_idx + 1..].trim_start().chars().next();
        // Keep mid-sentence (`8 a.m. tomorrow`), break before a new capitalized sentence (`9:30 a.m. Bring`).
        return matches!(next_char, Some(c) if c.is_lowercase());
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_thinking_and_markdown_without_changing_words() {
        let raw = "<think>Check Biscuit's groomer.</think>\n**Biscuit** was last groomed at *Paws & Claws* on Thursday, March 12.\n- Next due: [May 7](homefellow://todo/1)";
        let cleaned = clean_for_speech(raw);
        assert_eq!(
            cleaned,
            "Biscuit was last groomed at Paws & Claws on Thursday, March 12. Next due: May 7"
        );
    }

    #[test]
    fn unclosed_think_block_emits_nothing_until_closed() {
        let mut chunker = SentenceChunker::new();
        assert!(chunker
            .push_cumulative("<think>Let me look up Nora's calendar.")
            .is_empty());
        assert!(chunker
            .push_cumulative("<think>Let me look up Nora's calendar.</think>Nora has soccer")
            .is_empty());
        let first = chunker.push_cumulative(
            "<think>Let me look up Nora's calendar.</think>Nora has soccer on Saturday at 9:30 a.m. Bring shin guards",
        );
        assert_eq!(first, vec!["Nora has soccer on Saturday at 9:30 a.m."]);
        let rest = chunker.finish(
            "<think>Let me look up Nora's calendar.</think>Nora has soccer on Saturday at 9:30 a.m. Bring shin guards!",
        );
        assert_eq!(rest, vec!["Bring shin guards!"]);
    }

    #[test]
    fn preserves_abbreviations_like_dr_patel() {
        let mut chunker = SentenceChunker::new();
        let out =
            chunker.push_cumulative("Dr. Patel's office opens at 8 a.m. tomorrow. Call ahead");
        assert_eq!(out, vec!["Dr. Patel's office opens at 8 a.m. tomorrow."]);
        assert_eq!(
            chunker.finish("Dr. Patel's office opens at 8 a.m. tomorrow. Call ahead."),
            vec!["Call ahead."]
        );
    }
}
