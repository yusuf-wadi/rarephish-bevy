//! Core gameplay systems, split by concern.
//!
//! - `placement`: putting uncles on coastal tiles and selecting them
//! - `fishing`: uncle timers and fish generation
//! - `escape`: per-frame escape rolls for basket fish
//! - `economy`: cash-outs, cooldown, discarding fish
//! - `notifications`: reacts to gameplay events (console log for now)

pub mod economy;
pub mod escape;
pub mod fishing;
pub mod notifications;
pub mod placement;

pub use economy::*;
pub use escape::*;
pub use fishing::*;
pub use notifications::*;
pub use placement::*;
