// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The user's Templates folder on Linux; what is in it is read as on macOS
//! (`unix/templates.rs`).

use std::path::{Path, PathBuf};

pub use crate::unix::templates::{fill, types};

use super::user_dirs::{UserDir, user_dir};

/// Where the templates are: `XDG_TEMPLATES_DIR`, `None` when it is turned off (set to the home
/// folder).
pub fn templates_dir(home: &Path, config: &Path) -> Option<PathBuf> {
    user_dir(UserDir::Templates, home, config)
}
