use crate::core::config::{ConfigValue, Settings};
use crate::core::document::parse_document;
use crate::core::error::AppError;
use crate::core::fs::{
    blocking, create_file_impl, read_file_impl, write_file_impl, DirEntry, FileContent, WriteResult,
};
use crate::core::search::ContentSearchResult;
use crate::core::workspace::Workspace;
use crate::theme;
use iced::keyboard;
use iced::widget::{
    button, column, container, row, scrollable, text, text_editor, text_input, Space,
};
use iced::{Alignment, Background, Element, Event, Length, Padding, Subscription, Task, Theme};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum Message {
    // Workspace
    OpenWorkspace,
    WorkspaceOpened(Result<String, AppError>),
    ToggleDir(String),
    DirLoaded(Result<(String, Vec<DirEntry>), AppError>),
    RecentWorkspaceClicked(String),
    RemoveRecentWorkspace(String),

    // Files
    OpenFile(String),
    FileLoaded(Result<FileContent, AppError>),
    OpenFileDialog,
    FilePicked(Result<Option<String>, AppError>),
    NewFile,
    NewFileCreated(Result<FileContent, AppError>),
    SaveFile,
    FileSaved(Result<WriteResult, AppError>),

    // Editor
    EditorAction(text_editor::Action),

    // Tabs
    CloseTab(usize),
    SelectTab(usize),
    NavigateBack,
    NavigateForward,

    // UI
    ToggleSidebar,
    ToggleSearch,
    SearchQueryChanged(String),
    SearchResultsReady(Result<Vec<ContentSearchResult>, AppError>),
    SelectSearchResult(usize),
    ToggleSettings,
    SettingChanged(String, String),

    // Keyboard
    KeyPressed(keyboard::Key, keyboard::Modifiers),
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
    settings_open: bool,
    settings_values: HashMap<String, ConfigValue>,
    tab_history: Vec<String>,
    tab_history_idx: usize,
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
        let settings_values = settings.merged();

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
            settings_open: false,
            settings_values,
            tab_history: Vec::new(),
            tab_history_idx: 0,
        }
    }
}

impl App {
    pub fn new() -> (Self, Task<Message>) {
        (Self::default(), Task::none())
    }

