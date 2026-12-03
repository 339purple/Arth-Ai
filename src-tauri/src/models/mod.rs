mod catalog;
mod compatibility;
mod manager;

pub use catalog::{catalog, CatalogModel};
pub use compatibility::{assess, Compatibility};
pub use manager::{CatalogView, DownloadEvent, ModelService};
