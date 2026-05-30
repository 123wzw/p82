use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use roaring::RoaringBitmap;
use serde::{Deserialize, Serialize};

use common::{LabelMatcher, LabelSet, SeriesId};

#[derive(Debug)]
pub struct InvertedIndex {
    label_index: Arc<parking_lot::RwLock<LabelIndex>>,
    series_labels: Arc<parking_lot::RwLock<HashMap<SeriesId, LabelSet>>>,
    next_series_id: Arc<AtomicU64>,
}

#[derive(Debug, Default)]
struct LabelIndex {
    forward: HashMap<(String, String), RoaringBitmap>,
    reverse: HashMap<SeriesId, Vec<(String, String)>>,
}

impl InvertedIndex {
    pub fn new() -> Self {
        Self {
            label_index: Arc::new(parking_lot::RwLock::new(LabelIndex::default())),
            series_labels: Arc::new(parking_lot::RwLock::new(HashMap::new())),
            next_series_id: Arc::new(AtomicU64::new(1)),
        }
    }

    pub fn add_series(&self, labels: &LabelSet) -> SeriesId {
        let id = self.next_series_id.fetch_add(1, Ordering::SeqCst);

        let mut index = self.label_index.write();
        let mut series_map = self.series_labels.write();

        for label in &labels.0 {
            let key = (label.name.clone(), label.value.clone());
            index
                .forward
                .entry(key)
                .or_default()
                .insert(id as u32);

            index
                .reverse
                .entry(id)
                .or_default()
                .push((label.name.clone(), label.value.clone()));
        }

        series_map.insert(id, labels.clone());

        id
    }

    pub fn remove_series(&self, series_id: SeriesId) {
        let mut index = self.label_index.write();
        let mut series_map = self.series_labels.write();

        if let Some(labels) = index.reverse.remove(&series_id) {
            for (name, value) in labels {
                let key = (name.clone(), value.clone());
                if let Some(bitmap) = index.forward.get_mut(&key) {
                    bitmap.remove(series_id as u32);
                    if bitmap.is_empty() {
                        index.forward.remove(&key);
                    }
                }
            }
        }

        series_map.remove(&series_id);
    }

    pub fn get_series_labels(&self, series_id: SeriesId) -> Option<LabelSet> {
        self.series_labels.read().get(&series_id).cloned()
    }

    pub fn series_count(&self) -> usize {
        self.series_labels.read().len()
    }

