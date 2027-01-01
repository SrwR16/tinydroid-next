//! Windows has no wireless link here yet: it reports none rather than inventing one.
use tinydroid_core::vm::{WifiLink, WifiScan};

pub fn link() -> Option<WifiLink> { None }
pub fn scan_trigger() -> bool { false }
pub fn scan() -> Option<Vec<WifiScan>> { None }
