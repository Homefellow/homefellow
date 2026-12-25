//! Homefellow's addition (see HOMEFELLOW.md): what a call has read, kept for the next. Every call made a fresh
//! context and read its whole prompt, though most of it (the system prompt and its tools; within a question, the
//! conversation so far) is what the call before read too. This keeps the context's exact state at two points of a
//! prompt, as llama.cpp's own state data: where the first user message starts (the system prompt and tools, the same
//! for every question of a day) and where the last assistant turn starts (the conversation so far). A call restores
//! the longest state whose tokens begin its prompt and reads only the rest.
//!
//! A whole state, not a trimmed cache: Qwen3.5 is mostly recurrent layers, whose state can't be cut back to an earlier
//! token, so only a state taken at exactly that token will do.

use std::sync::Mutex;

use llama_cpp_2::token::LlamaToken;

/// One kept state: the tokens it has read, and llama.cpp's state data after them.
struct Kept {
    model: ModelKey,
    n_ctx: u32,
    tokens: Vec<LlamaToken>,
    state: Vec<u8>,
    /// A system prompt's state (up to the first `user` turn): kept apart, so conversations never push it out.
    base: bool,
}

/// Which model and context a state belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct ModelKey {
    pub address: usize,
    pub params: u64,
    pub size: u64,
}

/// At most this many system prompts' states (one for each thinking setting, say), and the latest conversation's, each
/// the oldest dropped first. A warm-up or another chat never pushes a system prompt out. A state is about 30 MB for
/// BotPsy (its recurrent layers' state is the same size however long the prompt), so at most about 90 MB.
const MAX_BASE: usize = 2;
const MAX_CONVERSATION: usize = 1;

static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

fn kept() -> std::sync::MutexGuard<'static, Vec<Kept>> {
    KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether keeping is on: `HOMEFELLOW_NO_PREFIX_CACHE` turns it off, for measuring against.
pub(super) fn enabled() -> bool {
    std::env::var_os("HOMEFELLOW_NO_PREFIX_CACHE").is_none()
}

/// The longest kept state for this model and context whose tokens begin `tokens` and leave at least one to read:
/// its length, and a copy of its state.
pub(super) fn best(model: ModelKey, n_ctx: u32, tokens: &[LlamaToken]) -> Option<(usize, Vec<u8>)> {
    let mut list = kept();
    let i = longest_prefix(list.iter().filter(|k| k.model == model && k.n_ctx == n_ctx).map(|k| k.tokens.as_slice()), tokens)?;
    // The same filter, to find which one it was.
    let (pos, _) = list.iter().enumerate().filter(|(_, k)| k.model == model && k.n_ctx == n_ctx).nth(i)?;
    let k = list.remove(pos);
    let found = (k.tokens.len(), k.state.clone());
    // Used: kept as the newest.
    list.push(k);
    Some(found)
}

/// Keeps a state, in place of one with the same tokens; past the limit of its kind, the oldest of that kind goes.
pub(super) fn keep(model: ModelKey, n_ctx: u32, tokens: &[LlamaToken], state: Vec<u8>, base: bool) {
    let mut list = kept();
    list.retain(|k| !(k.model == model && k.n_ctx == n_ctx && k.tokens == tokens));
    list.push(Kept { model, n_ctx, tokens: tokens.to_vec(), state, base });
    for (kind, max) in [(true, MAX_BASE), (false, MAX_CONVERSATION)] {
        while list.iter().filter(|k| k.base == kind).count() > max {
            if let Some(oldest) = list.iter().position(|k| k.base == kind) {
                list.remove(oldest);
            }
        }
    }
}

/// The bytes all kept states take, for the log.
pub(super) fn bytes() -> u64 {
    kept().iter().map(|k| k.state.len() as u64).sum()
}

/// Lets every state go (the model was unloaded).
pub fn clear() {
    kept().clear();
}

/// Of the candidates, the index of the longest that's a proper prefix of `tokens`.
fn longest_prefix<'a>(candidates: impl Iterator<Item = &'a [LlamaToken]>, tokens: &[LlamaToken]) -> Option<usize> {
    candidates
        .enumerate()
        .filter(|(_, c)| !c.is_empty() && c.len() < tokens.len() && tokens.starts_with(c))
        .max_by_key(|(_, c)| c.len())
        .map(|(i, _)| i)
}

