// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Remembered passwords in the login Keychain: one generic password per location, its service
//! the same name Windows' Credential Manager uses (`Arke:<scheme>://<user>@<host>:<port>`).

use arke_core::remote::RemoteUrl;
use arke_remote::creds::{SecretStore, target_name};
use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};

/// `errSecItemNotFound`: nothing is saved.
const NOT_FOUND: i32 = -25300;

/// The login Keychain.
pub struct Keychain;

impl SecretStore for Keychain {
    fn load(&self, url: &RemoteUrl) -> Option<String> {
        let user = url.user.as_deref()?;
        match get_generic_password(&target_name(url), user) {
            Ok(secret) => String::from_utf8(secret).ok(),
            Err(err) => {
                if err.code() != NOT_FOUND {
                    log::info!("keychain: no saved password read for {}: {err}", url.host);
                }
                None
            }
        }
    }

    fn save(&self, url: &RemoteUrl, secret: &str) {
        let Some(user) = url.user.as_deref() else {
            return;
        };
        if let Err(err) = set_generic_password(&target_name(url), user, secret.as_bytes()) {
            log::warn!("keychain did not save the password for {}: {err}", url.host);
        }
    }

    fn forget(&self, url: &RemoteUrl) {
        let Some(user) = url.user.as_deref() else {
            return;
        };
        match delete_generic_password(&target_name(url), user) {
            Err(err) if err.code() != NOT_FOUND => log::warn!(
                "keychain did not delete the password for {}: {err}",
                url.host
            ),
            _ => {}
        }
    }
}
