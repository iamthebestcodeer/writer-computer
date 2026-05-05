use crate::core::config::Settings;
use crate::core::document::parse_document;
use crate::core::error::AppError;
use crate::core::fs::{
    blocking, create_file_impl, read_file_impl, write_file_impl, DirEntry, FileContent, WriteResult,
};
use crate::core::search::ContentSearchResult;
use crate::core::workspace::Workspace;
use crate::theme;
use iced::widget::{
    button, column, container, row, scrollable, text, text_editor, text_input, Space,
};
use iced::{Alignment, Color, Element, Length, Task, Theme};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum Message {
    OpenWorkspace,
    WorkspaceOpened(Result<String, AppError>),
    ToggleDir(String),
    DirLoaded(Result<(String, Vec<DirEntry>), AppError>),
    OpenFile(String),
    FileLoaded(Result<FileContent, AppError>),
    EditorAction(text_editor::Action),
    SaveFile,
    FileSaved(Result<WriteResult, AppError>),
    CloseTab(usize),
    SelectTab(usize),
    ToggleSidebar,
    NewFile,
    NewFileCreated(Result<FileContent, AppError>),
    RecentWorkspaceClicked(String),
    RemoveRecentWorkspace(String),
    ToggleSearch,
    SearchQueryChanged(String),
    SearchResultsReady(Result<Vec<ContentSearchResult>, AppError>),
    SelectSearchResult(usize),
}

struct EditorTab {
    path: String,
    content: text_editor::Content,
    dirty: bool,
    disk_content: String,
    title: String,
}

pub struct App {
    workspace: Arc<Workspace>,
    settings: Settings,
    sidebar_visible: bool,
    expanded_dirs: HashSet<String>,
    directory_cache: HashMap<String, Vec<DirEntry>>,
    tabs: Vec<EditorTab>,
    active_tab: Option<usize>,
    recent_workspaces: Vec<String>,
    show_welcome: bool,
    search_open: bool,
    search_query: String,
    search_results: Vec<ContentSearchResult>,
    search_selected: Option<usize>,
}

