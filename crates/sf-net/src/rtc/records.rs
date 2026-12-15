use super::core::{BackendEvent, ConnId};

const HEADER_LEN: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebRecord {
    WsOpen {
        ws: i32,
    },
    WsMessage {
        ws: i32,
        binary: bool,
        bytes: Vec<u8>,
    },
    WsClose {
        ws: i32,
        code: i32,
        reason: String,
    },
    WsError {
        ws: i32,
    },
    PcDescription {
        pc: i32,
        kind: u8,
        timed_out: bool,
        json: String,
    },
    PcState {
        pc: i32,
        state: i32,
        name: String,
    },
    PcError {
        pc: i32,
        message: String,
    },
    DcIncoming {
        dc: i32,
        pc: i32,
        label: String,
    },
    DcOpen {
        dc: i32,
        pc: i32,
    },
    DcMessage {
        dc: i32,
        binary: bool,
        bytes: Vec<u8>,
    },
    DcClose {
        dc: i32,
        pc: i32,
    },
    DcError {
        dc: i32,
        pc: i32,
        message: String,
    },
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

pub fn parse_record(bytes: &[u8]) -> Option<WebRecord> {
    if bytes.len() < HEADER_LEN + 1 {
        return None;
    }
    let kind = read_u32(bytes, 0);
    let handle = read_u32(bytes, 4) as i32;
    let value = read_u32(bytes, 8) as i32;
    let length = read_u32(bytes, 12) as usize;
    if bytes.len() != HEADER_LEN + length + 1 {
        return None;
    }
    let payload = &bytes[HEADER_LEN..HEADER_LEN + length];
    let text = || String::from_utf8_lossy(payload).into_owned();
    let record = match kind {
        1 => WebRecord::WsOpen { ws: handle },
        2 => WebRecord::WsMessage {
            ws: handle,
            binary: value == 1,
            bytes: payload.to_vec(),
        },
        3 => WebRecord::WsClose {
            ws: handle,
            code: value,
            reason: text(),
        },
        4 => WebRecord::WsError { ws: handle },
        5 => WebRecord::PcDescription {
            pc: handle,
            kind: (value & 3) as u8,
            timed_out: value & 4 != 0,
            json: text(),
        },
        6 => WebRecord::PcState {
            pc: handle,
            state: value,
            name: text(),
        },
        7 => WebRecord::PcError {
            pc: handle,
            message: text(),
        },
        8 => WebRecord::DcIncoming {
            dc: handle,
            pc: value,
            label: text(),
        },
        9 => WebRecord::DcOpen {
            dc: handle,
            pc: value,
        },
        10 => WebRecord::DcMessage {
            dc: handle,
            binary: value == 1,
            bytes: payload.to_vec(),
        },
        11 => WebRecord::DcClose {
            dc: handle,
            pc: value,
        },
        12 => WebRecord::DcError {
            dc: handle,
            pc: value,
            message: text(),
        },
        _ => return None,
    };
    Some(record)
}

#[derive(Default)]
pub struct HandleTable {
    entries: Vec<(ConnId, i32, i32)>,
}

impl HandleTable {
    pub fn new() -> HandleTable {
        HandleTable::default()
    }

    pub fn insert(&mut self, conn: ConnId, pc: i32, dc: i32) {
        self.release(conn);
        self.entries.push((conn, pc, dc));
    }

    pub fn release(&mut self, conn: ConnId) -> Option<(i32, i32)> {
        let index = self.entries.iter().position(|entry| entry.0 == conn)?;
        let (_, pc, dc) = self.entries.remove(index);
        Some((pc, dc))
    }

    pub fn handles(&self, conn: ConnId) -> Option<(i32, i32)> {
        self.entries
            .iter()
            .find(|entry| entry.0 == conn)
            .map(|entry| (entry.1, entry.2))
    }

    pub fn conn_of_pc(&self, pc: i32) -> Option<ConnId> {
        self.entries
            .iter()
            .find(|entry| entry.1 == pc)
            .map(|entry| entry.0)
    }

    pub fn conn_of_dc(&self, dc: i32) -> Option<ConnId> {
        self.entries
            .iter()
            .find(|entry| entry.2 == dc)
            .map(|entry| entry.0)
    }
}

fn description_sdp(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    value.get("sdp")?.as_str().map(str::to_owned)
}

pub fn translate_record(
    record: WebRecord,
    ws: Option<i32>,
    table: &HandleTable,
) -> Option<BackendEvent> {
    let is_socket = |handle: i32| ws == Some(handle);
    match record {
        WebRecord::WsOpen { ws } if is_socket(ws) => Some(BackendEvent::SocketOpen),
        WebRecord::WsMessage {
            ws,
            binary: false,
            bytes,
        } if is_socket(ws) => Some(BackendEvent::SocketText(
            String::from_utf8_lossy(&bytes).into_owned(),
        )),
        WebRecord::WsClose { ws, reason, .. } if is_socket(ws) => {
            Some(BackendEvent::SocketClosed(reason))
        }
        WebRecord::PcDescription { pc, json, .. } => {
            let conn = table.conn_of_pc(pc)?;
            let sdp = description_sdp(&json)?;
            Some(BackendEvent::Description { conn, sdp })
        }
        WebRecord::PcState { pc, state: 4, .. } => {
            let conn = table.conn_of_pc(pc)?;
            Some(BackendEvent::PeerFailed {
                conn,
                reason: "connexion WebRTC échouée".to_owned(),
            })
        }
        WebRecord::PcError { pc, message } => {
            let conn = table.conn_of_pc(pc)?;
            Some(BackendEvent::PeerFailed {
                conn,
                reason: message,
            })
        }
        WebRecord::DcOpen { dc, .. } => {
            let conn = table.conn_of_dc(dc)?;
            Some(BackendEvent::ChannelOpen { conn })
        }
        WebRecord::DcMessage {
            dc,
            binary: true,
            bytes,
        } => {
            let conn = table.conn_of_dc(dc)?;
            Some(BackendEvent::ChannelBytes { conn, bytes })
        }
        WebRecord::DcClose { dc, .. } => {
            let conn = table.conn_of_dc(dc)?;
            Some(BackendEvent::ChannelClosed { conn })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: u32, handle: u32, value: i32, payload: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&kind.to_le_bytes());
        bytes.extend_from_slice(&handle.to_le_bytes());
        bytes.extend_from_slice(&value.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(payload);
        bytes.push(0);
        bytes
    }

    #[test]
    fn parses_every_record_kind() {
        let cases = [
            (record(1, 3, 0, b""), WebRecord::WsOpen { ws: 3 }),
            (
                record(2, 3, 0, b"hi"),
                WebRecord::WsMessage {
                    ws: 3,
                    binary: false,
                    bytes: b"hi".to_vec(),
                },
            ),
            (
                record(3, 3, 1000, b"bye"),
                WebRecord::WsClose {
                    ws: 3,
                    code: 1000,
                    reason: "bye".to_owned(),
                },
            ),
            (record(4, 3, 0, b""), WebRecord::WsError { ws: 3 }),
            (
                record(5, 4, 5, b"{}"),
                WebRecord::PcDescription {
                    pc: 4,
                    kind: 1,
                    timed_out: true,
                    json: "{}".to_owned(),
                },
            ),
            (
                record(6, 4, 4, b"failed"),
                WebRecord::PcState {
                    pc: 4,
                    state: 4,
                    name: "failed".to_owned(),
                },
            ),
            (
                record(7, 4, 0, b"oops"),
                WebRecord::PcError {
                    pc: 4,
                    message: "oops".to_owned(),
                },
            ),
            (
                record(8, 5, 4, b"events"),
                WebRecord::DcIncoming {
                    dc: 5,
                    pc: 4,
                    label: "events".to_owned(),
                },
            ),
            (record(9, 5, 4, b""), WebRecord::DcOpen { dc: 5, pc: 4 }),
            (
                record(10, 5, 1, &[1, 2, 3]),
                WebRecord::DcMessage {
                    dc: 5,
                    binary: true,
                    bytes: vec![1, 2, 3],
                },
            ),
            (record(11, 5, 4, b""), WebRecord::DcClose { dc: 5, pc: 4 }),
            (
                record(12, 5, 4, b"bad"),
                WebRecord::DcError {
                    dc: 5,
                    pc: 4,
                    message: "bad".to_owned(),
                },
            ),
        ];
        for (bytes, expected) in cases {
            assert_eq!(parse_record(&bytes), Some(expected));
        }
    }

    #[test]
    fn rejects_truncated_records() {
        let full = record(2, 3, 0, b"hello");
        for cut in 0..full.len() {
            assert_eq!(parse_record(&full[..cut]), None);
        }
        let mut longer = full.clone();
        longer.push(0);
        assert_eq!(parse_record(&longer), None);
        assert_eq!(parse_record(&record(99, 1, 0, b"")), None);
    }

    #[test]
    fn stale_web_events_are_ignored() {
        let mut table = HandleTable::new();
        table.insert(7, 10, 11);
        assert_eq!(table.conn_of_pc(10), Some(7));
        assert_eq!(table.conn_of_dc(11), Some(7));
        assert_eq!(table.conn_of_pc(99), None);
        assert_eq!(table.conn_of_dc(99), None);

        let open = WebRecord::DcOpen { dc: 11, pc: 10 };
        assert_eq!(
            translate_record(open.clone(), None, &table),
            Some(BackendEvent::ChannelOpen { conn: 7 })
        );
        assert_eq!(table.release(7), Some((10, 11)));
        assert_eq!(table.release(7), None);
        assert_eq!(table.conn_of_dc(11), None);
        assert_eq!(translate_record(open, None, &table), None);

        let stale = [
            WebRecord::DcMessage {
                dc: 11,
                binary: true,
                bytes: vec![1],
            },
            WebRecord::DcClose { dc: 11, pc: 10 },
            WebRecord::PcError {
                pc: 10,
                message: "x".to_owned(),
            },
            WebRecord::PcState {
                pc: 10,
                state: 4,
                name: "failed".to_owned(),
            },
            WebRecord::WsOpen { ws: 1 },
            WebRecord::WsClose {
                ws: 1,
                code: 1000,
                reason: String::new(),
            },
        ];
        for record in stale {
            assert_eq!(translate_record(record, None, &table), None);
        }
    }

    #[test]
    fn descriptions_and_socket_text_are_translated() {
        let mut table = HandleTable::new();
        table.insert(2, 10, 11);
        let json = r#"{"type":"offer","sdp":"v=0"}"#.to_owned();
        assert_eq!(
            translate_record(
                WebRecord::PcDescription {
                    pc: 10,
                    kind: 1,
                    timed_out: false,
                    json
                },
                Some(1),
                &table
            ),
            Some(BackendEvent::Description {
                conn: 2,
                sdp: "v=0".to_owned()
            })
        );
        assert_eq!(
            translate_record(
                WebRecord::WsMessage {
                    ws: 1,
                    binary: false,
                    bytes: b"[]".to_vec()
                },
                Some(1),
                &table
            ),
            Some(BackendEvent::SocketText("[]".to_owned()))
        );
    }
}
