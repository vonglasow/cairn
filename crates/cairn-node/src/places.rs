//! What the node reads of its environment.

use std::collections::HashMap;
use std::path::PathBuf;

/// What the node reads of its environment: variables and the data folder.
#[derive(Debug, Clone)]
pub struct Env {
    /// The environment variables.
    pub vars: HashMap<String, String>,
    /// The data folder of the system.
    pub data: PathBuf,
}

impl Env {
    /// The environment of this process.
    pub fn of_system() -> Env {
        Env {
            vars: std::env::vars().collect(),
            data: directories::BaseDirs::new()
                .map(|d| d.data_dir().to_path_buf())
                .unwrap_or_default(),
        }
    }
}
