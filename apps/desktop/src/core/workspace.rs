use crate::core::error::AppError;
use crate::core::fs::{read_directory_impl, DirEntry};
use crate::core::ignore::WorkspaceIgnore;
use crate::core::search::SearchEngine;
use notify::{RecommendedWatcher, Watcher};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const SELF_WRITE_TTL: Duration = Duration::from_secs(2);
pub const DEBOUNCE_MS: u64 = 300;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializedLocation {
    pub kind: String,
    #[serde(flatten)]
    pub payload: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTab {
    pub location: SerializedLocation,
    #[serde(default)]
    pub back: Vec<SerializedLocation>,
    #[serde(default)]
    pub forward: Vec<SerializedLocation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionData {
    #[serde(default)]
    pub tabs: Vec<SessionTab>,
    #[serde(default)]
    pub active_index: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct IndexedFile {
    pub path: PathBuf,
    pub relative_path: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct FileChangeEvent {
    pub path: String,
    pub kind: String,
}

pub struct Workspace {
    pub root: Option<PathBuf>,
    pub file_index: parking_lot::RwLock<Vec<IndexedFile>>,
    pub dirs_with_markdown: parking_lot::RwLock<HashSet<PathBuf>>,
    pub index_ready: AtomicBool,
    pub watcher_handle: parking_lot::RwLock<Option<RecommendedWatcher>>,
    pub recent_writes: parking_lot::RwLock<HashMap<PathBuf, Instant>>,
    pub workspace_ignore: parking_lot::RwLock<Option<Arc<WorkspaceIgnore>>>,
    pub workspace_epoch: AtomicU64,
    pub cancel_index: parking_lot::RwLock<Arc<AtomicBool>>,
    pub app_data_dir: PathBuf,
    pub sessions_file_lock: parking_lot::Mutex<()>,
    pub search_engine: parking_lot::Mutex<SearchEngine>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new(
            directories::ProjectDirs::from("com", "writer", "Writer")
                .map(|d| d.data_dir().to_path_buf())
                .unwrap_or_else(|| PathBuf::from(".")),
        )
    }
}

impl Workspace {
    pub fn new(app_data_dir: PathBuf) -> Self {
        std::fs::create_dir_all(&app_data_dir).ok();
        Self {
            root: None,
            file_index: parking_lot::RwLock::new(Vec::new()),
            dirs_with_markdown: parking_lot::RwLock::new(HashSet::new()),
            index_ready: AtomicBool::new(false),
            watcher_handle: parking_lot::RwLock::new(None),
            recent_writes: parking_lot::RwLock::new(HashMap::new()),
            workspace_ignore: parking_lot::RwLock::new(None),
            workspace_epoch: AtomicU64::new(0),
            cancel_index: parking_lot::RwLock::new(Arc::new(AtomicBool::new(false))),
            app_data_dir,
            sessions_file_lock: parking_lot::Mutex::new(()),
            search_engine: parking_lot::Mutex::new(SearchEngine::new()),
        }
    }

    pub fn open(&mut self, path: &str) -> Result<(), AppError> {
        let root = PathBuf::from(path);
        if !root.exists() || !root.is_dir() {
            return Err(AppError::NotFound(path.to_string()));
        }

        let new_epoch = self.workspace_epoch.fetch_add(1, Ordering::SeqCst) + 1;

        let new_cancel = {
            let mut guard = self.cancel_index.write();
            guard.store(true, Ordering::SeqCst);
            let fresh = Arc::new(AtomicBool::new(false));
            *guard = Arc::clone(&fresh);
            fresh
        };

        self.root = Some(root.clone());
        *self.file_index.write() = Vec::new();
        *self.dirs_with_markdown.write() = HashSet::new();
        self.index_ready.store(false, Ordering::Relaxed);
        *self.workspace_ignore.write() = Some(Arc::new(WorkspaceIgnore::bootstrap()));

        let old_watcher = self.watcher_handle.write().take();
        if let Some(watcher) = old_watcher {
            std::thread::spawn(move || drop(watcher));
        }

        let _ = self.save_recent_workspace(path);

        {
            let mut engine = self.search_engine.lock();
            let _ = engine.open_workspace(&root);
        }

        let root_for_bg = root.clone();
        let app_data_dir = self.app_data_dir.clone();
        std::thread::spawn(move || {
            Self::run_bootstrap_in_background(app_data_dir, root_for_bg, new_epoch, new_cancel);
        });

        Ok(())
    }

    pub fn close(&mut self) {
        self.root = None;
        *self.file_index.write() = Vec::new();
        *self.dirs_with_markdown.write() = HashSet::new();
        self.index_ready.store(false, Ordering::Relaxed);
        *self.workspace_ignore.write() = None;
        let old_watcher = self.watcher_handle.write().take();
        if let Some(watcher) = old_watcher {
            std::thread::spawn(move || drop(watcher));
        }
        self.search_engine.lock().close_workspace();
    }

    fn run_bootstrap_in_background(
        app_data_dir: PathBuf,
        root: PathBuf,
        epoch: u64,
        cancel: Arc<AtomicBool>,
    ) {
        // For now, skip watcher and index in background to keep it simple.
        // We'll add the watcher back once the UI is wired up.
        let new_ignore = Arc::new(WorkspaceIgnore::load(&root));
        // In a full implementation we'd store this back into the Workspace,
        // but since this runs on a detached thread we need a different
        // mechanism. We'll revisit this once the app structure is solid.
        let _ = (app_data_dir, epoch, cancel, new_ignore);
    }

    pub fn record_write(&self, path: &Path) {
        let mut writes = self.recent_writes.write();
        writes.insert(path.to_path_buf(), Instant::now());
        writes.retain(|_, t| t.elapsed() < SELF_WRITE_TTL);
    }

    pub fn is_self_write(&self, path: &Path) -> bool {
        let mut writes = self.recent_writes.write();
        if let Some(written_at) = writes.get(path) {
            if written_at.elapsed() < SELF_WRITE_TTL {
                writes.remove(path);
                return true;
            }
        }
        false
    }

    pub fn read_directory(&self, path: &str) -> Result<Vec<DirEntry>, AppError> {
        let ignore = self.workspace_ignore.read().as_ref().map(Arc::clone);
        read_directory_impl(path, ignore.as_deref())
    }

    pub fn current_root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    // Recent workspaces persistence

    fn recent_workspaces_path(&self) -> PathBuf {
        self.app_data_dir.join("recent_workspaces.json")
    }

    fn save_recent_workspace(&self, workspace_path: &str) -> Result<(), AppError> {
        let mut recents = self.load_recent_workspaces();
        recents.retain(|p| p != workspace_path);
        recents.insert(0, workspace_path.to_string());
        recents.truncate(10);
        let path = self.recent_workspaces_path();
        let data =
            serde_json::to_string_pretty(&recents).map_err(|e| AppError::Io(e.to_string()))?;
        std::fs::write(&path, data)?;
        Ok(())
    }

    pub fn load_recent_workspaces(&self) -> Vec<String> {
        let path = self.recent_workspaces_path();
        if !path.exists() {
            return Vec::new();
        }
        let data = std::fs::read_to_string(&path).unwrap_or_default();
        serde_json::from_str(&data).unwrap_or_default()
    }

    pub fn remove_recent_workspace(&self, path: &str) -> Result<(), AppError> {
        let mut recents = self.load_recent_workspaces();
        recents.retain(|p| p != path);
        let file_path = self.recent_workspaces_path();
        let data =
            serde_json::to_string_pretty(&recents).map_err(|e| AppError::Io(e.to_string()))?;
        std::fs::write(&file_path, data)?;
        Ok(())
    }

    // Session persistence

    fn sessions_path(&self) -> PathBuf {
        self.app_data_dir.join("sessions.json")
    }

    pub fn save_session(
        &self,
        workspace_root: &str,
        tabs: Vec<SessionTab>,
        active_index: Option<usize>,
    ) -> Result<(), AppError> {
        let key = workspace_root.trim_end_matches('/').to_string();
        let _guard = self.sessions_file_lock.lock();
        let mut sessions = self.load_all_sessions();
        if tabs.is_empty() && active_index.is_none() {
            sessions.remove(&key);
        } else {
            sessions.insert(key, SessionData { tabs, active_index });
        }
        let path = self.sessions_path();
        let data =
            serde_json::to_string_pretty(&sessions).map_err(|e| AppError::Io(e.to_string()))?;
        std::fs::write(&path, data)?;
        Ok(())
    }

    pub fn load_session(&self, workspace_root: &str) -> Result<Option<SessionData>, AppError> {
        let key = workspace_root.trim_end_matches('/').to_string();
        let sessions = self.load_all_sessions();
        Ok(sessions.get(&key).cloned())
    }

    fn load_all_sessions(&self) -> HashMap<String, SessionData> {
        let path = self.sessions_path();
        if !path.exists() {
            return HashMap::new();
        }
        let data = std::fs::read_to_string(&path).unwrap_or_default();
        serde_json::from_str(&data).unwrap_or_default()
    }
}
