use sf_net::LinkId;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::LinuxHost as Host;

#[cfg(not(target_os = "linux"))]
mod unavailable;
#[cfg(not(target_os = "linux"))]
pub(crate) use unavailable::UnavailableHost as Host;

pub(crate) trait HostSide {
    async fn start(&mut self, card: Vec<u8>) -> Result<(), &'static str>;
    fn close_doors(&mut self);
    fn send(&mut self, link: LinkId, frame: Vec<u8>);
    fn close(&mut self, link: LinkId);
    async fn stop(&mut self);
}