impl Default for App {
    fn default() -> Self {
        let app_data_dir = directories::ProjectDirs::from("com", "writer", "Writer")
            .map(|d| d.data_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        std::fs::create_dir_all(&app_data_dir).ok();

        let workspace = Arc::new(Workspace::new(app_data_dir.clone()));
        let recent_workspaces = workspace.load_recent_workspaces();
        let settings = Settings::new(app_data_dir);

        Self {
            workspace,
            settings,
            sidebar_visible: true,
            expanded_dirs: HashSet::new(),
            directory_cache: HashMap::new(),
            tabs: Vec::new(),
            active_tab: None,
            recent_workspaces,
            show_welcome: true,
            search_open: false,
            search_query: String::new(),
            search_results: Vec::new(),
            search_selected: None,
        }
    }
}

impl App {
    pub fn new() -> (Self, Task<Message>) {
        (Self::default(), Task::none())
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OpenWorkspace => {
                return Task::perform(
                    async {
                        let dialog = rfd::AsyncFileDialog::new().pick_folder();
                        dialog.await.map(|h| h.path().to_string_lossy().to_string())
                    },
                    |result| match result {
                        Some(path) => Message::WorkspaceOpened(Ok(path)),
                        None => {
                            Message::WorkspaceOpened(Err(AppError::Io("No folder selected".into())))
                        }
                    },
                );
            }
            Message::WorkspaceOpened(Ok(path)) => {
                self.show_welcome = false;
                if let Some(ws) = Arc::get_mut(&mut self.workspace) {
                    ws.close();
                    ws.open(&path).ok();
                }
                self.expanded_dirs.clear();
                self.directory_cache.clear();
                self.tabs.clear();
                self.active_tab = None;
                self.expanded_dirs.insert(path.clone());
                self.recent_workspaces = self.workspace.load_recent_workspaces();
                let workspace = Arc::clone(&self.workspace);
                return Task::perform(
                    blocking(move || {
                        let entries = workspace.read_directory(&path)?;
                        Ok((path, entries))
                    }),
                    Message::DirLoaded,
                );
            }
            Message::WorkspaceOpened(Err(_)) => {}
            Message::ToggleDir(path) => {
                if self.expanded_dirs.contains(&path) {
                    self.expanded_dirs.remove(&path);
                } else {
                    self.expanded_dirs.insert(path.clone());
                    if !self.directory_cache.contains_key(&path) {
                        let workspace = Arc::clone(&self.workspace);
                        return Task::perform(
                            blocking(move || {
                                let entries = workspace.read_directory(&path)?;
                                Ok((path, entries))
                            }),
                            Message::DirLoaded,
                        );
                    }
                }
            }
            Message::DirLoaded(Ok((path, entries))) => {
                self.directory_cache.insert(path, entries);
            }
            Message::DirLoaded(Err(_)) => {}
            Message::OpenFile(path) => {
                if let Some(idx) = self.tabs.iter().position(|t| t.path == path) {
                    self.active_tab = Some(idx);
                    return Task::none();
                }
                return Task::perform(blocking(move || read_file_impl(&path)), Message::FileLoaded);
            }
            Message::FileLoaded(Ok(file)) => {
                let doc = parse_document(&file.content);
                let mut content = text_editor::Content::new();
                content.perform(text_editor::Action::Edit(text_editor::Edit::Paste(
                    file.content.clone().into(),
                )));
                let tab = EditorTab {
                    path: file.path.clone(),
                    content,
                    dirty: false,
                    disk_content: file.content,
                    title: if doc.title.is_empty() {
                        PathBuf::from(&file.path)
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "Untitled".into())
                    } else {
                        doc.title
                    },
                };
                self.tabs.push(tab);
                self.active_tab = Some(self.tabs.len() - 1);
            }
            Message::FileLoaded(Err(_)) => {}
            Message::EditorAction(action) => {
                if let Some(idx) = self.active_tab {
                    self.tabs[idx].content.perform(action);
                    let current_text = self.tabs[idx].content.text();
                    self.tabs[idx].dirty = current_text != self.tabs[idx].disk_content;
                }
            }
            Message::SaveFile => {
                if let Some(idx) = self.active_tab {
                    let path = self.tabs[idx].path.clone();
                    let content = self.tabs[idx].content.text().to_string();
                    self.workspace.record_write(std::path::Path::new(&path));
                    return Task::perform(
                        blocking(move || write_file_impl(&path, &content)),
                        Message::FileSaved,
                    );
                }
            }
            Message::FileSaved(Ok(result)) => {
                if let Some(idx) = self.tabs.iter().position(|t| t.path == result.path) {
                    self.tabs[idx].dirty = false;
                    self.tabs[idx].disk_content = self.tabs[idx].content.text().to_string();
                }
            }
            Message::FileSaved(Err(_)) => {}
            Message::CloseTab(idx) => {
                if idx < self.tabs.len() {
                    self.tabs.remove(idx);
                    self.active_tab = if self.tabs.is_empty() {
                        None
                    } else if let Some(active) = self.active_tab {
                        if active >= self.tabs.len() {
                            Some(self.tabs.len().saturating_sub(1))
                        } else if active == idx {
                            Some(idx.saturating_sub(1))
                        } else {
                            Some(active)
                        }
                    } else {
                        None
                    };
                }
            }
            Message::SelectTab(idx) => {
                if idx < self.tabs.len() {
                    self.active_tab = Some(idx);
                }
            }
            Message::ToggleSidebar => {
                self.sidebar_visible = !self.sidebar_visible;
            }
            Message::NewFile => {
                if let Some(root) = self.workspace.current_root().map(|p| p.to_path_buf()) {
                    let path = root.join("Untitled.md");
                    return Task::perform(
                        blocking(move || create_file_impl(&path.to_string_lossy())),
                        Message::NewFileCreated,
                    );
                }
            }
            Message::NewFileCreated(Ok(file)) => {
                let mut content = text_editor::Content::new();
                content.perform(text_editor::Action::Edit(text_editor::Edit::Paste(
                    file.content.clone().into(),
                )));
                let tab = EditorTab {
                    path: file.path.clone(),
                    content,
                    dirty: false,
                    disk_content: file.content.clone(),
                    title: "Untitled.md".into(),
                };
                self.tabs.push(tab);
                self.active_tab = Some(self.tabs.len() - 1);
                if let Some(root) = self
                    .workspace
                    .current_root()
                    .map(|p| p.to_string_lossy().to_string())
                {
                    let workspace = Arc::clone(&self.workspace);
                    return Task::perform(
                        blocking(move || {
                            let entries = workspace.read_directory(&root)?;
                            Ok((root, entries))
                        }),
                        Message::DirLoaded,
                    );
                }
            }
            Message::NewFileCreated(Err(_)) => {}
            Message::RecentWorkspaceClicked(path) => {
                return self.update(Message::WorkspaceOpened(Ok(path)));
            }
            Message::RemoveRecentWorkspace(path) => {
                self.workspace.remove_recent_workspace(&path).ok();
                self.recent_workspaces = self.workspace.load_recent_workspaces();
            }
            Message::ToggleSearch => {
                self.search_open = !self.search_open;
                if self.search_open {
                    self.search_query.clear();
                    self.search_results.clear();
                    self.search_selected = None;
                }
            }
            Message::SearchQueryChanged(query) => {
                self.search_query = query.clone();
                self.search_selected = None;
                if query.is_empty() {
                    self.search_results.clear();
                } else {
                    let workspace = Arc::clone(&self.workspace);
                    return Task::perform(
                        blocking(move || {
                            let engine = workspace.search_engine.lock();
                            engine.search_content(&query)
                        }),
                        Message::SearchResultsReady,
                    );
                }
            }
            Message::SearchResultsReady(Ok(results)) => {
                self.search_results = results;
            }
            Message::SearchResultsReady(Err(_)) => {
                self.search_results.clear();
            }
            Message::SelectSearchResult(idx) => {
                if let Some(result) = self.search_results.get(idx) {
                    let path = result.path.clone();
                    self.search_open = false;
                    self.search_query.clear();
                    self.search_results.clear();
                    return self.update(Message::OpenFile(path));
                }
            }
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        if self.show_welcome {
            return self.view_welcome();
        }

