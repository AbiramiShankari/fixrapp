//! Jobs, dispatch, assignments, scheduling, and the canonical lifecycle.
//!
//! Architecture boundary only. Product behavior starts in a later approved milestone.

use serde::{Deserialize, Serialize};

/// Canonical cross-application status vocabulary from the source specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