    pub fn subscription(&self) -> Subscription<Message> {
        iced::event::listen_with(|event, _status, _id| match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                Some(Message::KeyPressed(key, modifiers))
            }
            _ => None,
        })
    }

    fn push_history(&mut self, path: String) {
        if self.tab_history_idx < self.tab_history.len() {
            self.tab_history.truncate(self.tab_history_idx);
        }
        self.tab_history.push(path);
        self.tab_history_idx = self.tab_history.len();
    }

    fn can_navigate_back(&self) -> bool {
        self.tab_history_idx > 1
    }

    fn can_navigate_forward(&self) -> bool {
        self.tab_history_idx < self.tab_history.len()
    }

    fn open_file(&mut self, path: String) -> Task<Message> {
        if let Some(idx) = self.tabs.iter().position(|t| t.path == path) {
            self.active_tab = Some(idx);
            self.push_history(path);
            return Task::none();
        }
        self.push_history(path.clone());
        Task::perform(blocking(move || read_file_impl(&path)), Message::FileLoaded)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            // ─── Keyboard shortcuts ──────────────────────────────────────
            Message::KeyPressed(key, modifiers) => {
                let cmd = modifiers.control() || modifiers.command();
                let shift = modifiers.shift();

                if cmd && !shift {
                    match key.as_ref() {
                        keyboard::Key::Character("o") => {
                            return self.update(Message::OpenWorkspace);
                        }
                        keyboard::Key::Character("s") => {
                            return self.update(Message::SaveFile);
                        }
                        keyboard::Key::Character("n") => {
                            return self.update(Message::NewFile);
                        }
                        keyboard::Key::Character("p") => {
                            return self.update(Message::ToggleSearch);
                        }
                        keyboard::Key::Character(",") => {
                            return self.update(Message::ToggleSettings);
                        }
                        _ => {}
                    }
                }
                if cmd && shift {
                    if let keyboard::Key::Character("O") = key.as_ref() {
                        return self.update(Message::OpenFileDialog);
                    }
                }
            }

            // ─── Workspace ───────────────────────────────────────────────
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
                self.settings_open = false;
                if let Some(ws) = Arc::get_mut(&mut self.workspace) {
                    ws.close();
                    ws.open(&path).ok();
                    self.settings.load_workspace(std::path::Path::new(&path));
                    self.settings_values = self.settings.merged();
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

            Message::RecentWorkspaceClicked(path) => {
                return self.update(Message::WorkspaceOpened(Ok(path)));
            }
            Message::RemoveRecentWorkspace(path) => {
                self.workspace.remove_recent_workspace(&path).ok();
                self.recent_workspaces = self.workspace.load_recent_workspaces();
            }

            // ─── Files ───────────────────────────────────────────────────
            Message::OpenFile(path) => {
                return self.open_file(path);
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

            Message::OpenFileDialog => {
                return Task::perform(
                    async {
                        let dialog = rfd::AsyncFileDialog::new()
                            .add_filter("Markdown", &["md", "markdown", "mdx"])
                            .add_filter("Text", &["txt"])
                            .pick_file();
                        dialog.await.map(|h| h.path().to_string_lossy().to_string())
                    },
                    |result| match result {
                        Some(path) => Message::FilePicked(Ok(Some(path))),
                        None => Message::FilePicked(Ok(None)),
                    },
                );
            }
            Message::FilePicked(Ok(Some(path))) => {
                if let Some(parent) = std::path::Path::new(&path).parent() {
                    let parent_str = parent.to_string_lossy().to_string();
                    let _ = self.update(Message::WorkspaceOpened(Ok(parent_str)));
                }
                return self.open_file(path);
            }
            Message::FilePicked(Ok(None)) | Message::FilePicked(Err(_)) => {}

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

            // ─── Editor ──────────────────────────────────────────────────
            Message::EditorAction(action) => {
                if let Some(idx) = self.active_tab {
                    self.tabs[idx].content.perform(action);
                    let current_text = self.tabs[idx].content.text();
                    self.tabs[idx].dirty = current_text != self.tabs[idx].disk_content;
                }
            }

            // ─── Tabs ────────────────────────────────────────────────────
            Message::CloseTab(idx) => {
                if idx < self.tabs.len() {
                    self.tabs.remove(idx);
                    self.active_tab =
                        compute_active_tab_after_close(self.tabs.len(), self.active_tab, idx);
                }
            }
            Message::SelectTab(idx) => {
                if idx < self.tabs.len() {
                    self.active_tab = Some(idx);
                    self.push_history(self.tabs[idx].path.clone());
                }
            }
            Message::NavigateBack => {
                if self.can_navigate_back() {
                    self.tab_history_idx -= 1;
                    if let Some(path) = self.tab_history.get(self.tab_history_idx - 1).cloned() {
                        return self.open_file(path);
                    }
                }
            }
            Message::NavigateForward => {
                if self.can_navigate_forward() {
                    self.tab_history_idx += 1;
                    if let Some(path) = self.tab_history.get(self.tab_history_idx - 1).cloned() {
                        return self.open_file(path);
                    }
                }
            }

            // ─── UI toggles ──────────────────────────────────────────────
            Message::ToggleSidebar => {
                self.sidebar_visible = !self.sidebar_visible;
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
                    return self.open_file(path);
                }
            }
            Message::ToggleSettings => {
                self.settings_open = !self.settings_open;
                if self.settings_open {
                    self.settings_values = self.settings.merged();
                }
            }
            Message::SettingChanged(key, value) => {
                let parsed = parse_setting_value(&value);
                self.settings_values.insert(key.clone(), parsed.clone());
                let _ = self.settings.set_global(&key, parsed);
            }
        }
        Task::none()
    }

    // ═══════════════════════════════════════════════════════════════════════
    // VIEW
    // ═══════════════════════════════════════════════════════════════════════
    pub fn view(&self) -> Element<'_, Message> {
        if self.show_welcome {
            return self.view_welcome();
        }

        let sidebar: Element<Message> = if self.sidebar_visible {
            self.view_sidebar()
        } else {
            Space::new().width(Length::Shrink).into()
        };

        let main = if self.settings_open {
            self.view_settings()
        } else {
            self.view_editor()
        };

        row![sidebar, main].into()
    }

    // ─── Welcome ─────────────────────────────────────────────────────────
    fn view_welcome(&self) -> Element<'_, Message> {
        let title = text("Writer").size(28).color(theme::TEXT_PRIMARY);
        let subtitle = text("A local-first markdown editor for writers.")
            .size(14)
            .color(theme::TEXT_MUTED);
        let hint = text("Add a folder with your specs, docs, notes, or any markdown files.")
            .size(13)
            .color(theme::TEXT_MUTED);

        let add_btn = button(text("Add Folder").size(13).color(theme::BG_BASE))
            .padding(Padding::from([8.0, 16.0]))
            .style(theme::primary_button_style)
            .on_press(Message::OpenWorkspace);

        let open_btn = button(text("Open File").size(13))
            .padding(Padding::from([8.0, 16.0]))
            .style(theme::secondary_button_style)
            .on_press(Message::OpenFileDialog);

        let buttons = row![add_btn, open_btn].spacing(12);

        let recent = if self.recent_workspaces.is_empty() {
            column![]
        } else {
            let mut list = column![text("Recent Workspaces").size(12).color(theme::TEXT_MUTED)]
                .spacing(4)
                .padding(10);
            for path in &self.recent_workspaces {
                let path_clone = path.clone();
                let row_inner = row![
                    button(text(path).size(12).color(theme::TEXT_MUTED))
                        .on_press(Message::RecentWorkspaceClicked(path_clone.clone()))
                        .style(theme::ghost_button_style),
                    Space::new().width(Length::Fill),
                    button(text("×").size(12).color(theme::TEXT_MUTED))
                        .on_press(Message::RemoveRecentWorkspace(path_clone))
                        .style(theme::ghost_button_style),
                ]
                .spacing(4);
                list = list.push(row_inner);
            }
            list
        };

        container(
            column![title, subtitle, hint, buttons, recent]
                .spacing(16)
                .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::welcome_container)
        .into()
    }

    // ─── Sidebar ─────────────────────────────────────────────────────────
    fn view_sidebar(&self) -> Element<'_, Message> {
        if self.search_open {
            return self.view_search_sidebar();
        }

        let search_bar = button(
            row![
                text("⌘").size(14).color(theme::TEXT_ICON_MUTED),
                text("Search").size(13).color(theme::TEXT_MUTED),
                Space::new().width(Length::Fill),
                text("⌘P").size(11).color(theme::TEXT_MUTED),
            ]
            .spacing(6)
            .padding(Padding::from([0.0, 8.0])),
        )
        .height(theme::CHROME_CONTROL_HEIGHT)
        .width(Length::Fill)
        .style(|_theme, _status| iced::widget::button::Style {
            background: Some(Background::Color(theme::SURFACE_INPUT)),
            text_color: theme::TEXT_MUTED,
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..iced::widget::button::Style::default()
        })
        .on_press(Message::ToggleSearch);

        let search_row = container(search_bar).padding(iced::Padding {
            top: theme::CHROME_CONTROL_PADDING,
            right: 12.0,
            bottom: 0.0,
            left: 12.0,
        });

        let header = row![
            text("Files").size(11).color(theme::TEXT_MUTED),
            Space::new().width(Length::Fill),
            button(text("+").size(14))
                .on_press(Message::NewFile)
                .style(theme::toolbar_button_style),
        ]
        .padding(Padding::from([8.0, 12.0]));

        let tree: Element<Message> = if let Some(root) = self.workspace.current_root() {
            self.render_tree_node(root.to_string_lossy().as_ref(), 0)
        } else {
            column![].into()
        };

        let tree_scroll = scrollable(tree).style(theme::scrollbar_style);

        let workspace_name = self
            .workspace
            .current_root()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "No Workspace".into());

        let switcher = button(
            row![
                text("⇅").size(12).color(theme::TEXT_ICON_MUTED),
                text(workspace_name).size(13).color(theme::TEXT_MUTED),
            ]
            .spacing(6)
            .padding(Padding::from([0.0, 4.0])),
        )
        .height(32)
        .width(Length::Fill)
        .padding(Padding::from([0.0, 10.0]))
        .style(theme::workspace_switcher_style)
        .on_press(Message::OpenWorkspace);

        let content = column![search_row, header, tree_scroll, switcher]
            .spacing(4)
            .padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 12.0,
                left: 0.0,
            });

        container(content)
            .width(theme::SIDEBAR_WIDTH)
            .height(Length::Fill)
            .style(theme::sidebar_container)
            .into()
    }

    fn view_search_sidebar(&self) -> Element<'_, Message> {
        let header = row![
            text("Search").size(12).color(theme::TEXT_MUTED),
            Space::new().width(Length::Fill),
            button(text("✕").size(12))
                .on_press(Message::ToggleSearch)
                .style(theme::ghost_button_style),
        ]
        .padding(Padding::from([8.0, 12.0]));

        let input = text_input("Search workspace...", &self.search_query)
            .on_input(Message::SearchQueryChanged)
            .padding(10)
            .style(theme::search_input_style);

        let mut results_col = column![].spacing(2).padding(Padding::from([0.0, 8.0]));
        if self.search_query.is_empty() {
            results_col = results_col.push(
                text("Type to search across files. Prefix with / for literal grep.")
                    .size(11)
                    .color(theme::TEXT_MUTED),
            );
        } else if self.search_results.is_empty() {
            results_col = results_col.push(text("No results").size(11).color(theme::TEXT_MUTED));
        } else {
            for (idx, result) in self.search_results.iter().enumerate() {
                let file_name = PathBuf::from(&result.path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| result.path.clone());
                let label = format!("{}:{}", file_name, result.line_number);
                let detail = result.line_content.clone();

                let btn = button(
                    column![
                        text(label).size(11).color(theme::TEXT_SECONDARY),
                        text(detail).size(10).color(theme::TEXT_MUTED),
                    ]
                    .spacing(2),
                )
                .on_press(Message::SelectSearchResult(idx))
                .style(theme::search_result_style);
                results_col = results_col.push(btn);
            }
        }

        let content = column![header, input, scrollable(results_col)].spacing(8);

        container(content)
            .width(theme::SIDEBAR_WIDTH)
            .height(Length::Fill)
            .style(theme::sidebar_container)
            .into()
    }

    fn render_tree_node(&self, path: &str, depth: usize) -> Element<'_, Message> {
        let entries = match self.directory_cache.get(path) {
            Some(e) => e.clone(),
            None => return column![].into(),
        };

        let mut col = column![].spacing(1);
        for entry in entries {
            let is_expanded = self.expanded_dirs.contains(&entry.path);
            let is_active = self
                .active_tab
                .map(|idx| self.tabs[idx].path == entry.path)
                .unwrap_or(false);

            let icon = if entry.is_dir {
                if is_expanded {
                    "▾"
                } else {
                    "▸"
                }
            } else {
                "•"
            };

            let display = entry.title.clone().unwrap_or_else(|| entry.name.clone());

            let left_pad = if depth == 0 {
                10.0
            } else {
                depth as f32 * 12.0 + 6.0
            };

            let style = if is_active {
                theme::tree_node_active_style
            } else {
                theme::tree_node_inactive_style
            };

            let btn = button(
                row![
                    text(icon).size(12).color(theme::TEXT_ICON_MUTED),
                    text(display).size(13).color(if is_active {
                        theme::TEXT_SECONDARY
                    } else {
                        theme::TEXT_MUTED
                    }),
                ]
                .spacing(6)
                .padding(Padding::from([0.0, 4.0])),
            )
            .height(theme::NODE_HEIGHT)
            .padding(Padding::from([0.0, left_pad]))
            .width(Length::Fill)
            .style(style)
            .on_press(if entry.is_dir {
                Message::ToggleDir(entry.path.clone())
            } else {
                Message::OpenFile(entry.path.clone())
            });

            col = col.push(btn);

            if entry.is_dir && is_expanded {
                col = col.push(self.render_tree_node(&entry.path, depth + 1));
            }
        }
        col.into()
    }

    // ─── Editor ──────────────────────────────────────────────────────────
    fn view_editor(&self) -> Element<'_, Message> {
        let tab_bar = self.view_tab_bar();

        let editor_body: Element<Message> = if let Some(idx) = self.active_tab {
            let content = &self.tabs[idx].content;
            let editor = text_editor(content)
                .on_action(Message::EditorAction)
                .style(theme::editor_style)
                .padding(24);

            container(editor)
                .max_width(theme::EDITOR_MAX_WIDTH)
                .align_x(Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            container(
                column![
                    text("No file open").size(16).color(theme::TEXT_SECONDARY),
                    text("Select a file from the sidebar or create a new one.")
                        .size(12)
                        .color(theme::TEXT_MUTED),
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

        let body_with_padding = container(editor_body)
            .padding(Padding::from([0.0, theme::EDITOR_SIDE_PADDING]))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::editor_container);

        column![tab_bar, body_with_padding].into()
    }

    fn view_tab_bar(&self) -> Element<'_, Message> {
        let back = button(text("←").size(14))
            .on_press_maybe(if self.can_navigate_back() {
                Some(Message::NavigateBack)
            } else {
                None
            })
            .style(theme::toolbar_button_style);

        let forward = button(text("→").size(14))
            .on_press_maybe(if self.can_navigate_forward() {
                Some(Message::NavigateForward)
            } else {
                None
            })
            .style(theme::toolbar_button_style);

        let nav = row![back, forward].spacing(2);

        let mut tabs_row = row![].spacing(4);
        for (idx, tab) in self.tabs.iter().enumerate() {
            let is_active = self.active_tab == Some(idx);
            let label = if tab.dirty {
                format!("● {}", tab.title)
            } else {
                tab.title.clone()
            };

            let tab_btn = button(text(label).size(12))
                .height(theme::TAB_HEIGHT)
                .padding(Padding::from([0.0, 14.0]))
                .on_press(Message::SelectTab(idx))
                .style(if is_active {
                    theme::active_tab_style
                } else {
                    theme::inactive_tab_style
                });

            let close_btn = button(text("×").size(12))
                .height(theme::TAB_HEIGHT)
                .width(24)
                .on_press(Message::CloseTab(idx))
                .style(theme::ghost_button_style);

            tabs_row = tabs_row.push(row![tab_btn, close_btn].spacing(0));
        }

        let new_tab_btn = button(text("+").size(14))
            .height(theme::CHROME_CONTROL_HEIGHT)
            .width(36)
            .on_press(Message::NewFile)
            .style(theme::toolbar_button_style);

        let tabs_with_new = row![tabs_row, new_tab_btn].spacing(4);

        let right = row![
            Space::new().width(Length::Fill),
            button(text("⚙").size(14))
                .height(theme::CHROME_CONTROL_HEIGHT)
                .width(32)
                .on_press(Message::ToggleSettings)
                .style(theme::toolbar_button_style),
        ]
        .spacing(4);

        let inner = row![nav, tabs_with_new, right]
            .spacing(8)
            .padding(Padding::from([theme::CHROME_CONTROL_PADDING, 12.0]))
            .align_y(Alignment::Center);

        container(inner)
            .style(theme::tab_bar_container)
            .width(Length::Fill)
            .into()
    }

    // ─── Settings ────────────────────────────────────────────────────────
    fn view_settings(&self) -> Element<'_, Message> {
        let header = row![
            text("Settings").size(16).color(theme::TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            button(text("✕").size(14))
                .on_press(Message::ToggleSettings)
                .style(theme::ghost_button_style),
        ]
        .padding(Padding::from([16.0, 20.0]));

        let schema = crate::core::config::settings_schema();
        let mut categories: HashMap<String, Vec<crate::core::config::SettingDef>> = HashMap::new();
        for def in schema {
            categories
                .entry(def.category.clone())
                .or_default()
                .push(def);
        }

        let mut settings_col = column![].spacing(16).padding(Padding::from([0.0, 20.0]));
        let mut category_names: Vec<_> = categories.keys().cloned().collect();
        category_names.sort();

        for cat in category_names {
            let defs = categories.get(&cat).unwrap();
            let mut cat_col = column![
                text(cat.clone()).size(13).color(theme::TEXT_SECONDARY),
                container(Space::new().height(1))
                    .style(|_theme| container::Style {
                        background: Some(Background::Color(theme::LINE_SUBTLE)),
                        ..container::Style::default()
                    })
                    .width(Length::Fill),
            ]
            .spacing(8);

            for def in defs {
                let value = self
                    .settings_values
                    .get(&def.key)
                    .cloned()
                    .unwrap_or_else(|| def.default.clone());

                let value_str = match &value {
                    ConfigValue::Bool(b) => b.to_string(),
                    ConfigValue::Number(n) => n.to_string(),
                    ConfigValue::String(s) => s.clone(),
                    ConfigValue::List(l) => l.join(", "),
                };

                let input = text_input(&def.label, &value_str)
                    .on_input({
                        let key = def.key.clone();
                        move |v| Message::SettingChanged(key.clone(), v)
                    })
                    .style(theme::settings_input_style);

                cat_col = cat_col.push(
                    column![
                        text(def.label.clone())
                            .size(12)
                            .color(theme::TEXT_SECONDARY),
                        text(def.description.clone())
                            .size(11)
                            .color(theme::TEXT_MUTED),
                        input,
                    ]
                    .spacing(4),
                );
            }
            settings_col = settings_col.push(cat_col);
        }

        let scroll = scrollable(settings_col).style(theme::scrollbar_style);

        container(column![header, scroll].spacing(8))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::settings_container)
            .into()
    }

    pub fn theme(&self) -> Theme {
        theme::writer_theme()
    }
}

