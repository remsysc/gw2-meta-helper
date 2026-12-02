use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use gw2_meta_helper_core::api_sync::ApiCompletionSnapshot;
use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
};
use windows::core::PCWSTR;

#[derive(Debug, Clone)]
pub struct ApiSyncStatus {
    pub in_flight: bool,
    pub last_synced_at: Option<Instant>,
    pub last_counts: Option<(usize, usize)>,
    pub last_error: Option<String>,
}

#[derive(Default)]
struct ApiSyncMailbox {
    in_flight: bool,
    pending: Option<Result<ApiCompletionSnapshot, String>>,
    last_synced_at: Option<Instant>,
    last_counts: Option<(usize, usize)>,
    last_error: Option<String>,
}

#[derive(Clone, Default)]
pub struct ApiSyncHandle {
    mailbox: Arc<Mutex<ApiSyncMailbox>>,
}

impl ApiSyncHandle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn trigger_sync(&self, api_key: String) {
        let trimmed = api_key.trim().to_string();
        if trimmed.is_empty() {
            return;
        }

        {
            let Ok(mut guard) = self.mailbox.lock() else {
                return;
            };
            if guard.in_flight {
                return;
            }
            guard.in_flight = true;
            guard.last_error = None;
        }

        let mailbox = Arc::clone(&self.mailbox);
        thread::spawn(move || {
            let result = fetch_account_completions(&trimmed);
            if let Ok(mut guard) = mailbox.lock() {
                guard.in_flight = false;
                match &result {
                    Ok(snapshot) => {
                        guard.last_synced_at = Some(Instant::now());
                        guard.last_counts =
                            Some((snapshot.worldbosses.len(), snapshot.mapchests.len()));
                        guard.last_error = None;
                    }
                    Err(err) => {
                        guard.last_error = Some(err.clone());
                    }
                }
                guard.pending = Some(result);
            }
        });
    }

    pub fn take_completed(&self) -> Option<Result<ApiCompletionSnapshot, String>> {
        let Ok(mut guard) = self.mailbox.lock() else {
            return None;
        };
        guard.pending.take()
    }

    pub fn status(&self) -> ApiSyncStatus {
        let Ok(guard) = self.mailbox.lock() else {
            return ApiSyncStatus {
                in_flight: false,
                last_synced_at: None,
                last_counts: None,
                last_error: None,
            };
        };
        ApiSyncStatus {
            in_flight: guard.in_flight,
            last_synced_at: guard.last_synced_at,
            last_counts: guard.last_counts,
            last_error: guard.last_error.clone(),
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fetch_account_completions(api_key: &str) -> Result<ApiCompletionSnapshot, String> {
    let worldbosses = fetch_json_list("/v2/account/worldbosses", api_key)?;
    let mapchests = fetch_json_list("/v2/account/mapchests", api_key)?;
    Ok(ApiCompletionSnapshot {
        worldbosses,
        mapchests,
    })
}

fn fetch_json_list(path: &str, api_key: &str) -> Result<Vec<String>, String> {
    let body = https_get("api.guildwars2.com", path, api_key)?;
    serde_json::from_slice::<Vec<String>>(&body)
        .map_err(|err| format!("Failed to parse {path}: {err}"))
}

struct WinHttpGuard(*mut c_void);

impl Drop for WinHttpGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn https_get(host: &str, path: &str, api_key: &str) -> Result<Vec<u8>, String> {
    let agent_w = to_wide_null("gw2-meta-helper");
    let host_w = to_wide_null(host);
    let verb_w = to_wide_null("GET");
    let path_w = to_wide_null(path);
    let headers_w: Vec<u16> = format!("Authorization: Bearer {api_key}\r\n")
        .encode_utf16()
        .collect();

    unsafe {
        let session = WinHttpOpen(
            PCWSTR(agent_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let _session_guard = WinHttpGuard(session);

        let connect = WinHttpConnect(
            session,
            PCWSTR(host_w.as_ptr()),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        );
        if connect.is_null() {
            return Err("WinHttpConnect failed".to_string());
        }
        let _connect_guard = WinHttpGuard(connect);

        let request = WinHttpOpenRequest(
            connect,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let _request_guard = WinHttpGuard(request);

        WinHttpSendRequest(request, Some(&headers_w), None, 0, 0, 0)
            .map_err(|err| format!("Request failed: {err}"))?;
        WinHttpReceiveResponse(request, std::ptr::null_mut())
            .map_err(|err| format!("Response failed: {err}"))?;

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let mut header_index: u32 = 0;
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status_code as *mut u32).cast::<c_void>()),
            &mut status_len,
            &mut header_index,
        )
        .map_err(|err| format!("Query status failed: {err}"))?;

        let mut body = Vec::new();
        loop {
            let mut available: u32 = 0;
            WinHttpQueryDataAvailable(request, &mut available)
                .map_err(|err| format!("Query data failed: {err}"))?;
            if available == 0 {
                break;
            }
            let mut chunk = vec![0_u8; available as usize];
            let mut read: u32 = 0;
            WinHttpReadData(
                request,
                chunk.as_mut_ptr().cast::<c_void>(),
                available,
                &mut read,
            )
            .map_err(|err| format!("Read data failed: {err}"))?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }

        if status_code == 401 || status_code == 403 {
            return Err("Invalid API key or missing 'progression' permission".to_string());
        }
        if !(200..300).contains(&status_code) {
            return Err(format!("GW2 API returned HTTP {status_code}"));
        }

        Ok(body)
    }
}
