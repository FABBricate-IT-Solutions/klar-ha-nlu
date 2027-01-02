//! Self-contained GGUF-embedded GPT-2 / Qwen2 / Qwen3 / SmolLM2 byte-level BPE tokenizer
//! and ChatML prompt formatter (with zero-overhead Qwen3 no-thinking prefill support).

use super::gguf::GgufFile;
use crate::llm::types::ChatMessage;
use std::collections::HashMap;

pub struct GgufTokenizer {
    vocab: Vec<String>,
    token_to_id: HashMap<String, u32>,
    merges: HashMap<(String, String), usize>,
    special_tokens: Vec<(String, u32)>,
    byte_to_char: [char; 256],
    char_to_byte: HashMap<char, u8>,
    pub bos_id: Option<u32>,
    pub eos_id: u32,
    pub stop_ids: Vec<u32>,
    pub is_qwen3: bool,
    pub has_think_tokens: bool,
}

impl GgufTokenizer {
    pub fn from_gguf(gguf: &GgufFile) -> Result<Self, String> {
        let vocab = gguf
            .metadata
            .get("tokenizer.ggml.tokens")
            .and_then(|v| v.as_string_array())
            .ok_or_else(|| "GGUF missing tokenizer.ggml.tokens".to_string())?
            .to_vec();
        let token_types = gguf.metadata.get("tokenizer.ggml.token_type").and_then(|v| v.as_i32_array()).unwrap_or(&[]).to_vec();
        let merges = gguf.metadata.get("tokenizer.ggml.merges").and_then(|v| v.as_string_array()).unwrap_or(&[]).to_vec();
        let eos_id = gguf.meta_usize("tokenizer.ggml.eos_token_id");
        let arch = gguf.meta_str("general.architecture").unwrap_or("");
        let is_qwen3 = arch.eq_ignore_ascii_case("qwen3");
        let mut tok = Self::from_parts(vocab, token_types, merges, eos_id, is_qwen3);
        tok.bos_id = gguf.meta_usize("tokenizer.ggml.bos_token_id").map(|v| v as u32);
        Ok(tok)
    }

    pub fn from_parts(vocab: Vec<String>, token_types: Vec<i32>, raw_merges: Vec<String>, eos_hint: Option<usize>, is_qwen3: bool) -> Self {
        let mut token_to_id = HashMap::with_capacity(vocab.len());
        let mut special_tokens = Vec::new();
        for (i, tok) in vocab.iter().enumerate() {
            let id = i as u32;
            token_to_id.insert(tok.clone(), id);
            let is_ctrl = token_types.get(i).copied() == Some(3)
                || (tok.starts_with("<|") && tok.ends_with("|>"))
                || matches!(tok.as_str(), "<think>" | "</think>" | "<s>" | "</s>");
            if is_ctrl && !tok.is_empty() {
                special_tokens.push((tok.clone(), id));
            }
        }
        // Longest-first so `<|im_start|>` matches before any shorter prefix.
        special_tokens.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

        let mut merges = HashMap::with_capacity(raw_merges.len());
        for (rank, line) in raw_merges.iter().enumerate() {
            if let Some((a, b)) = line.split_once(' ') {
                merges.insert((a.to_string(), b.to_string()), rank);
            }
        }

        let (byte_to_char, char_to_byte) = gpt2_byte_maps();
        let eos_id = eos_hint
            .map(|v| v as u32)
            .or_else(|| token_to_id.get("<|im_end|>").copied())
            .or_else(|| token_to_id.get("<|endoftext|>").copied())
            .unwrap_or(0);

        let mut stop_ids = vec![eos_id];
        for name in ["<|im_end|>", "<|endoftext|>", "<|eot_id|>", "</s>"] {
            if let Some(&id) = token_to_id.get(name) {
                if !stop_ids.contains(&id) {
                    stop_ids.push(id);
                }
            }
        }
        let has_think_tokens = token_to_id.contains_key("<think>") && token_to_id.contains_key("</think>");

        Self {
            vocab,
            token_to_id,
            merges,
            special_tokens,
            byte_to_char,
            char_to_byte,
            bos_id: None,
            eos_id,
            stop_ids,
            is_qwen3,
            has_think_tokens,
        }
    }

    pub fn format_chatml(&self, messages: &[ChatMessage], enable_thinking: bool) -> String {
        let mut out = String::with_capacity(512);
        for msg in messages {
            out.push_str("<|im_start|>");
            out.push_str(&msg.role);
            out.push('\n');
            out.push_str(&msg.content);
            out.push_str("<|im_end|>\n");
        }
        out.push_str("<|im_start|>assistant\n");
        if (self.is_qwen3 || self.has_think_tokens) && !enable_thinking {
            // Standard Qwen3 zero-thinking prefill: skips reasoning block completely.
            out.push_str("<think>\n\n</think>\n\n");
        }
        out
    }

    pub fn encode(&self, text: &str) -> Vec<u32> {
        let mut ids = Vec::with_capacity(text.len() / 3 + 8);
        let mut rest = text;
        while !rest.is_empty() {
            if let Some((tok_len, tok_id)) = self.match_special_prefix(rest) {
                ids.push(tok_id);
                rest = &rest[tok_len..];
                continue;
            }
            let next_special = self.find_next_special(rest).unwrap_or(rest.len());
            let plain = &rest[..next_special];
            for piece in split_bpe_pieces(plain) {
                self.encode_piece(piece, &mut ids);
            }
            rest = &rest[next_special..];
        }
        ids
    }

