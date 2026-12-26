use std::collections::HashMap;

use sf_net::{BackendCommand, BackendEvent};

pub struct Hub {
    inboxes: Vec<Vec<BackendEvent>>,
    ids: Vec<Option<String>>,
    links: HashMap<(usize, u32), (usize, u32)>,
}

fn query_id(url: &str) -> String {
    let query = url.split_once('?').map(|(_, query)| query).unwrap_or("");
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix("id="))
        .unwrap_or("")
        .to_string()
}

fn fake_description(node: usize, conn: u32) -> String {
    format!("v=0\r\no={node} {conn}\r\ns=-\r\n")
}

fn origin(sdp: &str) -> (usize, u32) {
    let line = sdp
        .lines()
        .find_map(|line| line.strip_prefix("o="))
        .expect("fake sdp origin");
    let (node, conn) = line.split_once(' ').expect("fake sdp origin fields");
    (node.parse().expect("node"), conn.parse().expect("conn"))
}

impl Hub {
    pub fn new(nodes: usize) -> Hub {
        Hub {
            inboxes: vec![Vec::new(); nodes],
            ids: vec![None; nodes],
            links: HashMap::new(),
        }
    }

    pub fn take(&mut self, node: usize) -> Vec<BackendEvent> {
        std::mem::take(&mut self.inboxes[node])
    }

    fn node_of(&self, id: &str) -> Option<usize> {
        self.ids
            .iter()
            .position(|known| known.as_deref() == Some(id))
    }

    fn relay(&mut self, node: usize, text: &str) {
        let Ok(mut frame) = serde_json::from_str::<serde_json::Value>(text) else {
            return;
        };
        let kind = frame["type"].as_str().unwrap_or("").to_string();
        if kind != "OFFER" && kind != "ANSWER" {
            return;
        }
        let destination = frame["dst"].as_str().unwrap_or("").to_string();
        let source = self.ids[node].clone().unwrap_or_default();
        match self.node_of(&destination) {
            Some(target) => {
                frame["src"] = serde_json::Value::String(source);
                self.inboxes[target].push(BackendEvent::SocketText(frame.to_string()));
            }
            None => {
                let expire = serde_json::json!({"type": "EXPIRE", "src": destination});
                self.inboxes[node].push(BackendEvent::SocketText(expire.to_string()));
            }
        }
    }

    pub fn execute(&mut self, node: usize, command: BackendCommand) {
        match command {
            BackendCommand::OpenSocket { url } => {
                self.ids[node] = Some(query_id(&url));
                self.inboxes[node].push(BackendEvent::SocketOpen);
                self.inboxes[node].push(BackendEvent::SocketText(
                    serde_json::json!({"type": "OPEN"}).to_string(),
                ));
            }
            BackendCommand::SendText { text } => self.relay(node, &text),
            BackendCommand::CloseSocket => {
                self.ids[node] = None;
                self.inboxes[node].push(BackendEvent::SocketClosed("closed".to_string()));
            }
            BackendCommand::CreatePeer { .. } => {}
            BackendCommand::CreateOffer { conn, .. } => {
                self.inboxes[node].push(BackendEvent::Description {
                    conn,
                    sdp: fake_description(node, conn),
                });
            }
            BackendCommand::AcceptOffer {
                conn, offer_sdp, ..
            } => {
                let remote = origin(&offer_sdp);
                self.links.insert((node, conn), remote);
                self.links.insert(remote, (node, conn));
                self.inboxes[node].push(BackendEvent::Description {
                    conn,
                    sdp: fake_description(node, conn),
                });
            }
            BackendCommand::AcceptAnswer { conn, .. } => {
                if let Some(&(remote_node, remote_conn)) = self.links.get(&(node, conn)) {
                    self.inboxes[remote_node].push(BackendEvent::ChannelOpen { conn: remote_conn });
                    self.inboxes[node].push(BackendEvent::ChannelOpen { conn });
                }
            }
            BackendCommand::SendBytes { conn, bytes } => {
                if let Some(&(remote_node, remote_conn)) = self.links.get(&(node, conn)) {
                    self.inboxes[remote_node].push(BackendEvent::ChannelBytes {
                        conn: remote_conn,
                        bytes,
                    });
                }
            }
            BackendCommand::SendFast { conn, bytes } => {
                if let Some(&(remote_node, remote_conn)) = self.links.get(&(node, conn)) {
                    self.inboxes[remote_node].push(BackendEvent::FastBytes {
                        conn: remote_conn,
                        bytes,
                    });
                }
            }
            BackendCommand::ClosePeer { conn } => {
                if let Some((remote_node, remote_conn)) = self.links.remove(&(node, conn)) {
                    self.links.remove(&(remote_node, remote_conn));
                    self.inboxes[remote_node]
                        .push(BackendEvent::ChannelClosed { conn: remote_conn });
                }
            }
        }
    }
}
