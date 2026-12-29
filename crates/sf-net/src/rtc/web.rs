#![allow(unsafe_code)]

use std::ffi::{CString, c_char, c_int};

use super::core::{BackendCommand, BackendEvent, CHANNEL_ID, FAST_CHANNEL_ID};
use super::records::{HandleTable, PeerHandles, WebRecord, parse_record, translate_record};
use super::transport::Backend;
use crate::signaling::{CHANNEL_LABEL, FAST_CHANNEL_LABEL};

unsafe extern "C" {
    fn sf_ws_open(url: *const c_char) -> c_int;
    fn sf_ws_send_text(ws: c_int, text: *const c_char) -> c_int;
    fn sf_ws_close(ws: c_int) -> c_int;
    fn sf_pc_create(config_json: *const c_char) -> c_int;
    fn sf_pc_create_channel(
        pc: c_int,
        label: *const c_char,
        ordered: c_int,
        max_retransmits: c_int,
        negotiated_id: c_int,
    ) -> c_int;
    fn sf_pc_create_offer(pc: c_int, gather_timeout_ms: c_int) -> c_int;
    fn sf_pc_accept_offer(pc: c_int, offer_json: *const c_char, gather_timeout_ms: c_int) -> c_int;
    fn sf_pc_accept_answer(pc: c_int, answer_json: *const c_char) -> c_int;
    fn sf_dc_send(dc: c_int, data: *const u8, length: c_int) -> c_int;
    fn sf_pc_close(pc: c_int) -> c_int;
    fn sf_net_poll(buffer: *mut u8, capacity: c_int) -> c_int;
    fn emscripten_get_now() -> f64;
}

const INITIAL_POLL_BUFFER: usize = 4096;

pub struct WebBackend {
    ws: Option<c_int>,
    table: HandleTable,
    pending: Vec<BackendEvent>,
    buffer: Vec<u8>,
}

impl WebBackend {
    pub fn new() -> WebBackend {
        WebBackend {
            ws: None,
            table: HandleTable::new(),
            pending: Vec::new(),
            buffer: vec![0; INITIAL_POLL_BUFFER],
        }
    }

    fn fail(&mut self, conn: u32, reason: &str) {
        self.pending.push(BackendEvent::PeerFailed {
            conn,
            reason: reason.to_owned(),
        });
    }

    fn create_peer(&mut self, conn: u32, ice: &[String]) {
        let servers: Vec<serde_json::Value> = ice
            .iter()
            .map(|url| serde_json::json!({ "urls": url }))
            .collect();
        let config = serde_json::Value::Array(servers).to_string();
        let (Ok(config), Ok(label), Ok(fast_label)) = (
            CString::new(config),
            CString::new(CHANNEL_LABEL),
            CString::new(FAST_CHANNEL_LABEL),
        ) else {
            self.fail(conn, "configuration WebRTC invalide");
            return;
        };
        let pc = unsafe { sf_pc_create(config.as_ptr()) };
        if pc <= 0 {
            self.fail(conn, "création de la connexion WebRTC impossible");
            return;
        }
        let dc = unsafe { sf_pc_create_channel(pc, label.as_ptr(), 1, -1, CHANNEL_ID as c_int) };
        let fast = unsafe {
            sf_pc_create_channel(pc, fast_label.as_ptr(), 0, 0, FAST_CHANNEL_ID as c_int)
        };
        if dc <= 0 || fast <= 0 {
            unsafe { sf_pc_close(pc) };
            self.fail(conn, "création du canal WebRTC impossible");
            return;
        }
        self.table.insert(conn, PeerHandles { pc, dc, fast });
    }

    fn with_peer(&mut self, conn: u32, action: impl FnOnce(c_int) -> c_int) {
        let Some(PeerHandles { pc, .. }) = self.table.handles(conn) else {
            return;
        };
        if action(pc) < 0 {
            self.fail(conn, "négociation WebRTC impossible");
        }
    }

