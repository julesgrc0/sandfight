use super::{kind, label};
use crate::engine::Target;
use sf_net::{SignalingClient, SignalingServer};

pub fn target() -> Target {
    Target {
        name: "signal-client",
        corpus,
        run,
    }
}

fn corpus() -> Vec<Vec<u8>> {
    let offer = |kind: &str| {
        format!(
            r#"{{"type":"{}","src":"pair","payload":{{"sdp":{{"type":"{}","sdp":"v=0"}},"connectionId":"c1","metadata":{{"v":1,"name":"Jules"}}}}}}"#,
            kind.to_uppercase(),
            kind
        )
    };
    [
        r#"{"type":"OPEN"}"#.to_string(),
        r#"{"type":"ID-TAKEN","payload":{"msg":"ID is taken"}}"#.to_string(),
        r#"{"type":"ERROR","payload":{"msg":"erreur"}}"#.to_string(),
        r#"{"type":"INVALID-ID","payload":{"msg":"id"}}"#.to_string(),
        r#"{"type":"EXPIRE","src":"pair"}"#.to_string(),
        r#"{"type":"HEARTBEAT"}"#.to_string(),
        offer("offer"),
        offer("answer"),
        "[]".to_string(),
        "null".to_string(),
    ]
    .iter()
    .map(|text| text.as_bytes().to_vec())
    .collect()
}

fn run(input: &[u8]) -> u64 {
    let mut client = SignalingClient::new(
        SignalingServer::public_cloud(),
        "hote".to_string(),
        "jeton".to_string(),
    );
    let mut trace = String::new();
    for part in input.split(|byte| *byte == 0).take(64) {
        for event in client.on_text(&String::from_utf8_lossy(part)) {
            let step = kind(&event);
            if !trace.ends_with(&step) && trace.len() < 200 {
                trace.push_str(&step);
                trace.push(',');
            }
        }
    }
    let _ = client.heartbeat_due(1_000_000);
    trace.push_str(&kind(client.state()));
    label(&trace)
}
