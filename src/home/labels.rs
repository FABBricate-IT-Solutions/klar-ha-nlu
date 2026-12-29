use crate::parse::normalize::{compact, fold_label, fold_marks, fold_umlaut, is_script_unit, is_word_char};
use crate::types::{HomeGraph, IndexedArea, IndexedFloor, LabelIndex, StoredLabel};

pub fn rebuild_label_index(home: &mut HomeGraph) {
    let mut index = LabelIndex {
        area_count: home.areas.len(),
        area_alias_count: home.areas.iter().map(|a| a.aliases.len()).sum(),
        floor_count: home.floors.len(),
        floor_alias_count: home.floors.iter().map(|f| f.aliases.len()).sum(),
        entity_count: home.entities.len(),
        entity_alias_count: home.entities.iter().map(|e| e.aliases.len()).sum(),
        ..LabelIndex::default()
    };
    for area in &home.areas {
        push_tokens(&mut index, &area.area_id);
        push_tokens(&mut index, &area.name);
        push_multiword(&mut index.multiword_labels, &area.name);
        push_multiword(&mut index.multiword_labels, &area.area_id);

        let id_compact = compact(&area.area_id);
        let name_folded = fold_label(&area.name);
        let name_compact = compact(&area.name);
        index.area_home_names.insert(name_compact.clone());
        index.area_home_names.insert(id_compact.clone());
        index.area_compact_set.insert(id_compact.clone());
        index.area_compact_set.insert(name_compact.clone());

        let mut folded_labels = vec![name_folded, area.area_id.clone()];
        let mut compact_labels = vec![name_compact.clone(), id_compact.clone()];
        let mut fuzzy_labels = Vec::new();
        if name_compact.len() >= 6 {
            fuzzy_labels.push(name_compact.clone());
        }
        if id_compact.len() >= 6 {
            fuzzy_labels.push(id_compact.clone());
        }

        index.area_prefixes.push((id_compact.clone(), area.area_id.clone()));
        if name_compact.len() >= 4 {
            index.area_prefixes.push((name_compact, area.area_id.clone()));
        }
        let slug = compact(&fold_marks(&area.name));
        if slug.len() >= 4 && slug != id_compact {
            index.area_prefixes.push((slug, area.area_id.clone()));
        }

        push_area_multiword(&mut index, &area.name, &id_compact);
        for alias in &area.aliases {
            push_tokens(&mut index, alias);
            push_multiword(&mut index.multiword_labels, alias);
            let folded = fold_label(alias);
            let comp = compact(alias);
            folded_labels.push(folded);
            index.area_compact_set.insert(comp.clone());
            if comp.len() >= 6 {
                fuzzy_labels.push(comp.clone());
                index.area_prefixes.push((comp.clone(), area.area_id.clone()));
            }
            compact_labels.push(comp);
            push_area_multiword(&mut index, alias, &id_compact);
        }
        index.areas.push(IndexedArea { area_id: area.area_id.clone(), folded_labels, compact_labels, fuzzy_labels });
    }
    index.area_prefixes.sort_by_key(|(prefix, _)| std::cmp::Reverse(prefix.len()));
    index.area_prefixes.dedup_by(|a, b| a.0 == b.0);
    index.area_multiword.sort_by_key(|(words, _)| std::cmp::Reverse(words.len()));

    for floor in &home.floors {
        push_tokens(&mut index, &floor.floor_id);
        push_tokens(&mut index, &floor.name);
        let mut folded_labels = vec![fold_label(&floor.name), floor.floor_id.clone()];
        let mut compact_labels = vec![compact(&floor.name), compact(&floor.floor_id)];
        for alias in &floor.aliases {
            push_tokens(&mut index, alias);
            folded_labels.push(fold_label(alias));
            compact_labels.push(compact(alias));
        }
        index.floors.push(IndexedFloor { floor_id: floor.floor_id.clone(), folded_labels, compact_labels });
    }

    for (entity_index, entity) in home.entities.iter().enumerate() {
        let mut labels = Vec::new();
        index.entity_home_names.entry(compact(&entity.name)).or_default().push(entity.entity_id.clone());
        push_label(&mut index, &mut labels, &entity.name, false, entity_index);
        push_multiword(&mut index.multiword_labels, &entity.name);
        let id_tail = entity.entity_id.rsplit('.').next().unwrap_or(&entity.entity_id);
        push_multiword(&mut index.multiword_labels, id_tail);

        let name_folded_umlaut = fold_umlaut(&entity.name);
        for part in name_folded_umlaut.split([' ', '_']) {
            if part.len() > 3 {
                push_posting(&mut index.mention_by_token, part, entity_index);
            }
        }
        for alias in &entity.aliases {
            push_label(&mut index, &mut labels, alias, false, entity_index);
            push_multiword(&mut index.multiword_labels, alias);
            if alias.len() > 3 {
                push_posting(&mut index.mention_by_token, alias, entity_index);
            }
        }
        for tag in &entity.tags {
            push_label(&mut index, &mut labels, tag, true, entity_index);
        }
        index.entities.insert(entity.entity_id.clone(), labels);
    }
    home.label_index = Some(index);
}