    pub fn label_names(&self) -> Vec<String> {
        let index = self.label_index.read();
        let mut names: Vec<String> = index
            .forward
            .keys()
            .map(|(name, _)| name.clone())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    pub fn label_values(&self, label_name: &str) -> Vec<String> {
        let index = self.label_index.read();
        let mut values: Vec<String> = index
            .forward
            .keys()
            .filter(|(name, _)| name == label_name)
            .map(|(_, value)| value.clone())
            .collect();
        values.sort();
        values.dedup();
        values
    }

    pub fn series_ids_for_label(&self, label_name: &str, label_value: &str) -> Vec<SeriesId> {
        let index = self.label_index.read();
        index
            .forward
            .get(&(label_name.to_string(), label_value.to_string()))
            .map(|bitmap| bitmap.iter().map(|id| id as SeriesId).collect())
            .unwrap_or_default()
    }

    pub fn match_series(&self, matchers: &[LabelMatcher]) -> Vec<SeriesId> {
        let index = self.label_index.read();
        let mut result: Option<RoaringBitmap> = None;

        for matcher in matchers {
            let matching = self.match_single_matcher(matcher, &index);
            result = match result {
                Some(mut current) => {
                    current &= &matching;
                    Some(current)
                }
                None => Some(matching),
            };
        }

        result
            .map(|bitmap| bitmap.iter().map(|id| id as SeriesId).collect())
            .unwrap_or_else(|| {
                index
                    .reverse
                    .keys()
                    .copied()
                    .collect()
            })
    }

    fn match_single_matcher(
        &self,
        matcher: &LabelMatcher,
        index: &LabelIndex,
    ) -> RoaringBitmap {
        match matcher {
            LabelMatcher::Equal(name, value) => {
                index
                    .forward
                    .get(&(name.clone(), value.clone()))
                    .cloned()
                    .unwrap_or_default()
            }
            LabelMatcher::NotEqual(name, value) => {
                let all: RoaringBitmap = index.reverse.keys().map(|&k| k as u32).collect();
                let excluded = index
                    .forward
                    .get(&(name.clone(), value.clone()))
                    .cloned()
                    .unwrap_or_default();
                &all - &excluded
            }
            LabelMatcher::RegexMatch(name, pattern) => {
                let re = regex_lite::Regex::new(pattern);
                match re {
                    Ok(regex) => {
                        let mut result = RoaringBitmap::new();
                        for ((n, v), bitmap) in &index.forward {
                            if n == name && regex.is_match(v) {
                                result |= bitmap;
                            }
                        }
                        result
                    }
                    Err(_) => RoaringBitmap::new(),
                }
            }
            LabelMatcher::RegexNoMatch(name, pattern) => {
                let all: RoaringBitmap = index.reverse.keys().map(|&k| k as u32).collect();
                let re = regex_lite::Regex::new(pattern);
                let matching = match re {
                    Ok(regex) => {
                        let mut result = RoaringBitmap::new();
                        for ((n, v), bitmap) in &index.forward {
                            if n == name && regex.is_match(v) {
                                result |= bitmap;
                            }
                        }
                        result
                    }
                    Err(_) => RoaringBitmap::new(),
                };
                &all - &matching
            }
        }
    }

    pub fn snapshot(&self) -> IndexSnapshot {
        let index = self.label_index.read();
        let series_map = self.series_labels.read();

        IndexSnapshot {
            forward: index
                .forward
                .iter()
                .map(|((name, value), bitmap)| {
                    (
                        (name.clone(), value.clone()),
                        bitmap.iter().collect(),
                    )
                })
                .collect(),
            series_labels: series_map.clone(),
        }
    }

    pub fn restore(&self, snapshot: IndexSnapshot) {
        let mut index = self.label_index.write();
        let mut series_map = self.series_labels.write();

        index.forward.clear();
        index.reverse.clear();

        for ((name, value), ids) in snapshot.forward {
            let bitmap: RoaringBitmap = ids.into_iter().collect();
            index.forward.insert((name, value), bitmap.clone());
        }

        *series_map = snapshot.series_labels;
    }
}

impl Default for InvertedIndex {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexSnapshot {
    pub forward: HashMap<(String, String), Vec<u32>>,
    pub series_labels: HashMap<SeriesId, LabelSet>,
}

mod regex_lite {
    pub struct Regex {
        pattern: String,
    }

    impl Regex {
        pub fn new(pattern: &str) -> Result<Self, String> {
            Ok(Self {
                pattern: pattern.to_string(),
            })
        }

        pub fn is_match(&self, text: &str) -> bool {
            fn match_pattern(pattern: &[char], text: &[char], pi: usize, ti: usize) -> bool {
                if pi == pattern.len() {
                    return ti == text.len();
                }

                if pattern[pi] == '*' {
                    return match_pattern(pattern, text, pi + 1, ti)
                        || (ti < text.len() && match_pattern(pattern, text, pi, ti + 1));
                }

                if pattern[pi] == '.' || (ti < text.len() && pattern[pi] == text[ti]) {
                    return match_pattern(pattern, text, pi + 1, ti + 1);
                }

                false
            }

            let pattern_chars: Vec<char> = self.pattern.chars().collect();
            let text_chars: Vec<char> = text.chars().collect();

            for start in 0..=text_chars.len() {
                if match_pattern(&pattern_chars, &text_chars, 0, start) {
                    return true;
                }
            }

            false
        }
    }
}
