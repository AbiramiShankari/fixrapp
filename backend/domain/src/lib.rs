pub mod auth;
pub mod billing;
pub mod catalogue;
pub mod communications;
pub mod customers;
pub mod inventory;
pub mod jobs;
pub mod organizations;
pub mod payments;
pub mod reporting;
pub mod support;
pub mod workforce;

pub use jobs::JobStatus;

#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("invalid state transition: {0}")]
    InvalidTransition(String),
    #[error("resource not found")]
    NotFound,
}
