use crate::core::error::AppError;
use fff_search::{
    file_picker::FilePicker, FilePickerOptions, FuzzySearchOptions, GrepMode, GrepSearchOptions,
    PaginationArgs, QueryParser, SharedFilePicker, SharedFrecency,
};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct FileSearchResult {
    pub path: String,
    pub relative_path: String,
    pub score: u16,
}

#[derive(Debug, Clone)]
pub struct ContentSearchResult {
    pub path: String,
    pub line_number: u64,
    pub line_content: String,
    pub match_ranges: Vec<(u32, u32)>,
}

pub struct SearchEngine {
    shared_picker: SharedFilePicker,
}

impl Default for SearchEngine {
    fn default() -> Self {
        Self {
            shared_picker: SharedFilePicker::default(),
        }
    }
}

impl SearchEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open_workspace(&mut self, root: &PathBuf) -> Result<(), AppError> {
        self.shared_picker = SharedFilePicker::default();

        let options = FilePickerOptions {
            base_path: root.to_string_lossy().to_string(),
            ..Default::default()
        };

        FilePicker::new_with_shared_state(
            self.shared_picker.clone(),
            SharedFrecency::default(),
            options,
        )
        .map_err(|e| AppError::Io(e.to_string()))?;

        // Give the background scan a short moment to start; full readiness
        // is polled lazily via wait_for_scan before the first query.
        self.shared_picker
            .wait_for_scan(std::time::Duration::from_secs(5));

        Ok(())
    }

    pub fn close_workspace(&mut self) {
        self.shared_picker = SharedFilePicker::default();
    }

    pub fn is_ready(&self) -> bool {
        match self.shared_picker.read() {
            Ok(guard) => guard.is_some(),
            Err(_) => false,
        }
    }

    fn with_picker<T>(&self, f: impl FnOnce(&FilePicker) -> T) -> Result<T, AppError> {
        let guard = self
            .shared_picker
            .read()
            .map_err(|e| AppError::Io(e.to_string()))?;
        let picker = guard
            .as_ref()
            .ok_or_else(|| AppError::Io("Search index not ready".into()))?;
        Ok(f(picker))
    }

    pub fn search_files(&self, query: &str) -> Result<Vec<FileSearchResult>, AppError> {
        self.with_picker(|picker| {
            let parser = QueryParser::default();
            let parsed = parser.parse(query);

            let results = picker.fuzzy_search(
                &parsed,
                None,
                FuzzySearchOptions {
                    max_threads: 0,
                    current_file: None,
                    pagination: PaginationArgs {
                        offset: 0,
                        limit: 50,
                    },
                    ..Default::default()
                },
            );

            results
                .items
                .iter()
                .map(|item| FileSearchResult {
                    path: item
                        .absolute_path(picker, picker.base_path())
                        .to_string_lossy()
                        .to_string(),
                    relative_path: item.relative_path(picker),
                    score: 0,
                })
                .collect::<Vec<_>>()
        })
    }

    pub fn search_content(&self, query: &str) -> Result<Vec<ContentSearchResult>, AppError> {
        let is_literal = query.starts_with('/');
        let actual_query = if is_literal { &query[1..] } else { query };

        self.with_picker(|picker| {
            let parser = QueryParser::default();
            let parsed = parser.parse(actual_query);

            let options = GrepSearchOptions {
                mode: if is_literal {
                    GrepMode::PlainText
                } else {
                    GrepMode::Fuzzy
                },
                smart_case: true,
                page_limit: 50,
                max_matches_per_file: 5,
                time_budget_ms: 250,
                trim_whitespace: true,
                ..Default::default()
            };

            let result = picker.grep(&parsed, &options);

            result
                .matches
                .iter()
                .map(|m| {
                    let file = &result.files[m.file_index];
                    ContentSearchResult {
                        path: file
                            .absolute_path(picker, picker.base_path())
                            .to_string_lossy()
                            .to_string(),
                        line_number: m.line_number,
                        line_content: m.line_content.clone(),
                        match_ranges: m.match_byte_offsets.iter().copied().collect(),
                    }
                })
                .collect::<Vec<_>>()
        })
    }
}
