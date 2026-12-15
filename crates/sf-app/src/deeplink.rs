use sf_net::JoinLink;

const SCHEME_PREFIX: &str = "sf://";
const HASH_BASE: &str = "https://sandfight.invalid/";

pub fn launch_link(args: &[String]) -> Option<JoinLink> {
    args.iter()
        .filter(|argument| {
            argument
                .get(..SCHEME_PREFIX.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(SCHEME_PREFIX))
        })
        .find_map(|argument| JoinLink::parse(argument).ok())
}

pub fn link_from_hash(hash: &str) -> Option<JoinLink> {
    JoinLink::parse(&format!("{HASH_BASE}{hash}")).ok()
}

pub fn desktop_entry(exe: &str) -> String {
    let command = if exe.contains(' ') {
        format!("\"{exe}\"")
    } else {
        exe.to_string()
    };
    format!(
        "[Desktop Entry]\nType=Application\nName=Sand Fight\nExec={command} %u\nMimeType=x-scheme-handler/sf;\nNoDisplay=true\n"
    )
}

pub fn windows_command(exe: &str) -> String {
    format!("\"{exe}\" \"%1\"")
}

#[cfg(not(target_os = "emscripten"))]
pub fn register_scheme() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    if let Err(error) = register(&exe.to_string_lossy()) {
        log::warn!("enregistrement du schema sf:// impossible : {error}");
    }
}

#[cfg(windows)]
fn register(exe: &str) -> std::io::Result<()> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let classes = RegKey::predef(HKEY_CURRENT_USER);
    let (scheme, _) = classes.create_subkey("Software\\Classes\\sf")?;
    scheme.set_value("", &"URL:Sand Fight")?;
    scheme.set_value("URL Protocol", &"")?;
    let (command, _) = scheme.create_subkey("shell\\open\\command")?;
    command.set_value("", &windows_command(exe))
}

#[cfg(target_os = "linux")]
fn register(exe: &str) -> std::io::Result<()> {
    use std::path::PathBuf;
    use std::process::Command;

    let home = std::env::var_os("HOME")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "HOME absent"))?;
    let directory = PathBuf::from(home).join(".local/share/applications");
    let path = directory.join("sandfight.desktop");
    let entry = desktop_entry(exe);
    if std::fs::read_to_string(&path).is_ok_and(|current| current == entry) {
        return Ok(());
    }
    std::fs::create_dir_all(&directory)?;
    std::fs::write(&path, entry)?;
    Command::new("xdg-mime")
        .args(["default", "sandfight.desktop", "x-scheme-handler/sf"])
        .status()
        .map(|_| ())
}

#[cfg(not(any(windows, target_os = "linux", target_os = "emscripten")))]
fn register(_exe: &str) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn launch_link_picks_the_sf_argument() {
        let link = launch_link(&args(&[
            "--fullscreen",
            "K7Q2PX",
            "sf://join/K7Q2PX?s=127.0.0.1:9000",
        ]))
        .unwrap();
        assert_eq!(link.code.as_str(), "K7Q2PX");
        assert_eq!(link.signaling.as_deref(), Some("127.0.0.1:9000"));
        assert!(launch_link(&args(&["K7Q2PX", "sf://join/BAD"])).is_none());
        assert!(launch_link(&[]).is_none());
    }

    #[test]
    fn hash_link_reads_the_page_fragment() {
        let link = link_from_hash("#join=K7Q2PX&s=127.0.0.1:9000").unwrap();
        assert_eq!(link.code.as_str(), "K7Q2PX");
        assert_eq!(link.signaling.as_deref(), Some("127.0.0.1:9000"));
        assert!(link_from_hash("").is_none());
        assert!(link_from_hash("#other=1").is_none());
    }

    #[test]
    fn desktop_entry_has_the_scheme_handler() {
        let entry = desktop_entry("/opt/sandfight/sandfight");
        assert!(entry.contains("Exec=/opt/sandfight/sandfight %u\n"));
        assert!(entry.contains("MimeType=x-scheme-handler/sf;\n"));
        assert!(entry.contains("NoDisplay=true\n"));
        assert!(entry.starts_with("[Desktop Entry]\n"));
    }

    #[test]
    fn windows_command_quotes_the_path() {
        assert_eq!(
            windows_command("C:\\Program Files\\Sand Fight\\sandfight.exe"),
            "\"C:\\Program Files\\Sand Fight\\sandfight.exe\" \"%1\""
        );
    }
}
