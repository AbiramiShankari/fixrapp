use fixr_domain::auth::AccessClaims;

use crate::error::ApiError;

/// Central deny-by-default permission check used by every protected API module.
pub(crate) fn require_permission(claims: &AccessClaims, permission: &str) -> Result<(), ApiError> {
    if claims
        .permissions
        .iter()
        .any(|candidate| candidate == "*" || candidate == permission)
    {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn claims(permissions: Vec<&str>) -> AccessClaims {
        AccessClaims {
            sub: Uuid::new_v4(),
            organization_id: Uuid::new_v4(),
            role: "technician".into(),
            permissions: permissions.into_iter().map(String::from).collect(),
            session_id: Uuid::new_v4(),
            iat: 1,
            exp: i64::MAX,
            iss: "fixr".into(),
            aud: "fixr-api".into(),
        }
    }

    #[test]
    fn authorization_denies_by_default() {
        assert!(require_permission(&claims(vec![]), "jobs.read").is_err());
    }

    #[test]
    fn authorization_requires_exact_permission_or_controlled_wildcard() {
        assert!(require_permission(&claims(vec!["jobs.read"]), "jobs.read").is_ok());
        assert!(require_permission(&claims(vec!["jobs.read"]), "users.manage").is_err());
        assert!(require_permission(&claims(vec!["*"]), "users.manage").is_ok());
    }
}
