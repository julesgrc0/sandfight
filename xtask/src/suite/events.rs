use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Debug, Default, PartialEq)]
pub struct Events {
    pub seconds: BTreeMap<String, f64>,
    pub passed: u32,
    pub ignored: u32,
    pub failures: Vec<Failure>,
    pub succeeded: bool,
}

#[derive(Debug, PartialEq)]
pub struct Failure {
    pub test: String,
    pub output: String,
}

pub fn parse(stdout: &str) -> Events {
    let mut events = Events::default();
    let messages = stdout
        .lines()
        .filter(|line| line.starts_with('{'))
        .filter_map(|line| serde_json::from_str::<Value>(line).ok());
    for message in messages {
        match (message["type"].as_str(), message["event"].as_str()) {
            (Some("suite"), Some("ok")) => events.succeeded = true,
            (Some("test"), Some(event)) => events.record_test(event, &message),
            _ => {}
        }
    }
    events
}

impl Events {
    fn record_test(&mut self, event: &str, message: &Value) {
        let name = message["name"].as_str().unwrap_or_default();
        match event {
            "ok" => self.passed += 1,
            "ignored" => self.ignored += 1,
            "failed" => self.failures.push(Failure {
                test: name.into(),
                output: ["stdout", "message"]
                    .iter()
                    .filter_map(|field| message[*field].as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
            }),
            _ => return,
        }
        if let Some(seconds) = message["exec_time"].as_f64() {
            self.seconds.insert(name.into(), seconds);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: &str = r#"{ "type": "suite", "event": "started", "test_count": 3 }
INFO: raylib parle sur la sortie standard
{ "type": "test", "name": "skipped", "event": "ignored" }
{ "type": "test", "name": "green", "event": "ok", "exec_time": 0.25 }
{ "type": "test", "name": "red", "event": "failed", "exec_time": 1.5, "stdout": "left: 1\n" }
{ "type": "suite", "event": "failed", "passed": 1, "failed": 1, "ignored": 1, "measured": 0, "filtered_out": 0, "exec_time": 1.8 }"#;

    #[test]
    fn durations_counts_and_failures_are_read() {
        let events = parse(RUN);
        assert_eq!(events.seconds["green"], 0.25);
        assert_eq!(events.seconds["red"], 1.5);
        assert_eq!((events.passed, events.ignored), (1, 1));
        assert_eq!(
            events.failures,
            [Failure {
                test: "red".into(),
                output: "left: 1\n".into()
            }]
        );
        assert!(!events.succeeded);
    }

    #[test]
    fn a_missing_panic_is_explained() {
        let events = parse(
            r#"{ "type": "test", "name": "red", "event": "failed", "exec_time": 0.1, "message": "test did not panic as expected" }"#,
        );
        assert_eq!(events.failures[0].output, "test did not panic as expected");
    }

    #[test]
    fn a_run_without_a_final_verdict_is_a_failure() {
        let interrupted = RUN.lines().take(4).collect::<Vec<_>>().join("\n");
        assert!(!parse(&interrupted).succeeded);
        assert!(!parse("").succeeded);
        assert!(
            parse(r#"{ "type": "suite", "event": "ok", "passed": 0, "failed": 0, "ignored": 0 }"#)
                .succeeded
        );
    }
}
