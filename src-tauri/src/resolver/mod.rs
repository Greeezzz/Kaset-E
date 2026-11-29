pub mod resilient;
pub mod biner;
#[cfg(not(target_os = "android"))]
pub mod ytdlp;
pub mod innertube;

pub use innertube::InnerTubeResolver;
pub use resilient::{BreakerStatus, ResilientResolver};
#[cfg(not(target_os = "android"))]
pub use ytdlp::YtDlpResolver;
