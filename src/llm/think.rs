//! Strip leaked `<think>...</think>` / `<thought>...</thought>` blocks when no-thinking mode is active.
//!
//! Local and cloud reasoning models (Qwen3, DeepSeek-R1, Gemma) sometimes ignore upstream
//! `enable_thinking: false` flags and emit raw `<think>...</think>` blocks inside `content`.
//! For voice assistants, speaking internal chain-of-thought out loud ruins latency and UX.

const OPEN_TAGS: &[(&str, &str)] = &[("<think>", "</think>"), ("<thought>", "</thought>"), ("<|channel>thought", "<channel|>")];
const MAX_OPEN_LEN: usize = 17; // "<|channel>thought".len()

/// Strip all `<think>...</think>` and `<thought>...</thought>` sections from a completed reply.
/// Returns `(cleaned_text, leaked_think_tag)`.
pub fn strip_think_tags(raw: &str) -> (String, bool) {
    let mut filter = ThinkStreamFilter::new();
    let mut out = filter.push(raw);
    out.push_str(&filter.finish());
    (out.trim_start().to_string(), filter.saw_think())
}

/// Stateful UTF-8-safe streaming filter that swallows `<think>...</think>` and `<thought>...</thought>`
/// blocks even when tags are split across SSE delta chunks.
#[derive(Debug, Default)]
pub struct ThinkStreamFilter {
    pending: String,
    active_close: Option<&'static str>,
    saw_think: bool,
    emitted_any: bool,
}

impl ThinkStreamFilter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn saw_think(&self) -> bool {
        self.saw_think
    }

    /// Feed a new SSE delta chunk and return the safe user-facing text ready to stream now.
    pub fn push(&mut self, chunk: &str) -> String {
        if chunk.is_empty() {
            return String::new();
        }
        self.pending.push_str(chunk);
        self.drain(false)
    }

    /// Flush any remaining buffered text at end-of-stream.
    pub fn finish(&mut self) -> String {
        self.drain(true)
    }

    fn drain(&mut self, eof: bool) -> String {
        let mut out = String::new();
        loop {
            if let Some(close_tag) = self.active_close {
                if let Some(idx) = find_ascii_ci(&self.pending, close_tag) {
                    let after = idx + close_tag.len();
                    self.pending.drain(..after);
                    self.active_close = None;
                    continue;
                }
                if eof {
                    // Unclosed <think> block at EOF — drop internal reasoning so TTS never speaks it.
                    self.pending.clear();
                } else {
                    let keep = close_tag.len().saturating_sub(1);
                    if self.pending.len() > keep {
                        let cut = floor_char_boundary(&self.pending, self.pending.len() - keep);
                        self.pending.drain(..cut);
                    }
                }
                break;
            }

            if let Some((idx, open_len, close_tag)) = find_next_open(&self.pending) {
                if idx > 0 {
                    let before = self.pending[..idx].to_string();
                    self.push_visible(&mut out, &before);
                }
                self.pending.drain(..idx + open_len);
                self.active_close = Some(close_tag);
                self.saw_think = true;
                continue;
            }

            if eof {
                let tail = std::mem::take(&mut self.pending);
                self.push_visible(&mut out, &tail);
                break;
            }

            // Hold back a potential partial opening tag prefix (e.g. "<thi" at the end of a chunk).
            let hold = trailing_tag_prefix_len(&self.pending);
            let safe = self.pending.len().saturating_sub(hold);
            if safe > 0 {
                let cut = floor_char_boundary(&self.pending, safe);
                if cut > 0 {
                    let prefix = self.pending[..cut].to_string();
                    self.pending.drain(..cut);
                    self.push_visible(&mut out, &prefix);
                }
            }
            break;
        }
        out
    }

    fn push_visible(&mut self, out: &mut String, piece: &str) {
        if piece.is_empty() {
            return;
        }
        // Trim leading whitespace/newlines left directly after a stripped opening <think>...</think> block.
        let slice = if !self.emitted_any && self.saw_think { piece.trim_start() } else { piece };
        if !slice.is_empty() {
            self.emitted_any = true;
            out.push_str(slice);
        }
    }
}

fn find_next_open(haystack: &str) -> Option<(usize, usize, &'static str)> {
    let mut best: Option<(usize, usize, &'static str)> = None;
    for &(open, close) in OPEN_TAGS {
        if let Some(idx) = find_ascii_ci(haystack, open) {
            if best.is_none_or(|(b_idx, _, _)| idx < b_idx) {
                best = Some((idx, open.len(), close));
            }
        }
    }
    best
}

fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    h.windows(n.len()).position(|win| win.eq_ignore_ascii_case(n))
}

fn trailing_tag_prefix_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    let max_check = bytes.len().min(MAX_OPEN_LEN.saturating_sub(1));
    for len in (1..=max_check).rev() {
        let suffix = &bytes[bytes.len() - len..];
        if suffix[0] != b'<' {
            continue;
        }
        if OPEN_TAGS.iter().any(|(open, _)| open.as_bytes().get(..len).is_some_and(|pre| suffix.eq_ignore_ascii_case(pre))) {
            return len;
        }
    }
    0
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_complete_think_block_and_flags_leak() {
        let (clean, leaked) = strip_think_tags("<think>Let me analyze the room.</think>\nDas Licht ist an.");
        assert!(leaked);
        assert_eq!(clean, "Das Licht ist an.");
    }

    #[test]
    fn passes_clean_text_without_marking_leak() {
        let (clean, leaked) = strip_think_tags("OK, Licht im Wohnzimmer ist an.");
        assert!(!leaked);
        assert_eq!(clean, "OK, Licht im Wohnzimmer ist an.");
    }

    #[test]
    fn streams_across_split_tag_boundaries_and_utf8() {
        let mut filter = ThinkStreamFilter::new();
        let chunks = ["<thi", "nk>Über", "lege kurz</th", "ink>\n\n", "Schön", "en Abend!"];
        let mut streamed = String::new();
        for chunk in chunks {
            streamed.push_str(&filter.push(chunk));
        }
        streamed.push_str(&filter.finish());
        assert!(filter.saw_think());
        assert_eq!(streamed, "Schönen Abend!");
    }

    #[test]
    fn drops_unclosed_think_block_and_handles_thought_tags() {
        let (clean, leaked) = strip_think_tags("<THOUGHT>internal</THOUGHT> Ready.<think>never closed");
        assert!(leaked);
        assert_eq!(clean, "Ready.");
    }

    #[test]
    fn strips_gemma4_channel_thought_blocks_streaming_and_batch() {
        let (clean, leaked) = strip_think_tags("<|channel>thought\nUser asked about weather.\n<channel|>Es sind 18 Grad.");
        assert!(leaked);
        assert_eq!(clean, "Es sind 18 Grad.");

        let mut filter = ThinkStreamFilter::new();
        let chunks = ["<|chan", "nel>thought\ncheck", "ing<chan", "nel|>\n", "Alles klar."];
        let mut streamed = String::new();
        for chunk in chunks {
            streamed.push_str(&filter.push(chunk));
        }
        streamed.push_str(&filter.finish());
        assert!(filter.saw_think());
        assert_eq!(streamed, "Alles klar.");
    }
}
