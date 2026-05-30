use common::LabelMatcher;

#[derive(Debug, Clone)]
pub struct LabelFilter {
    pub matchers: Vec<LabelMatcher>,
}

impl LabelFilter {
    pub fn new(matchers: Vec<LabelMatcher>) -> Self {
        Self { matchers }
    }

    pub fn matches(&self, labels: &[(String, String)]) -> bool {
        if self.matchers.is_empty() {
            return true;
        }

        let label_map: std::collections::HashMap<&str, &str> = labels
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();

        self.matchers.iter().all(|matcher| {
            Self::match_single(matcher, &label_map)
        })
    }

    fn match_single(
        matcher: &LabelMatcher,
        labels: &std::collections::HashMap<&str, &str>,
    ) -> bool {
        match matcher {
            LabelMatcher::Equal(name, value) => {
                labels.get(name.as_str()).map_or(false, |v| *v == value.as_str())
            }
            LabelMatcher::NotEqual(name, value) => {
                labels.get(name.as_str()).map_or(true, |v| *v != value.as_str())
            }
            LabelMatcher::RegexMatch(name, pattern) => {
                if let Some(v) = labels.get(name.as_str()) {
                    Self::simple_regex_match(pattern, v)
                } else {
                    false
                }
            }
            LabelMatcher::RegexNoMatch(name, pattern) => {
                if let Some(v) = labels.get(name.as_str()) {
                    !Self::simple_regex_match(pattern, v)
                } else {
                    true
                }
            }
        }
    }

    fn simple_regex_match(pattern: &str, text: &str) -> bool {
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

        let pattern_chars: Vec<char> = pattern.chars().collect();
        let text_chars: Vec<char> = text.chars().collect();

        for start in 0..=text_chars.len() {
            if match_pattern(&pattern_chars, &text_chars, 0, start) {
                return true;
            }
        }

        false
    }
}

#[derive(Debug, Clone)]
pub struct TimeRangeFilter {
    pub start: i64,
    pub end: i64,
}

impl TimeRangeFilter {
    pub fn new(start: i64, end: i64) -> Self {
        Self { start, end }
    }

    pub fn contains(&self, timestamp: i64) -> bool {
        timestamp >= self.start && timestamp <= self.end
    }

    pub fn overlaps(&self, other: &TimeRangeFilter) -> bool {
        self.start <= other.end && other.start <= self.end
    }
}

#[derive(Debug, Clone)]
pub struct SeriesFilter {
    pub label_filter: Option<LabelFilter>,
    pub time_range: Option<TimeRangeFilter>,
    pub metric_name: Option<String>,
}

impl SeriesFilter {
    pub fn new() -> Self {
        Self {
            label_filter: None,
            time_range: None,
            metric_name: None,
        }
    }

    pub fn with_labels(mut self, matchers: Vec<LabelMatcher>) -> Self {
        self.label_filter = Some(LabelFilter::new(matchers));
        self
    }

    pub fn with_time_range(mut self, start: i64, end: i64) -> Self {
        self.time_range = Some(TimeRangeFilter::new(start, end));
        self
    }

    pub fn with_metric_name(mut self, name: impl Into<String>) -> Self {
        self.metric_name = Some(name.into());
        self
    }
}

impl Default for SeriesFilter {
    fn default() -> Self {
        Self::new()
    }
}
