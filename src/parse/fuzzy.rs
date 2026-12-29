use crate::parse::normalize::fold_latin;
use std::borrow::Cow;
use std::cmp::Ordering;
use strsim::levenshtein;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Profile {
    Target,
    Structural,
    Phrase,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Evidence {
    pub score: f64,
    pub distance: usize,
    pub single_gap: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UniqueMatch<'a> {
    pub key: &'a str,
    pub evidence: Evidence,
}

pub(crate) fn bounded_levenshtein(left: &str, right: &str, max_dist: usize) -> Option<usize> {
    if left == right {
        return Some(0);
    }
    if left.is_ascii() && right.is_ascii() {
        return bounded_levenshtein_slice(left.as_bytes(), right.as_bytes(), max_dist);
    }
    let left_len = left.chars().count();
    let right_len = right.chars().count();
    if left_len.abs_diff(right_len) > max_dist {
        return None;
    }
    if left_len <= 64 && right_len <= 64 && max_dist <= 8 {
        let mut a = ['\0'; 64];
        let mut b = ['\0'; 64];
        for (slot, ch) in a.iter_mut().zip(left.chars()) {
            *slot = ch;
        }
        for (slot, ch) in b.iter_mut().zip(right.chars()) {
            *slot = ch;
        }
        return bounded_levenshtein_slice(&a[..left_len], &b[..right_len], max_dist);
    }
    let dist = levenshtein(left, right);
    (dist <= max_dist).then_some(dist)
}

fn bounded_levenshtein_slice<T: Eq>(mut a: &[T], mut b: &[T], max_dist: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > max_dist {
        return None;
    }
    while let (Some(fa), Some(fb)) = (a.first(), b.first()) {
        if fa != fb {
            break;
        }
        a = &a[1..];
        b = &b[1..];
    }
    while let (Some(la), Some(lb)) = (a.last(), b.last()) {
        if la != lb {
            break;
        }
        a = &a[..a.len() - 1];
        b = &b[..b.len() - 1];
    }
    let m = a.len();
    let n = b.len();
    if m == 0 {
        return (n <= max_dist).then_some(n);
    }
    if n == 0 {
        return (m <= max_dist).then_some(m);
    }
    if max_dist == 0 {
        return None;
    }
    if n > 64 || max_dist > 8 {
        let mut prev: Vec<usize> = (0..=n).collect();
        let mut curr = vec![0usize; n + 1];
        for (i, ai) in a.iter().enumerate() {
            curr[0] = i + 1;
            let mut row_min = curr[0];
            for (j, bj) in b.iter().enumerate() {
                let cost = usize::from(ai != bj);
                let val = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
                curr[j + 1] = val;
                row_min = row_min.min(val);
            }
            if row_min > max_dist {
                return None;
            }
            std::mem::swap(&mut prev, &mut curr);
        }
        let dist = prev[n];
        return (dist <= max_dist).then_some(dist);
    }
    let inf = (max_dist + 1) as u8;
    let mut prev = [inf; 65];
    let mut curr = [inf; 65];
    for (j, slot) in prev.iter_mut().enumerate().take(max_dist.min(n) + 1) {
        *slot = j as u8;
    }
    for i in 1..=m {
        let j_lo = i.saturating_sub(max_dist).max(1);
        let j_hi = (i + max_dist).min(n);
        curr[0] = if i <= max_dist { i as u8 } else { inf };
        if j_lo > 1 {
            curr[j_lo - 1] = inf;
        }
        let mut row_min = curr[0];
        let ai = &a[i - 1];
        for j in j_lo..=j_hi {
            let cost = u8::from(ai != &b[j - 1]);
            let val = prev[j].saturating_add(1).min(curr[j - 1].saturating_add(1)).min(prev[j - 1].saturating_add(cost)).min(inf);
            curr[j] = val;
            row_min = row_min.min(val);
        }
        if j_hi < n {
            curr[j_hi + 1] = inf;
        }
        if row_min > max_dist as u8 {
            return None;
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    let dist = usize::from(prev[n]);
    (dist <= max_dist).then_some(dist)
}

pub(crate) fn evidence(observed: &str, candidate: &str, profile: Profile) -> Option<Evidence> {
    let observed = normalize(observed, profile);
    let candidate = normalize(candidate, profile);
    if observed.is_empty() || candidate.is_empty() {
        return None;
    }
    if observed == candidate {
        return Some(Evidence { score: 1.0, distance: 0, single_gap: false });
    }
    let observed_len = if observed.is_ascii() { observed.len() } else { observed.chars().count() };
    let candidate_len = if candidate.is_ascii() { candidate.len() } else { candidate.chars().count() };
    if observed_len < profile.min_observed_len() || candidate_len < profile.min_candidate_len() {
        return None;
    }

    let longest = observed_len.max(candidate_len);
    if longest == 0 {
        return None;
    }
    let max_edits = profile.max_edits(longest);
    let allow_gap = profile == Profile::Target && candidate_len >= 8 && candidate_len > observed_len && candidate_len - observed_len <= 3;
    let bound = if allow_gap { max_edits.max(3) } else { max_edits };
    if observed_len.abs_diff(candidate_len) > bound {
        return None;
    }

    let distance = bounded_levenshtein(&observed, &candidate, bound)?;
    let similarity = 1.0 - distance as f64 / longest as f64;
    if distance <= max_edits && similarity >= profile.min_similarity() {
        return Some(Evidence { score: similarity, distance, single_gap: false });
    }

    if allow_gap && single_gap_deletion(&observed, &candidate, distance) {
        let coverage = observed_len as f64 / candidate_len as f64;
        return Some(Evidence { score: 0.84 + coverage * 0.1, distance, single_gap: true });
    }
    None
}

pub(crate) fn select_unique<'a>(
    observed: &str,
    candidates: impl IntoIterator<Item = (&'a str, &'a str)>,
    profile: Profile,
) -> Option<UniqueMatch<'a>> {
    let mut ranked: Vec<UniqueMatch<'a>> = Vec::new();
    for (key, label) in candidates {
        let Some(hit) = evidence(observed, label, profile) else {
            continue;
        };
        if let Some(existing) = ranked.iter_mut().find(|entry| entry.key == key) {
            if evidence_cmp(hit, existing.evidence) == Ordering::Greater {
                existing.evidence = hit;
            }
        } else {
            ranked.push(UniqueMatch { key, evidence: hit });
        }
    }
    ranked.sort_by(|left, right| evidence_cmp(right.evidence, left.evidence));
    let best = *ranked.first()?;
    let Some(second) = ranked.get(1) else {
        return Some(best);
    };
    let clear_score = best.evidence.score - second.evidence.score >= profile.min_margin();
    let clear_distance = best.evidence.distance < second.evidence.distance;
    (clear_score && clear_distance).then_some(best)
}

fn evidence_cmp(left: Evidence, right: Evidence) -> Ordering {
    left.score
        .partial_cmp(&right.score)
        .unwrap_or(Ordering::Equal)
        .then_with(|| right.distance.cmp(&left.distance))
        .then_with(|| right.single_gap.cmp(&left.single_gap))
}

fn normalize(value: &str, profile: Profile) -> Cow<'_, str> {
    if profile != Profile::Phrase && value.is_ascii() {
        if value.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit()) {
            return Cow::Borrowed(value);
        }
        let mut out = String::with_capacity(value.len());
        for byte in value.bytes() {
            if byte.is_ascii_alphanumeric() {
                out.push(char::from(byte.to_ascii_lowercase()));
            }
        }
        return Cow::Owned(out);
    }
    let folded = fold_latin(value);
    if profile == Profile::Phrase {
        Cow::Owned(folded.split(|c: char| !c.is_alphanumeric()).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" "))
    } else if folded.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit()) {
        Cow::Owned(folded)
    } else {
        Cow::Owned(folded.chars().filter(|c| c.is_alphanumeric()).collect())
    }
}

