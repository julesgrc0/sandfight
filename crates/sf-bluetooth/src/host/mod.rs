use sf_net::LinkId;

mod shared;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::LinuxHost as Host;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(crate) use self::windows::WindowsHost as Host;

#[cfg(any(target_os = "macos", target_os = "ios"))]
#[allow(unsafe_code)]
mod apple;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(crate) use apple::AppleHost as Host;

pub(crate) trait HostSide {
    async fn start(&mut self, card: Vec<u8>) -> Result<(), &'static str>;
    fn close_doors(&mut self);
    fn send(&mut self, link: LinkId, frame: Vec<u8>);
    fn close(&mut self, link: LinkId);
    async fn stop(&mut self);
}
