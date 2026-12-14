use std::collections::HashMap;

use parking_lot::{Mutex, RwLock};

use crate::db::Db;
use crate::launcher::RunningInfo;
use crate::settings::Settings;

pub struct AppState {
    pub db: Db,
    pub settings: RwLock<Settings>,
    pub running: Mutex<HashMap<i64, RunningInfo>>,
    pub scanning: Mutex<bool>,
    pub watcher: Mutex<Option<notify_debouncer_mini::Debouncer<notify::RecommendedWatcher>>>,
}
