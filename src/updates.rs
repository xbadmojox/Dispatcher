//! Manual check only. No credentials, remote download URLs or executable downloads.
use semver::Version;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{Win32::Networking::WinHttp::*, core::w};

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

fn newer(current: &str, body: &[u8]) -> Result<Option<String>, ()> {
    let release: Release = serde_json::from_slice(body).map_err(|_| ())?;
    let tag = release.tag_name;
    let version = Version::parse(tag.strip_prefix('v').ok_or(())?).map_err(|_| ())?;
    if release.draft || release.prerelease || !version.pre.is_empty() || !version.build.is_empty() {
        return Err(());
    }
    let installed = Version::parse(current).map_err(|_| ())?;
    Ok((version > installed).then_some(tag))
}

pub fn check() -> Result<Option<String>, ()> {
    newer(env!("CARGO_PKG_VERSION"), &latest()?)
}

pub fn release_url(tag: &str) -> String {
    format!("https://github.com/xbadmojox/Dispatcher/releases/tag/{tag}")
}

struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, ()> {
        if raw.is_null() {
            Err(())
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

fn latest() -> Result<Vec<u8>, ()> {
    let deadline = Instant::now() + Duration::from_secs(20);
    // Synchronous WinHTTP on a dedicated worker. All buffers outlive their calls.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Dispatcher"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 8000) == 0 {
            return Err(());
        }
        let connection = Handle::new(WinHttpConnect(session.0, w!("api.github.com"), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            w!("/repos/xbadmojox/Dispatcher/releases/latest"),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
        ))?;
        let redirects = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const redirects).cast(),
            size_of::<u32>() as u32,
        ) == 0
            || WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(request.0, null_mut()) == 0
        {
            return Err(());
        }
        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut size,
            null_mut(),
        ) == 0
            || status != 200
        {
            return Err(());
        }
        let mut bytes = Vec::new();
        let mut buf = [0u8; 8192];
        while Instant::now() < deadline {
            let mut read = 0;
            if WinHttpReadData(
                request.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut read,
            ) == 0
                || bytes.len() + read as usize > 1024 * 1024
            {
                return Err(());
            }
            if read == 0 {
                return Ok(bytes);
            }
            bytes.extend_from_slice(&buf[..read as usize]);
        }
        Err(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "queries the public GitHub API"]
    fn public_latest_release_is_readable_without_a_token() {
        let body = latest().expect("public release");
        let tag = newer("0.0.0", &body).unwrap().unwrap();
        println!("GitHub {tag}");
    }

    #[test]
    fn stable_github_release_uses_numeric_versions_and_ignores_response_urls() {
        let response =
            br#"{"tag_name":"v0.10.0","draft":false,"prerelease":false,"html_url":"file:///bad"}"#;
        assert_eq!(newer("0.9.9", response), Ok(Some("v0.10.0".into())));
        assert_eq!(newer("0.10.0", response), Ok(None));
        assert_eq!(newer("1.0.0", response), Ok(None));
    }

    #[test]
    fn invalid_or_unpublished_release_is_not_reported_as_up_to_date() {
        for body in [
            "{}",
            r#"{"tag_name":"v0.3.0","draft":true,"prerelease":false}"#,
            r#"{"tag_name":"v0.3.0","draft":false,"prerelease":true}"#,
            r#"{"tag_name":"v0.3.0-rc.1","draft":false,"prerelease":false}"#,
            r#"{"tag_name":"v1.0.0/evil","draft":false,"prerelease":false}"#,
        ] {
            assert!(newer("0.2.3", body.as_bytes()).is_err(), "{body}");
        }
    }
}