// ---------------------------------------------------------------------------
// Pure helpers — extracted for testability
// ---------------------------------------------------------------------------

fn parse_setting_value(value: &str) -> ConfigValue {
    if value.eq_ignore_ascii_case("true") {
        ConfigValue::Bool(true)
    } else if value.eq_ignore_ascii_case("false") {
        ConfigValue::Bool(false)
    } else if let Ok(n) = value.parse::<f64>() {
        ConfigValue::Number(n)
    } else {
        ConfigValue::String(value.to_string())
    }
}

fn compute_active_tab_after_close(
    tab_count: usize,
    active: Option<usize>,
    closed_idx: usize,
) -> Option<usize> {
    if tab_count == 0 {
        return None;
    }
    let active = active?;
    if active >= tab_count {
        Some(tab_count.saturating_sub(1))
    } else if active == closed_idx {
        Some(closed_idx.saturating_sub(1))
    } else {
        Some(active)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // ─── Setting value parsing ─────────────────────────────────────────
    #[test]
    fn test_parse_setting_bool_true() {
        assert_eq!(parse_setting_value("true"), ConfigValue::Bool(true));
        assert_eq!(parse_setting_value("TRUE"), ConfigValue::Bool(true));
        assert_eq!(parse_setting_value("True"), ConfigValue::Bool(true));
    }

    #[test]
    fn test_parse_setting_bool_false() {
        assert_eq!(parse_setting_value("false"), ConfigValue::Bool(false));
        assert_eq!(parse_setting_value("FALSE"), ConfigValue::Bool(false));
    }

    #[test]
    fn test_parse_setting_number() {
        assert_eq!(parse_setting_value("42"), ConfigValue::Number(42.0));
        assert_eq!(parse_setting_value("3.14"), ConfigValue::Number(3.14));
        assert_eq!(parse_setting_value("-7"), ConfigValue::Number(-7.0));
    }

    #[test]
    fn test_parse_setting_string() {
        assert_eq!(
            parse_setting_value("dark"),
            ConfigValue::String("dark".into())
        );
        assert_eq!(
            parse_setting_value("hello world"),
            ConfigValue::String("hello world".into())
        );
    }

    // ─── Tab close active recalculation ────────────────────────────────
    #[test]
    fn test_close_tab_empty() {
        assert_eq!(compute_active_tab_after_close(0, None, 0), None);
    }

    #[test]
    fn test_close_tab_active_after_closed() {
        // tabs [A, B, C], active C (2), close B (1) -> tabs become [A, C],
        // active was 2 which is now out of bounds for length 2, so clamp to last (1)
        assert_eq!(compute_active_tab_after_close(2, Some(2), 1), Some(1));
    }

    #[test]
    fn test_close_tab_active_is_closed() {
        // tabs [A, B, C], active B (1), close B (1) -> active moves to A (0)
        assert_eq!(compute_active_tab_after_close(2, Some(1), 1), Some(0));
    }

    #[test]
    fn test_close_tab_active_before_closed() {
        // tabs [A, B, C], active A (0), close C (2) -> active stays A (0)
        assert_eq!(compute_active_tab_after_close(2, Some(0), 2), Some(0));
    }

    #[test]
    fn test_close_last_tab() {
        // tabs [A], active A (0), close A (0) -> no tabs left
        assert_eq!(compute_active_tab_after_close(0, Some(0), 0), None);
    }

    #[test]
    fn test_close_tab_active_out_of_bounds() {
        // tabs [A, B], active was C (2) but only 2 tabs now, close A (0)
        assert_eq!(compute_active_tab_after_close(1, Some(2), 0), Some(0));
    }

    // ─── Tab history navigation ────────────────────────────────────────
    #[test]
    fn test_tab_history_push_and_navigate() {
        let mut history: Vec<String> = vec![];
        let mut idx: usize = 0;

        let push = |h: &mut Vec<String>, i: &mut usize, path: String| {
            if *i < h.len() {
                h.truncate(*i);
            }
            h.push(path);
            *i = h.len();
        };

        push(&mut history, &mut idx, "/a".into());
        push(&mut history, &mut idx, "/b".into());
        push(&mut history, &mut idx, "/c".into());

        assert_eq!(history, vec!["/a", "/b", "/c"]);
        assert_eq!(idx, 3);

        // Simulate back
        idx -= 1; // 2
        assert!(idx > 1); // can go back more
        assert_eq!(history.get(idx - 1), Some(&"/b".to_string()));

        // Simulate forward
        assert!(idx < history.len()); // can go forward
        idx += 1; // 3
        assert_eq!(history.get(idx - 1), Some(&"/c".to_string()));
    }

    #[test]
    fn test_tab_history_push_truncates_forward() {
        let mut history: Vec<String> = vec![];
        let mut idx: usize = 0;

        let push = |h: &mut Vec<String>, i: &mut usize, path: String| {
            if *i < h.len() {
                h.truncate(*i);
            }
            h.push(path);
            *i = h.len();
        };

        push(&mut history, &mut idx, "/a".into());
        push(&mut history, &mut idx, "/b".into());
        push(&mut history, &mut idx, "/c".into());
        idx -= 2; // go back to /a
        push(&mut history, &mut idx, "/d".into()); // should truncate /b, /c

        assert_eq!(history, vec!["/a", "/d"]);
        assert_eq!(idx, 2);
    }

    // ─── Theme token sanity checks ─────────────────────────────────────
    #[test]
    fn test_theme_tokens_are_valid_colors() {
        // Ensure no NaN or out-of-range values sneak into the constants
        assert!(theme::ACCENT.r >= 0.0 && theme::ACCENT.r <= 1.0);
        assert!(theme::ACCENT.g >= 0.0 && theme::ACCENT.g <= 1.0);
        assert!(theme::ACCENT.b >= 0.0 && theme::ACCENT.b <= 1.0);

        assert!(theme::BG_BASE.r >= 0.0 && theme::BG_BASE.r <= 1.0);
        assert!(theme::TEXT_PRIMARY.r >= 0.0 && theme::TEXT_PRIMARY.r <= 1.0);
        assert!(theme::TEXT_MUTED.r >= 0.0 && theme::TEXT_MUTED.r <= 1.0);
    }

    #[test]
    fn test_editor_max_width_positive() {
        assert!(theme::EDITOR_MAX_WIDTH > 0.0);
        assert!(theme::EDITOR_SIDE_PADDING > 0.0);
        assert!(theme::SIDEBAR_WIDTH > 0.0);
    }
}