fn single_gap_deletion(observed: &str, candidate: &str, distance: usize) -> bool {
    let observed: Vec<char> = observed.chars().collect();
    let candidate: Vec<char> = candidate.chars().collect();
    if candidate.len() < 8 || observed.len() < 5 || candidate.len() <= observed.len() {
        return false;
    }
    let removed = candidate.len() - observed.len();
    if !(2..=3).contains(&removed) || distance != removed {
        return false;
    }
    let coverage = observed.len() as f64 / candidate.len() as f64;
    if coverage < 0.65 {
        return false;
    }

    let prefix = observed.iter().zip(&candidate).take_while(|(left, right)| left == right).count();
    if prefix == observed.len() {
        return coverage >= 0.7;
    }
    let suffix =
        observed.iter().rev().zip(candidate.iter().rev()).take_while(|(left, right)| left == right).count().min(observed.len() - prefix);
    (prefix >= 2 && suffix >= 2 && prefix + suffix == observed.len()) || (suffix == observed.len() && coverage >= 0.7)
}

impl Profile {
    fn min_observed_len(self) -> usize {
        match self {
            Self::Target => 5,
            Self::Structural => 6,
            Self::Phrase => 8,
        }
    }

    fn min_candidate_len(self) -> usize {
        match self {
            Self::Target | Self::Structural => 6,
            Self::Phrase => 8,
        }
    }