fn push_label(index: &mut LabelIndex, labels: &mut Vec<StoredLabel>, raw: &str, tag: bool, entity_index: usize) {
    let folded = fold_label(raw);
    let comp = compact(raw);
    push_parts(index, &folded, Some(entity_index));
    if !tag {
        push_span_parts(&mut index.span_by_token, &folded, &comp, entity_index);
    }
    labels.push(StoredLabel { raw: raw.to_string(), folded, compact: comp, tag });
}

fn push_span_parts(map: &mut std::collections::HashMap<String, Vec<usize>>, folded: &str, comp: &str, entity_index: usize) {
    for part in folded.split([' ', '_', '-']).filter(|part| !part.is_empty()) {
        push_posting(map, part, entity_index);
        if let Some(collapsed) = collapse_umlaut_digraphs(part) {
            push_posting(map, &collapsed, entity_index);
        }
    }
    if !comp.is_empty() {
        push_posting(map, comp, entity_index);
        if let Some(collapsed) = collapse_umlaut_digraphs(comp) {
            push_posting(map, &collapsed, entity_index);
        }
    }
}

fn push_multiword(out: &mut Vec<Vec<String>>, name: &str) {
    if name.chars().filter(|c| !c.is_alphanumeric()).take(2).count() < 2 {
        return;
    }
    let parts: Vec<String> =
        fold_umlaut(name).split(|c: char| !c.is_alphanumeric()).filter(|part| !part.is_empty()).map(str::to_string).collect();
    if parts.len() >= 3 {
        out.push(parts);
    }
}

fn push_area_multiword(index: &mut LabelIndex, raw: &str, area_compact_id: &str) {
    if raw.chars().any(is_script_unit) {
        index.has_script_area = true;
        return;
    }
    let folded = fold_umlaut(raw);
    let words: Vec<String> = folded
        .split(|c: char| !is_word_char(c))
        .map(|part| part.trim_matches('\''))
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    if words.len() > 1 {
        index.area_multiword.push((words, area_compact_id.to_string()));
    }
}

fn push_tokens(index: &mut LabelIndex, raw: &str) {
    push_parts(index, &fold_label(raw), None);
}

fn push_parts(index: &mut LabelIndex, folded: &str, entity_index: Option<usize>) {
    // Split hyphens too — speech tokenizes "Ofen-Timer" as ofen + timer (R-09).
    for part in folded.split([' ', '_', '-']).filter(|part| !part.is_empty()) {
        remember_token(index, part, entity_index);
        // Index the HA-slug form too so "kuche" finds "kueche" (R-09).
        if let Some(collapsed) = collapse_umlaut_digraphs(part) {
            remember_token(index, &collapsed, entity_index);
        }
    }
}

fn remember_token(index: &mut LabelIndex, part: &str, entity_index: Option<usize>) {
    index.tokens.insert(part.to_string());
    let Some(entity_index) = entity_index else {
        return;
    };
    push_posting(&mut index.by_token, part, entity_index);
}

fn push_posting(map: &mut std::collections::HashMap<String, Vec<usize>>, key: &str, entity_index: usize) {
    let rows = map.entry(key.to_string()).or_default();
    if rows.last().copied() != Some(entity_index) {
        rows.push(entity_index);
    }
}

pub(crate) fn collapse_umlaut_digraphs(part: &str) -> Option<String> {
    if !part.contains('e') {
        return None;
    }
    let chars: Vec<char> = part.chars().collect();
    let mut out = String::with_capacity(chars.len());
    let mut changed = false;
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], 'a' | 'o' | 'u') && chars.get(i + 1) == Some(&'e') {
            out.push(chars[i]);
            i += 2;
            changed = true;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    changed.then_some(out)
}