    fn description_json(kind: &str, sdp: &str) -> Option<CString> {
        CString::new(serde_json::json!({ "type": kind, "sdp": sdp }).to_string()).ok()
    }
}

impl Default for WebBackend {
    fn default() -> WebBackend {
        WebBackend::new()
    }
}

impl Backend for WebBackend {
    fn execute(&mut self, command: BackendCommand) {
        match command {
            BackendCommand::OpenSocket { url } => {
                let handle = CString::new(url)
                    .ok()
                    .map(|url| unsafe { sf_ws_open(url.as_ptr()) })
                    .unwrap_or(-1);
                if handle > 0 {
                    self.ws = Some(handle);
                } else {
                    self.pending
                        .push(BackendEvent::SocketClosed("adresse invalide".to_owned()));
                }
            }
            BackendCommand::SendText { text } => {
                if let (Some(ws), Ok(text)) = (self.ws, CString::new(text)) {
                    unsafe { sf_ws_send_text(ws, text.as_ptr()) };
                }
            }
            BackendCommand::CloseSocket => {
                if let Some(ws) = self.ws.take() {
                    unsafe { sf_ws_close(ws) };
                }
            }
            BackendCommand::CreatePeer { conn, ice } => self.create_peer(conn, &ice),
            BackendCommand::CreateOffer {
                conn,
                gather_timeout_ms,
            } => self.with_peer(conn, |pc| unsafe {
                sf_pc_create_offer(pc, gather_timeout_ms as c_int)
            }),
            BackendCommand::AcceptOffer {
                conn,
                offer_sdp,
                gather_timeout_ms,
            } => match Self::description_json("offer", &offer_sdp) {
                Some(json) => self.with_peer(conn, |pc| unsafe {
                    sf_pc_accept_offer(pc, json.as_ptr(), gather_timeout_ms as c_int)
                }),
                None => self.fail(conn, "offre WebRTC invalide"),
            },
            BackendCommand::AcceptAnswer { conn, answer_sdp } => {
                match Self::description_json("answer", &answer_sdp) {
                    Some(json) => {
                        self.with_peer(conn, |pc| unsafe { sf_pc_accept_answer(pc, json.as_ptr()) })
                    }
                    None => self.fail(conn, "réponse WebRTC invalide"),
                }
            }
            BackendCommand::SendBytes { conn, bytes } => {
                if let Some(PeerHandles { dc, .. }) = self.table.handles(conn) {
                    unsafe { sf_dc_send(dc, bytes.as_ptr(), bytes.len() as c_int) };
                }
            }
            BackendCommand::SendFast { conn, bytes } => {
                if let Some(PeerHandles { fast, .. }) = self.table.handles(conn) {
                    unsafe { sf_dc_send(fast, bytes.as_ptr(), bytes.len() as c_int) };
                }
            }
            BackendCommand::ClosePeer { conn } => {
                if let Some(PeerHandles { pc, .. }) = self.table.release(conn) {
                    unsafe { sf_pc_close(pc) };
                }
            }
        }
    }

    fn poll(&mut self, out: &mut Vec<BackendEvent>) {
        out.append(&mut self.pending);
        loop {
            let capacity = self.buffer.len();
            let written = unsafe { sf_net_poll(self.buffer.as_mut_ptr(), capacity as c_int) };
            if written <= 0 {
                break;
            }
            let written = written as usize;
            if written > capacity {
                self.buffer.resize(written, 0);
                continue;
            }
            let Some(record) = parse_record(&self.buffer[..written]) else {
                continue;
            };
            if let WebRecord::WsClose { ws, .. } = &record
                && self.ws == Some(*ws)
            {
                self.ws = None;
            }
            if let Some(event) = translate_record(record, self.ws, &self.table) {
                out.push(event);
            }
        }
    }

    fn now_ms(&self) -> u64 {
        unsafe { emscripten_get_now() as u64 }
    }
}
