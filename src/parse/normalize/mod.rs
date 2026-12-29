//! Text normalizer: NFKC → lower → script fold → tokenize.

mod fillers;
mod fold;
mod token;

pub use fillers::{compact, inflected_eq, join_tokens, strip_fillers, strip_fillers_for_areas};
pub use fold::{fold_label, fold_latin, fold_marks, fold_umlaut, umlaut_eq};
pub use token::{tokenize, tokenize_with};

pub(crate) use fillers::{article_one, compact_cow, inflected_eq_with, is_time_unit, strip_fillers_for_home};
use token::tokenize_surfaces;
pub(crate) use token::{is_script_unit, is_word_char};

use crate::lang::{catalog, VerbKind};
use crate::types::HomeGraph;

/// Surfaces the CJK/Thai segmenter may join, from every pack set plus home names (L-13).
pub fn home_script_surfaces(home: &HomeGraph) -> Vec<String> {
    let mut out = Vec::new();
    for area in &home.areas {
        out.push(fold_latin(&area.name));
        out.extend(area.aliases.iter().map(|alias| fold_latin(alias)));
    }
    for floor in &home.floors {
        out.push(fold_latin(&floor.name));
        out.extend(floor.aliases.iter().map(|alias| fold_latin(alias)));
    }
    for entity in &home.entities {
        out.push(fold_latin(&entity.name));
        out.extend(entity.aliases.iter().map(|alias| fold_latin(alias)));
    }
    out.sort();
    out.dedup();
    out
}

/// Tokenize with the active packs and this home's names in the segmenter dictionary.
pub fn tokenize_home(text: &str, home: &HomeGraph) -> Vec<String> {
    join_compounds(tokenize_surfaces(text, || home_script_surfaces(home)))
}

/// "lave-vaisselle" and "sèche-linge" arrive as two tokens, and "lave" alone is another
/// machine. Packs list such a device as one word, so the pair becomes that word again. The
/// same goes for a colour of two words ("blanc chaud").
fn join_compounds(tokens: Vec<String>) -> Vec<String> {
    let cat = &catalog();
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    for token in tokens {
        if let Some(last) = out.last_mut() {
            let joined = format!("{last}{token}");
            let fixture = last.len() > 2 && token.len() > 2 && !cat.fixture_alias(&joined).is_empty();
            // Vietnamese "màu đỏ" → "maudo", "tạm dừng" → "tamdung", "phần trăm" → "phantram"; Urdu "آن کرو" → "انکرو".
            let color = last.len() > 2 && token.len() >= 2 && cat.color(&joined).is_some();
            let verb = last.len() >= 2
                && token.len() >= 2
                && matches!(cat.verb(&joined), Some(VerbKind::Pause | VerbKind::Percent | VerbKind::On));
            if fixture || color || verb {
                *last = joined;
                continue;
            }
        }
        out.push(token);
    }
    out
}