        let sidebar: Element<Message> = if self.sidebar_visible {
            self.view_sidebar().into()
        } else {
            Space::new().width(Length::Shrink).into()
        };

        let editor = self.view_editor();

        row![sidebar, editor].into()
    }

    fn view_welcome(&self) -> Element<'_, Message> {
        let title = text("Writer").size(32);
        let subtitle = text("A local-first markdown editor for writers.").size(16);
        let open_btn = button("Open Workspace").on_press(Message::OpenWorkspace);

        let recent = if self.recent_workspaces.is_empty() {
            column![]
        } else {
            let mut list = column![text("Recent Workspaces").size(14)]
                .spacing(4)
                .padding(10);
            for path in &self.recent_workspaces {
                let path_clone = path.clone();
                let row_inner = row![
                    button(text(path).size(12))
                        .on_press(Message::RecentWorkspaceClicked(path_clone.clone()))
                        .style(|_theme, _status| button::Style {
                            background: None,
                            text_color: Color::from_rgb8(0x88, 0x88, 0x88),
                            ..button::Style::default()
                        }),
                    Space::new().width(Length::Fill),
                    button(text("×").size(12))
                        .on_press(Message::RemoveRecentWorkspace(path_clone))
                        .style(|_theme, _status| button::Style {
                            background: None,
                            text_color: Color::from_rgb8(0x88, 0x88, 0x88),
                            ..button::Style::default()
                        }),
                ]
                .spacing(4);
                list = list.push(row_inner);
            }
            list
        };

        container(
            column![title, subtitle, open_btn, recent]
                .spacing(16)
                .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        if self.search_open {
            return self.view_search_sidebar();
        }

        let header = row![
            text("Files").size(12),
            Space::new().width(Length::Fill),
            button("🔍").on_press(Message::ToggleSearch),
            button("+").on_press(Message::NewFile),
        ]
        .padding(8);

        let tree: Element<Message> = if let Some(root) = self.workspace.current_root() {
            self.render_tree_node(&root.to_string_lossy().to_string(), 0)
        } else {
            column![].into()
        };

        let content = column![header, scrollable(tree)].spacing(4);

        container(content)
            .width(260)
            .height(Length::Fill)
            .style(theme::sidebar_style)
            .into()
    }

    fn view_search_sidebar(&self) -> Element<'_, Message> {
        let header = row![
            text("Search").size(12),
            Space::new().width(Length::Fill),
            button("✕").on_press(Message::ToggleSearch),
        ]
        .padding(8);

