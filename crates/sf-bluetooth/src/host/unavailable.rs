use super::HostSide;
use crate::UNAVAILABLE;
use sf_net::{LinkId, RadioEvent};
use std::sync::mpsc::Sender;

pub(crate) struct UnavailableHost;

impl UnavailableHost {
    pub fn new(_: Sender<RadioEvent>) -> UnavailableHost {
        UnavailableHost
    }
}

impl HostSide for UnavailableHost {
    async fn start(&mut self, _: Vec<u8>) -> Result<(), &'static str> {
        Err(UNAVAILABLE)
    }

    fn close_doors(&mut self) {}

    fn send(&mut self, _: LinkId, _: Vec<u8>) {}

    fn close(&mut self, _: LinkId) {}

    async fn stop(&mut self) {}
}
