//! Manabi core: content packs, progress storage and spaced repetition.
//!
//! Nothing in here knows about windows or web views. `App::dispatch` is the
//! whole public surface the front ends use.

pub mod app;
pub mod error;
pub mod exam;
pub mod pack;
pub mod srs;
pub mod store;

pub use app::App;
pub use error::{Error, Result};
pub use pack::Pack;
pub use store::Store;