        let input = text_input("Search workspace...", &self.search_query)
            .on_input(Message::SearchQueryChanged)
            .padding(8);

        let mut results_col = column![].spacing(2);
        if self.search_query.is_empty() {
            results_col = results_col.push(
                text("Type to search across files. Prefix with / for literal grep.").size(11),
            );
        } else if self.search_results.is_empty() {
            results_col = results_col.push(text("No results").size(11));
        } else {
            for (idx, result) in self.search_results.iter().enumerate() {
                let file_name = PathBuf::from(&result.path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| result.path.clone());
                let label = format!("{}:{}", file_name, result.line_number);
                let detail = result.line_content.clone();

                let btn = button(column![text(label).size(11), text(detail).size(10),].spacing(2))
                    .on_press(Message::SelectSearchResult(idx))
                    .style(|_theme, _status| button::Style {
                        background: None,
                        text_color: Color::from_rgb8(0xcc, 0xcc, 0xcc),
                        ..button::Style::default()
                    });
                results_col = results_col.push(btn);
            }
        }

        let content = column![header, input, scrollable(results_col)].spacing(8);

        container(content)
            .width(260)
            .height(Length::Fill)
            .style(theme::sidebar_style)
            .into()
    }

    fn render_tree_node(&self, path: &str, depth: usize) -> Element<'_, Message> {
        let entries = match self.directory_cache.get(path) {
            Some(e) => e.clone(),
            None => return column![].into(),
        };

        let mut col = column![].spacing(2);
        for entry in entries {
            let is_expanded = self.expanded_dirs.contains(&entry.path);
            let indent = "  ".repeat(depth);
            let prefix = if entry.is_dir {
                if is_expanded {
                    "▼ "
                } else {
                    "▶ "
                }
            } else {
                "  "
            };

            let label = if let Some(title) = &entry.title {
                format!("{}{}{}", indent, prefix, title)
            } else {
                format!("{}{}{}", indent, prefix, entry.name)
            };

            let btn = button(text(label).size(12))
                .on_press(if entry.is_dir {
                    Message::ToggleDir(entry.path.clone())
                } else {
                    Message::OpenFile(entry.path.clone())
                })
                .style(|_theme, _status| button::Style {
                    background: None,
                    text_color: Color::from_rgb8(0xcc, 0xcc, 0xcc),
                    ..button::Style::default()
                });

            col = col.push(btn);

            if entry.is_dir && is_expanded {
                col = col.push(self.render_tree_node(&entry.path, depth + 1));
            }
        }
        col.into()
    }

    fn view_editor(&self) -> Element<'_, Message> {
        let tab_bar: Element<Message> = if self.tabs.is_empty() {
            row![].into()
        } else {
            let mut tabs_row = row![].spacing(0);
            for (idx, tab) in self.tabs.iter().enumerate() {
                let is_active = self.active_tab == Some(idx);
                let label = if tab.dirty {
                    format!("● {}", tab.title)
                } else {
                    tab.title.clone()
                };
                let btn = button(text(label).size(12))
                    .on_press(Message::SelectTab(idx))
                    .style(move |theme, _status| {
                        if is_active {
                            theme::active_tab_style(theme)
                        } else {
                            theme::inactive_tab_style(theme)
                        }
                    });
                let close_btn = button(text("×").size(12))
                    .on_press(Message::CloseTab(idx))
                    .style(|_theme, _status| button::Style {
                        background: None,
                        text_color: Color::from_rgb8(0x88, 0x88, 0x88),
                        ..button::Style::default()
                    });
                tabs_row = tabs_row.push(row![btn, close_btn].spacing(0));
            }
            container(tabs_row)
                .style(theme::tab_bar_style)
                .width(Length::Fill)
                .into()
        };

        let editor_body: Element<Message> = if let Some(idx) = self.active_tab {
            let content = &self.tabs[idx].content;
            text_editor(content)
                .on_action(Message::EditorAction)
                .style(theme::editor_style)
                .into()
        } else {
            container(
                column![
                    text("No file open").size(16),
                    text("Select a file from the sidebar or create a new one.").size(12),
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
        };

        column![tab_bar, editor_body].into()
    }

    pub fn theme(&self) -> Theme {
        theme::writer_theme()
    }
}
