use crate::input::Key;

pub fn modifier_held(down: &[Key], mac: bool) -> bool {
    let control = down.contains(&Key::LeftControl) || down.contains(&Key::RightControl);
    let command = down.contains(&Key::LeftSuper) || down.contains(&Key::RightSuper);
    control || (mac && command)
}

pub fn command_held(down: &[Key]) -> bool {
    modifier_held(down, cfg!(target_os = "macos"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_accept_ctrl_or_cmd() {
        assert!(modifier_held(&[Key::LeftControl], false));
        assert!(modifier_held(&[Key::RightControl], true));
        assert!(modifier_held(&[Key::LeftSuper], true));
        assert!(modifier_held(&[Key::S, Key::RightSuper], true));
        assert!(!modifier_held(&[Key::LeftSuper], false));
        assert!(!modifier_held(&[Key::S], true));
        assert!(!modifier_held(&[], true));
    }
}
