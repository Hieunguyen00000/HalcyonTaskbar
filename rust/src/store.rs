//! Microsoft Store identity. These values are copied from the v5.5.0 package
//! and must not be changed by the Rust port. This crate does not write an MSIX.

pub const PACKAGE_NAME: &str = "HubertNguyen.AudioTaskbar";
pub const PUBLISHER: &str = "CN=826CBF8C-383C-4259-B039-4075F5205C32";
pub const PUBLISHER_DISPLAY_NAME: &str = "Hubert Nguyen";
pub const PACKAGE_FAMILY_NAME: &str = "HubertNguyen.AudioTaskbar_z52jp6qfzprfp";
pub const STORE_ID: &str = "9PMQLC03S8Z6";
pub const DISPLAY_NAME: &str = "Halcyon Taskbar";
pub const APPLICATION_ID: &str = "AudioTaskbar";
pub const STARTUP_TASK_ID: &str = "AudioTaskbarStartup";

/// Store builds never check GitHub. A portable Rust build is not a Store package
/// unless the host reports package identity (Windows only).
pub fn uses_store_updates(package_identity: bool) -> bool {
    package_identity
}
