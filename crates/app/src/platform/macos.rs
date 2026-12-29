// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! macOS: the first part of the port. File operations (`file_ops.rs`, shared with Linux), and
//! the shell (`macos/shell.rs`): opening, the Trash, the clipboard and places. What isn't ported
//! yet is passed on from `unported.rs`.

use super::file_ops;
pub(crate) mod shell;
pub(crate) mod sys;

pub(crate) use super::unported::{SharedTexture, VirtualDrop, http, takeover, tray};
pub(crate) use shell::SystemShell;
