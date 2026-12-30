// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! HTTPS GETs for update checks and downloads, through the system's `curl`, so its certificate
//! store applies. Only `https`, also after a redirect. Call from a background thread.

use std::io::{Read as _, Seek as _, Write as _};
use std::process::{Command, Stdio};

use crate::http::HttpError;

/// Downloads `url` into `out`; `progress(done)` returns `false` to stop.
fn get(
    agent: &str,
    url: &str,
    headers: &[&str],
    proxy: Option<&str>,
    out: &mut dyn std::io::Write,
    progress: &mut dyn FnMut(u64) -> bool,
) -> Result<(), HttpError> {
    if !url.starts_with("https://") {
        return Err(HttpError::NotHttps {
            url: url.to_owned(),
        });
    }
    let mut curl = Command::new("/usr/bin/curl");
    curl.args(["--silent", "--show-error", "--location", "--fail"])
        .args(["--proto", "=https", "--proto-redir", "=https"])
        .args([
            "--connect-timeout",
            "20",
            "--speed-limit",
            "1",
            "--speed-time",
            "60",
        ])
        .args([
            "--write-out",
            "%{stderr}\\n%{http_code}",
            "--user-agent",
            agent,
        ]);
    for header in headers {
        curl.args(["--header", header]);
    }
    if let Some(proxy) = proxy {
        curl.args(["--proxy", proxy]);
    }
    let mut child = curl
        .args(["--", url])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| HttpError::System(e.to_string()))?;
    let mut body = child
        .stdout
        .take()
        .ok_or_else(|| HttpError::System("no output".to_owned()))?;
    let mut chunk = vec![0; 64 * 1024];
    let mut done = 0;
    let read = loop {
        match body.read(&mut chunk) {
            Ok(0) => break Ok(()),
            Ok(n) => {
                let part = chunk.get(..n).unwrap_or_default();
                if let Err(e) = out.write_all(part) {
                    break Err(HttpError::Write(e));
                }
                done += part.len() as u64;
                if !progress(done) {
                    break Err(HttpError::Stopped);
                }
            }
            Err(e) => break Err(HttpError::System(e.to_string())),
        }
    };
    if read.is_err() {
        let _ = child.kill();
    }
    let ended = child
        .wait_with_output()
        .map_err(|e| HttpError::System(e.to_string()))?;
    read?;
    if ended.status.success() {
        return Ok(());
    }
    // The message, then the status on its own line.
    let said = String::from_utf8_lossy(&ended.stderr);
    match said
        .trim()
        .lines()
        .last()
        .and_then(|l| l.parse::<u32>().ok())
    {
        Some(status) if status >= 400 => Err(HttpError::Status(status)),
        _ => Err(HttpError::System(
            said.lines().next().unwrap_or("curl failed").to_owned(),
        )),
    }
}

/// GETs `url` and returns the body as text, through `proxy` (`host:port`) when given. `agent` is
/// the User-Agent.
pub fn get_text_via(
    agent: &str,
    url: &str,
    headers: &[&str],
    proxy: Option<&str>,
) -> Result<String, HttpError> {
    let mut body = Vec::new();
    get(agent, url, headers, proxy, &mut body, &mut |_| true)?;
    Ok(String::from_utf8(body)?)
}

/// GETs `url` into `file`, from the start: what an earlier try left is dropped.
/// `progress(done, total)` returns `false` to stop.
pub fn get_resumed_via(
    agent: &str,
    url: &str,
    file: &mut std::fs::File,
    progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
    proxy: Option<&str>,
) -> Result<(), HttpError> {
    file.set_len(0).map_err(HttpError::Write)?;
    file.rewind().map_err(HttpError::Write)?;
    get(agent, url, &[], proxy, file, &mut |done| {
        progress(done, None)
    })?;
    file.flush().map_err(HttpError::Write)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_is_refused() {
        let asked = get_text_via("t", "http://example.invalid/", &[], None);
        assert!(
            matches!(asked, Err(HttpError::NotHttps { .. })),
            "{asked:?}"
        );
    }
}