    fn max_edits(self, longest: usize) -> usize {
        match self {
            Self::Target => match longest {
                0..=7 => 1,
                8..=11 => 2,
                _ => 3,
            },
            Self::Structural => usize::from(longest >= 6) + usize::from(longest >= 10),
            Self::Phrase => (longest / 10).clamp(1, 3),
        }
    }

    fn min_similarity(self) -> f64 {
        match self {
            Self::Target => 0.8,
            Self::Structural => 0.82,
            Self::Phrase => 0.9,
        }
    }

    fn min_margin(self) -> f64 {
        match self {
            Self::Target => 0.06,
            Self::Structural => 0.08,
            Self::Phrase => 0.04,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_accepts_typo_and_swallowed_gap() {
        let typo = evidence("wohnzimer", "wohnzimmer", Profile::Target).expect("one missing letter");
        assert_eq!(typo.distance, 1);
        assert!(!typo.single_gap);

        let swallowed = evidence("wohnzim", "wohnzimmer", Profile::Target).expect("truncated syllable");
        assert_eq!(swallowed.distance, 3);
        assert!(swallowed.single_gap);
    }

    #[test]
    fn target_rejects_short_and_unrelated_tokens() {
        assert!(evidence("bad", "badezimmer", Profile::Target).is_none());
        assert!(evidence("arbeitsraum", "schlafzimmer", Profile::Target).is_none());
    }

    #[test]
    fn unique_match_rejects_equal_competitors() {
        let candidates = [("a", "foobar"), ("b", "foobat")];
        assert!(select_unique("foobaz", candidates, Profile::Structural).is_none());
    }

    #[test]
    fn unique_match_groups_aliases_by_key() {
        let candidates = [("living", "wohnzimmer"), ("living", "wohnraum"), ("dining", "esszimmer")];
        let hit = select_unique("wohnzimer", candidates, Profile::Target).expect("unique area");
        assert_eq!(hit.key, "living");
    }

    #[test]
    fn phrase_requires_high_similarity() {
        assert!(evidence("starte den filmabend", "starte den filmabent", Profile::Phrase).is_some());
        assert!(evidence("starte musik", "schalte heizung", Profile::Phrase).is_none());
    }

    #[test]
    fn bounded_levenshtein_matches_strsim() {
        let pairs = [
            ("", ""),
            ("a", ""),
            ("abc", "abc"),
            ("wohnzimer", "wohnzimmer"),
            ("wohnzim", "wohnzimmer"),
            ("arbeitsraum", "schlafzimmer"),
            ("kueche", "küche"),
            ("客厅灯", "客厅灯光"),
            ("abcdef", "azcdeg"),
            ("abcdef", "bcdefg"),
            ("abcdef", "uvwxyz"),
            ("kitten", "sitting"),
            ("saturday", "sunday"),
        ];
        for (a, b) in pairs {
            let exact = levenshtein(a, b);
            for max_dist in 0..=4 {
                let got = bounded_levenshtein(a, b, max_dist);
                let want = (exact <= max_dist).then_some(exact);
                assert_eq!(got, want, "({a:?}, {b:?}, max={max_dist})");
            }
        }
    }
}
