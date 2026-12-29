#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Present,
    Absent,
}

pub fn support() -> Support {
    if platform::available() {
        Support::Present
    } else {
        Support::Absent
    }
}

pub(crate) use platform::forbidden;

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn answered_in_time<F: Future<Output = bool>>(question: F) -> bool {
    const PATIENCE: std::time::Duration = std::time::Duration::from_secs(2);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let Ok(runtime) = runtime else {
        return false;
    };
    let answer = runtime.block_on(async { tokio::time::timeout(PATIENCE, question).await });
    runtime.shutdown_background();
    answer.unwrap_or(false)
}

#[cfg(target_os = "linux")]
mod platform {
    pub(super) fn available() -> bool {
        super::answered_in_time(async {
            let Ok(session) = bluer::Session::new().await else {
                return false;
            };
            session.default_adapter().await.is_ok()
        })
    }

    pub(crate) fn forbidden() -> bool {
        false
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use windows::Devices::Bluetooth::BluetoothAdapter;

    pub(super) fn available() -> bool {
        super::answered_in_time(async {
            let Ok(pending) = BluetoothAdapter::GetDefaultAsync() else {
                return false;
            };
            let Ok(adapter) = pending.await else {
                return false;
            };
            adapter.IsLowEnergySupported().unwrap_or(false)
                && adapter.IsPeripheralRoleSupported().unwrap_or(false)
        })
    }

    pub(crate) fn forbidden() -> bool {
        false
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod platform {
    use objc2_core_bluetooth::{CBManager, CBManagerAuthorization};

    const SIMULATOR: bool = cfg!(all(
        target_os = "ios",
        any(target_abi = "sim", target_arch = "x86_64")
    ));

    pub(super) fn available() -> bool {
        !SIMULATOR && !forbidden()
    }

    pub(crate) fn forbidden() -> bool {
        let authorization = unsafe { CBManager::authorization_class() };
        matches!(
            authorization,
            CBManagerAuthorization::Denied | CBManagerAuthorization::Restricted
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn support_answers_quickly_and_is_absent_without_a_system_bus() {
        let asked = Instant::now();
        let found = support();
        assert!(asked.elapsed() < Duration::from_secs(3));
        if cfg!(target_os = "linux")
            && !std::path::Path::new("/run/dbus/system_bus_socket").exists()
        {
            assert_eq!(found, Support::Absent);
        }
    }
}
