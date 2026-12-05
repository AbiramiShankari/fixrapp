use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Requested,
    Quoted,
    Confirmed,
    Assigned,
    OnTheWay,
    Arrived,
    InProgress,
    Completed,
    Paid,
    Reviewed,
    Rescheduled,
    OnHold,
    Cancelled,
    Disputed,
}

#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("invalid state transition: {0}")]
    InvalidTransition(String),
    #[error("resource not found")]
    NotFound,
}