    fn match_special_prefix(&self, text: &str) -> Option<(usize, u32)> {
        if !text.starts_with('<') {
            return None;
        }
        for (tok, id) in &self.special_tokens {
            if text.starts_with(tok.as_str()) {
                return Some((tok.len(), *id));
            }
        }
        None
    }

    fn find_next_special(&self, text: &str) -> Option<usize> {
        let mut search_from = 0;
        while let Some(rel) = text[search_from..].find('<') {
            let idx = search_from + rel;
            if self.match_special_prefix(&text[idx..]).is_some() {
                return Some(idx);
            }
            search_from = idx + 1;
        }
        None
    }

    fn encode_piece(&self, piece: &str, out: &mut Vec<u32>) {
        if piece.is_empty() {
            return;
        }
        let encoded: String = piece.bytes().map(|b| self.byte_to_char[b as usize]).collect();
        if let Some(&id) = self.token_to_id.get(&encoded) {
            out.push(id);
            return;
        }
        let mut symbols: Vec<String> = encoded.chars().map(|c| c.to_string()).collect();
        while symbols.len() >= 2 {
            let mut best_rank = usize::MAX;
            let mut best_idx = None;
            for i in 0..symbols.len() - 1 {
                if let Some(&rank) = self.merges.get(&(symbols[i].clone(), symbols[i + 1].clone())) {
                    if rank < best_rank {
                        best_rank = rank;
                        best_idx = Some(i);
                    }
                }
            }
            let Some(idx) = best_idx else { break };
            let merged = format!("{}{}", symbols[idx], symbols[idx + 1]);
            symbols[idx] = merged;
            symbols.remove(idx + 1);
        }
        for sym in symbols {
            if let Some(&id) = self.token_to_id.get(&sym) {
                out.push(id);
            }
        }
    }

    /// Decode a single generated token ID into raw UTF-8 bytes (handles multi-byte UTF-8 across tokens).
    pub fn decode_token_bytes(&self, id: u32) -> Vec<u8> {
        let Some(tok) = self.vocab.get(id as usize) else {
            return Vec::new();
        };
        if self.special_tokens.iter().any(|(_, sid)| *sid == id) {
            return Vec::new();
        }
        let mut bytes = Vec::with_capacity(tok.len());
        for ch in tok.chars() {
            if let Some(&b) = self.char_to_byte.get(&ch) {
                bytes.push(b);
            } else {
                let mut buf = [0u8; 4];
                bytes.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            }
        }
        bytes
    }

    pub fn is_stop(&self, id: u32) -> bool {
        self.stop_ids.contains(&id)
    }
}

/// GPT-2 / Qwen2 / SmolLM2 standard byte-to-unicode reversible mapping.
fn gpt2_byte_maps() -> ([char; 256], HashMap<char, u8>) {
    let mut bs: Vec<u8> = Vec::with_capacity(256);
    for b in b'!'..=b'~' {
        bs.push(b);
    }
    for b in 0xA1u8..=0xACu8 {
        bs.push(b);
    }
    for b in 0xAEu8..=0xFFu8 {
        bs.push(b);
    }
    let mut cs: Vec<u32> = bs.iter().map(|&b| u32::from(b)).collect();
    let mut n = 0u32;
    for b in 0u8..=255u8 {
        if !bs.contains(&b) {
            bs.push(b);
            cs.push(256 + n);
            n += 1;
        }
    }
    let mut b2c = ['\0'; 256];
    let mut c2b = HashMap::with_capacity(256);
    for (b, c) in bs.into_iter().zip(cs) {
        let ch = char::from_u32(c).unwrap_or('?');
        b2c[b as usize] = ch;
        c2b.insert(ch, b);
    }
    (b2c, c2b)
}

/// Lightweight GPT-2/Qwen2 pre-tokenizer splitting words, numbers, punctuation, and newlines
/// without needing a regex crate.
fn split_bpe_pieces(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let ch = text[i..].chars().next().unwrap_or(' ');
        if ch == '\n' || ch == '\r' {
            i += ch.len_utf8();
            while i < bytes.len() {
                let c = text[i..].chars().next().unwrap_or('a');
                if c == '\n' || c == '\r' {
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            pieces.push(&text[start..i]);
            continue;
        }
        if ch.is_ascii_digit() {
            // Qwen2 splits single digits; standard BPE merges pairs if present.
            i += 1;
            pieces.push(&text[start..i]);
            continue;
        }
        if ch == ' ' {
            let after_space = i + 1;
            if after_space < bytes.len() {
                let next = text[after_space..].chars().next().unwrap_or(' ');
                if next.is_alphabetic() {
                    i = after_space;
                    while i < bytes.len() {
                        let c = text[i..].chars().next().unwrap_or(' ');
                        if c.is_alphabetic() {
                            i += c.len_utf8();
                        } else {
                            break;
                        }
                    }
                    pieces.push(&text[start..i]);
                    continue;
                }
                if !next.is_whitespace() && !next.is_ascii_digit() {
                    i = after_space + next.len_utf8();
                    pieces.push(&text[start..i]);
                    continue;
                }
            }
            i += 1;
            pieces.push(&text[start..i]);
            continue;
        }
        if ch.is_alphabetic() {
            while i < bytes.len() {
                let c = text[i..].chars().next().unwrap_or(' ');
                if c.is_alphabetic() {
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            pieces.push(&text[start..i]);
            continue;
        }
        i += ch.len_utf8();
        pieces.push(&text[start..i]);
    }
    pieces
}
