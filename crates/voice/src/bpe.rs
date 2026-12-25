//! Pure-Rust greedy BPE encoder over `sherpa-onnx` KWS `tokens.txt` so any custom English
//! wake phrase (such as `"Hey Homefellow"`) can be encoded without Python or `sentencepiece`.

use std::collections::BTreeSet;

/// SentencePiece word-boundary marker (`U+2581`).
const SPIECE_UNDERLINE: char = '\u{2581}';

/// Vocabulary loaded from a `sherpa-onnx` KWS `tokens.txt` file (`<piece> <id>` per line).
#[derive(Debug, Clone)]
pub struct BpeVocab {
    pieces: BTreeSet<String>,
    max_piece_chars: usize,
}

impl BpeVocab {
    /// Parses a `tokens.txt` file's contents.
    pub fn from_tokens_txt(contents: &str) -> Self {
        let mut pieces = BTreeSet::new();
        let mut max_piece_chars = 0usize;
        for line in contents.lines() {
            let Some(piece) = line.split_whitespace().next() else {
                continue;
            };
            if piece.starts_with('<') && piece.ends_with('>') {
                continue;
            }
            let n = piece.chars().count();
            if n > max_piece_chars {
                max_piece_chars = n;
            }
            pieces.insert(piece.to_owned());
        }
        Self {
            pieces,
            max_piece_chars,
        }
    }

    /// Encodes an English wake phrase into uppercase BPE pieces from this vocabulary.
    ///
    /// Returns `None` if the phrase is empty or contains a character not representable in the
    /// vocabulary.
    pub fn encode_phrase(&self, phrase: &str) -> Option<Vec<String>> {
        let words: Vec<String> = phrase
            .split_whitespace()
            .map(|w| w.to_ascii_uppercase())
            .filter(|w| !w.is_empty())
            .collect();
        if words.is_empty() {
            return None;
        }

        let mut out = Vec::new();
        for word in words {
            let mut prefixed = String::with_capacity(word.len() + 3);
            prefixed.push(SPIECE_UNDERLINE);
            prefixed.push_str(&word);
            let chars: Vec<char> = prefixed.chars().collect();
            let mut idx = 0usize;
            while idx < chars.len() {
                let limit = (idx + self.max_piece_chars).min(chars.len());
                let mut matched = None;
                for end in (idx + 1..=limit).rev() {
                    let cand: String = chars[idx..end].iter().collect();
                    if self.pieces.contains(&cand) {
                        matched = Some((cand, end));
                        break;
                    }
                }
                match matched {
                    Some((piece, next)) => {
                        out.push(piece);
                        idx = next;
                    }
                    None => return None,
                }
            }
        }
        Some(out)
    }

    /// Formats a `sherpa-onnx` `keywords_buf` line:
    /// `▁HE Y ▁HOME F E LL OW :1.5 #0.25 @HEY_HOMEFELLOW`
    pub fn format_keyword_line(&self, phrase: &str, boost: f32, threshold: f32) -> Option<String> {
        let pieces = self.encode_phrase(phrase)?;
        let label = phrase
            .split_whitespace()
            .map(|w| w.to_ascii_uppercase())
            .collect::<Vec<_>>()
            .join("_");
        Some(format!(
            "{} :{boost:.2} #{threshold:.2} @{label}",
            pieces.join(" ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_hey_homefellow_into_expected_bpe_pieces() {
        let sample = "\
<blk> 0
<sos/eos> 1
<unk> 2
▁HE 40
Y 17
▁HOME 120
F 30
E 10
LL 90
OW 95
";
        let vocab = BpeVocab::from_tokens_txt(sample);
        let pieces = vocab.encode_phrase("Hey Homefellow").unwrap();
        assert_eq!(pieces, vec!["▁HE", "Y", "▁HOME", "F", "E", "LL", "OW"]);

        let line = vocab
            .format_keyword_line("Hey Homefellow", 1.5, 0.25)
            .unwrap();
        assert_eq!(line, "▁HE Y ▁HOME F E LL OW :1.50 #0.25 @HEY_HOMEFELLOW");
    }

    #[test]
    fn rejects_blank_or_unknown_symbols() {
        let vocab = BpeVocab::from_tokens_txt("▁HI 1\n");
        assert!(vocab.encode_phrase("   ").is_none());
        assert!(vocab.encode_phrase("123").is_none());
    }
}
