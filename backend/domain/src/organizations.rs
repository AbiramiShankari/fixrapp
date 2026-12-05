//! Business groups, operating units, branches, and country-specific configuration.

use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchScopeMode {
    AllBranches,
    SelectedBranches,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MembershipStatus {
    Active,
    Inactive,
    Revoked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveMembership {
    pub organization_id: Uuid,
    pub operating_unit_id: Uuid,
    pub user_id: Uuid,
    pub status: MembershipStatus,
    pub scope_mode: BranchScopeMode,
    pub selected_branch_ids: Vec<Uuid>,
}

impl EffectiveMembership {
    /// Group identity alone is never sufficient. Branch access requires an active
    /// membership and the explicit approved scope mode.
    pub fn can_access_branch(&self, branch_id: Uuid) -> bool {
        if self.status != MembershipStatus::Active {
            return false;
        }

        match self.scope_mode {
            BranchScopeMode::AllBranches => true,
            BranchScopeMode::SelectedBranches => self.selected_branch_ids.contains(&branch_id),
        }
    }
}

pub fn validate_initial_market(country: &str, currency: &str) -> bool {
    matches!((country, currency), ("IN", "INR") | ("US", "USD"))
}

pub fn legacy_permission_is_safe_for_automatic_mapping(permission: &str) -> bool {
    !permission.is_empty()
        && permission != "*"
        && permission
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_' || byte == b'.')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn membership(scope_mode: BranchScopeMode, status: MembershipStatus) -> EffectiveMembership {
        EffectiveMembership {
            organization_id: Uuid::new_v4(),
            operating_unit_id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            status,
            scope_mode,
            selected_branch_ids: vec![],
        }
    }

    #[test]
    fn selected_branch_scope_fails_closed_when_empty() {
        let membership = membership(BranchScopeMode::SelectedBranches, MembershipStatus::Active);
        assert!(!membership.can_access_branch(Uuid::new_v4()));
    }

    #[test]
    fn selected_branch_scope_allows_only_listed_branch() {
        let allowed = Uuid::new_v4();
        let mut membership =
            membership(BranchScopeMode::SelectedBranches, MembershipStatus::Active);
        membership.selected_branch_ids.push(allowed);
        assert!(membership.can_access_branch(allowed));
        assert!(!membership.can_access_branch(Uuid::new_v4()));
    }

    #[test]
    fn all_branch_scope_still_requires_active_membership() {
        assert!(
            membership(BranchScopeMode::AllBranches, MembershipStatus::Active)
                .can_access_branch(Uuid::new_v4())
        );
        assert!(
            !membership(BranchScopeMode::AllBranches, MembershipStatus::Inactive)
                .can_access_branch(Uuid::new_v4())
        );
    }

    #[test]
    fn initial_market_pairs_are_exact() {
        assert!(validate_initial_market("IN", "INR"));
        assert!(validate_initial_market("US", "USD"));
        assert!(!validate_initial_market("IN", "USD"));
        assert!(!validate_initial_market("US", "INR"));
    }

    #[test]
    fn wildcard_and_malformed_legacy_permissions_fail_closed() {
        assert!(!legacy_permission_is_safe_for_automatic_mapping("*"));
        assert!(!legacy_permission_is_safe_for_automatic_mapping(""));
        assert!(!legacy_permission_is_safe_for_automatic_mapping(
            "Roles.Manage"
        ));
        assert!(legacy_permission_is_safe_for_automatic_mapping(
            "roles.manage"
        ));
    }
}