/// Where to take states while reading `tokens`, after `start` (already read): where the first `user` turn begins
/// (a system prompt's state: true), and where the last `assistant` turn begins; each a token index, in order, each
/// before the prompt's end.
pub(super) fn breaks(tokens: &[LlamaToken], start: usize, user: &[LlamaToken], assistant: &[LlamaToken]) -> Vec<(usize, bool)> {
    let find = |needle: &[LlamaToken], last: bool| -> Option<usize> {
        if needle.is_empty() || needle.len() > tokens.len() {
            return None;
        }
        let mut found = (0..=tokens.len() - needle.len()).filter(|&i| tokens[i..i + needle.len()] == *needle);
        if last {
            found.last()
        } else {
            found.next()
        }
    };
    let base = find(user, false);
    let mut at: Vec<(usize, bool)> = [base.map(|i| (i, true)), find(assistant, true).map(|i| (i, false))]
        .into_iter()
        .flatten()
        .filter(|&(i, _)| i > start && i < tokens.len())
        .collect();
    at.sort_unstable();
    at.dedup_by_key(|(i, _)| *i);
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(v: &[i32]) -> Vec<LlamaToken> {
        v.iter().map(|&n| LlamaToken(n)).collect()
    }

    #[test]
    fn the_longest_kept_prefix_is_used_and_one_token_is_always_left_to_read() {
        let prompt = t(&[1, 2, 3, 4, 5, 6]);
        let a = t(&[1, 2]);
        let b = t(&[1, 2, 3, 4]);
        let whole = t(&[1, 2, 3, 4, 5, 6]);
        let other = t(&[1, 9]);
        assert_eq!(longest_prefix([a.as_slice(), b.as_slice(), other.as_slice()].into_iter(), &prompt), Some(1));
        assert_eq!(longest_prefix([whole.as_slice()].into_iter(), &prompt), None);
        assert_eq!(longest_prefix([other.as_slice()].into_iter(), &prompt), None);
    }

    #[test]
    fn states_are_taken_where_the_first_user_turn_and_the_last_assistant_turn_begin() {
        // 7 = start of a turn, 8 = "user", 9 = "assistant".
        let prompt = t(&[1, 1, 1, 7, 8, 5, 5, 7, 9, 5, 7, 8, 5, 7, 9]);
        let (user, assistant) = (t(&[7, 8]), t(&[7, 9]));
        assert_eq!(breaks(&prompt, 0, &user, &assistant), vec![(3, true), (13, false)]);
        // Already read past the first: only the second.
        assert_eq!(breaks(&prompt, 5, &user, &assistant), vec![(13, false)]);
        assert!(breaks(&prompt, 13, &user, &assistant).is_empty());
    }

    #[test]
    fn a_state_is_kept_for_its_own_model_and_context_only() {
        clear();
        let m = ModelKey { address: 1, params: 2, size: 3 };
        let other = ModelKey { address: 9, ..m };
        keep(m, 4096, &t(&[1, 2]), vec![42], true);
        assert_eq!(best(m, 4096, &t(&[1, 2, 3])), Some((2, vec![42])));
        assert_eq!(best(m, 8192, &t(&[1, 2, 3])), None);
        assert_eq!(best(other, 4096, &t(&[1, 2, 3])), None);
        // Many conversations later, the system prompt's state is still there.
        for n in 0..5 {
            keep(m, 4096, &t(&[1, 2, 7, n]), vec![], false);
        }
        assert_eq!(best(m, 4096, &t(&[1, 2, 3])), Some((2, vec![42])), "a system prompt stays");
        // The latest conversation matches all four tokens. An evicted conversation
        // still shares the first two tokens of the retained system prompt.
        assert_eq!(best(m, 4096, &t(&[1, 2, 7, 4, 9])), Some((4, vec![])));
        assert_eq!(best(m, 4096, &t(&[1, 2, 7, 0, 9])), Some((2, vec![42])));
        // Two more system prompts: the oldest goes.
        keep(m, 4096, &t(&[8]), vec![], true);
        keep(m, 4096, &t(&[9]), vec![], true);
        assert_eq!(best(m, 4096, &t(&[1, 2, 3])), None);
        clear();
    }
}
