use crate::{CodeError, RoomCode};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinLink {
    pub code: RoomCode,
    pub signaling: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("lien vide")]
    Empty,
    #[error("format de lien inconnu")]
    UnknownFormat,
    #[error(transparent)]
    Code(#[from] CodeError),
    #[error("serveur invalide : {0}")]
    BadServer(String),
}

fn strip_prefix_ignore_case<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let head = input.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &input[prefix.len()..])
}

fn parameter<'a>(parameters: &'a str, name: &str) -> Option<&'a str> {
    parameters
        .split('&')
        .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
}

fn validate_server(server: &str) -> Result<String, LinkError> {
    let bad = || LinkError::BadServer(server.to_string());
    let without_scheme = server
        .strip_prefix("wss://")
        .or_else(|| server.strip_prefix("ws://"))
        .unwrap_or(server);
    let (host, port) = match without_scheme.rsplit_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (without_scheme, None),
    };
    let host_is_valid = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if !host_is_valid {
        return Err(bad());
    }
    if let Some(port) = port {
        let digits_only = !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit());
        match port.parse::<u16>() {
            Ok(value) if digits_only && value != 0 => {}
            _ => return Err(bad()),
        }
    }
    Ok(server.to_string())
}

fn optional_server(parameters: &str) -> Result<Option<String>, LinkError> {
    parameter(parameters, "s").map(validate_server).transpose()
}

fn parse_sf_link(rest: &str) -> Result<JoinLink, LinkError> {
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let code_text = strip_prefix_ignore_case(path, "join/").ok_or(LinkError::UnknownFormat)?;
    let code = RoomCode::parse(code_text.trim_end_matches('/'))?;
    Ok(JoinLink {
        code,
        signaling: optional_server(query)?,
    })
}

fn parse_web_link(rest: &str) -> Result<JoinLink, LinkError> {
    let (_, fragment) = rest.split_once('#').ok_or(LinkError::UnknownFormat)?;
    let code_text = parameter(fragment, "join").ok_or(LinkError::UnknownFormat)?;
    Ok(JoinLink {
        code: RoomCode::parse(code_text)?,
        signaling: optional_server(fragment)?,
    })
}

impl JoinLink {
    pub fn parse(input: &str) -> Result<JoinLink, LinkError> {
        let input = input.trim();
        if input.is_empty() {
            return Err(LinkError::Empty);
        }
        if let Some(rest) = strip_prefix_ignore_case(input, "sf://") {
            return parse_sf_link(rest);
        }
        let web_rest = strip_prefix_ignore_case(input, "https://")
            .or_else(|| strip_prefix_ignore_case(input, "http://"));
        if let Some(rest) = web_rest {
            return parse_web_link(rest);
        }
        Ok(JoinLink {
            code: RoomCode::parse(input)?,
            signaling: None,
        })
    }

    pub fn to_sf_url(&self) -> String {
        match &self.signaling {
            Some(server) => format!("sf://join/{}?s={server}", self.code.as_str()),
            None => format!("sf://join/{}", self.code.as_str()),
        }
    }

    pub fn to_web_url(&self, base: &str) -> String {
        match &self.signaling {
            Some(server) => format!("{base}#join={}&s={server}", self.code.as_str()),
            None => format!("{base}#join={}", self.code.as_str()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CodeError, RoomCode};
    use proptest::prelude::*;

    fn code() -> RoomCode {
        RoomCode::parse("K7Q2PX").unwrap()
    }

    #[test]
    fn links_parse() {
        let accepted = [
            ("sf://join/K7Q2PX", None),
            ("SF://JOIN/k7q2px/", None),
            (
                "sf://join/K7Q2PX?s=signal.example.org:9000",
                Some("signal.example.org:9000"),
            ),
            (
                "sf://join/K7Q2PX?s=wss://signal.example.org",
                Some("wss://signal.example.org"),
            ),
            ("https://play.example.org/sandfight/#join=K7Q2PX", None),
            (
                "https://play.example.org/#join=K7Q2PX&s=127.0.0.1:9000",
                Some("127.0.0.1:9000"),
            ),
            ("K7Q2PX", None),
            ("k7q-2px", None),
        ];
        for (input, signaling) in accepted {
            let link = JoinLink::parse(input).unwrap();
            assert_eq!(link.code, code(), "{input}");
            assert_eq!(link.signaling.as_deref(), signaling, "{input}");
        }
        assert_eq!(JoinLink::parse(""), Err(LinkError::Empty));
        assert_eq!(
            JoinLink::parse("http://example.org"),
            Err(LinkError::UnknownFormat)
        );
        assert_eq!(
            JoinLink::parse("sf://join/K7Q2P"),
            Err(LinkError::Code(CodeError::WrongLength(5)))
        );
        assert!(matches!(
            JoinLink::parse("sf://join/K7Q2PX?s=bad host"),
            Err(LinkError::BadServer(_))
        ));
        assert!(matches!(
            JoinLink::parse("sf://join/K7Q2PX?s=host:70000"),
            Err(LinkError::BadServer(_))
        ));
    }

    #[test]
    fn links_format() {
        let plain = JoinLink {
            code: code(),
            signaling: None,
        };
        let with_server = JoinLink {
            code: code(),
            signaling: Some("signal.example.org:9000".to_string()),
        };
        assert_eq!(plain.to_sf_url(), "sf://join/K7Q2PX");
        assert_eq!(
            with_server.to_sf_url(),
            "sf://join/K7Q2PX?s=signal.example.org:9000"
        );
        assert_eq!(
            plain.to_web_url("https://play.example.org/"),
            "https://play.example.org/#join=K7Q2PX"
        );
        assert_eq!(
            with_server.to_web_url("https://play.example.org/"),
            "https://play.example.org/#join=K7Q2PX&s=signal.example.org:9000"
        );
        for link in [plain, with_server] {
            assert_eq!(JoinLink::parse(&link.to_sf_url()).unwrap(), link);
            assert_eq!(
                JoinLink::parse(&link.to_web_url("https://play.example.org/")).unwrap(),
                link
            );
        }
    }

    proptest! {
        #[test]
        fn parsers_never_panic(s in ".{0,200}") {
            let _ = RoomCode::parse(&s);
            let _ = JoinLink::parse(&s);
        }
    }
}
