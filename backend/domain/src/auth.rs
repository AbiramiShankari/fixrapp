use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use rand::TryRngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const ACCESS_TOKEN_MINUTES: i64 = 15;
pub const REFRESH_TOKEN_DAYS: i64 = 30;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccessClaims {
    pub sub: Uuid,
    pub organization_id: Uuid,
    pub role: String,
    pub permissions: Vec<String>,
    pub session_id: Uuid,
    pub iat: i64,
    pub exp: i64,
    pub iss: String,
    pub aud: String,
}

#[derive(Debug, Clone)]
pub struct TokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub refresh_token_hash: [u8; 32],
    pub access_expires_at: i64,
    pub refresh_expires_at: i64,
}

#[derive(Clone)]
pub struct AuthCrypto {
    encoding: EncodingKey,
    decoding: DecodingKey,
    issuer: String,
    audience: String,
}

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("invalid token")]
    InvalidToken,
    #[error("token expired")]
    TokenExpired,
    #[error("password hashing failed")]
    PasswordHash,
    #[error("token creation failed")]
    TokenCreation,
    #[error("secure random generation failed")]
    RandomGeneration,
}

impl AuthCrypto {
    pub fn new(
        secret: &[u8],
        issuer: impl Into<String>,
        audience: impl Into<String>,
    ) -> Result<Self, AuthError> {
        if secret.len() < 32 {
            return Err(AuthError::InvalidToken);
        }
        Ok(Self {
            encoding: EncodingKey::from_secret(secret),
            decoding: DecodingKey::from_secret(secret),
            issuer: issuer.into(),
            audience: audience.into(),
        })
    }

    pub fn hash_password(password: &str) -> Result<String, AuthError> {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|hash| hash.to_string())
            .map_err(|_| AuthError::PasswordHash)
    }

    pub fn verify_password(password: &str, encoded: &str) -> Result<(), AuthError> {
        let hash = PasswordHash::new(encoded).map_err(|_| AuthError::InvalidCredentials)?;
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .map_err(|_| AuthError::InvalidCredentials)
    }

    pub fn issue_pair(
        &self,
        user_id: Uuid,
        organization_id: Uuid,
        role: String,
        permissions: Vec<String>,
        session_id: Uuid,
    ) -> Result<TokenPair, AuthError> {
        self.issue_pair_at(
            user_id,
            organization_id,
            role,
            permissions,
            session_id,
            Utc::now().timestamp(),
        )
    }

    pub fn issue_pair_at(
        &self,
        user_id: Uuid,
        organization_id: Uuid,
        role: String,
        permissions: Vec<String>,
        session_id: Uuid,
        now: i64,
    ) -> Result<TokenPair, AuthError> {
        let access_expires_at = now + Duration::minutes(ACCESS_TOKEN_MINUTES).num_seconds();
        let refresh_expires_at = now + Duration::days(REFRESH_TOKEN_DAYS).num_seconds();
        let claims = AccessClaims {
            sub: user_id,
            organization_id,
            role,
            permissions,
            session_id,
            iat: now,
            exp: access_expires_at,
            iss: self.issuer.clone(),
            aud: self.audience.clone(),
        };
        let access_token = encode(&Header::new(Algorithm::HS256), &claims, &self.encoding)
            .map_err(|_| AuthError::TokenCreation)?;
        let mut refresh_bytes = [0_u8; 32];
        rand::rngs::OsRng
            .try_fill_bytes(&mut refresh_bytes)
            .map_err(|_| AuthError::RandomGeneration)?;
        let refresh_token = URL_SAFE_NO_PAD.encode(refresh_bytes);
        let refresh_token_hash = Self::hash_refresh_token(&refresh_token);
        Ok(TokenPair {
            access_token,
            refresh_token,
            refresh_token_hash,
            access_expires_at,
            refresh_expires_at,
        })
    }

    pub fn validate_access_token(&self, token: &str) -> Result<AccessClaims, AuthError> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[self.issuer.as_str()]);
        validation.set_audience(&[self.audience.as_str()]);
        decode::<AccessClaims>(token, &self.decoding, &validation)
            .map(|data| data.claims)
            .map_err(|error| match error.kind() {
                jsonwebtoken::errors::ErrorKind::ExpiredSignature => AuthError::TokenExpired,
                _ => AuthError::InvalidToken,
            })
    }

    pub fn hash_refresh_token(token: &str) -> [u8; 32] {
        Sha256::digest(token.as_bytes()).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crypto() -> AuthCrypto {
        AuthCrypto::new(b"0123456789abcdef0123456789abcdef", "fixr", "fixr-api").unwrap()
    }

    #[test]
    fn passwords_are_salted_and_verified() {
        let first = AuthCrypto::hash_password("a strong password").unwrap();
        let second = AuthCrypto::hash_password("a strong password").unwrap();
        assert_ne!(first, second);
        assert!(first.starts_with("$argon2"));
        AuthCrypto::verify_password("a strong password", &first).unwrap();
        assert!(AuthCrypto::verify_password("wrong", &first).is_err());
    }

    #[test]
    fn access_token_contains_tenant_session_and_permissions() {
        let user = Uuid::new_v4();
        let organization = Uuid::new_v4();
        let session = Uuid::new_v4();
        let pair = crypto()
            .issue_pair(
                user,
                organization,
                "dispatcher".into(),
                vec!["jobs.read".into()],
                session,
            )
            .unwrap();
        let claims = crypto().validate_access_token(&pair.access_token).unwrap();
        assert_eq!(claims.sub, user);
        assert_eq!(claims.organization_id, organization);
        assert_eq!(claims.session_id, session);
        assert_eq!(claims.permissions, vec!["jobs.read"]);
        assert_ne!(
            pair.refresh_token.as_bytes(),
            pair.refresh_token_hash.as_slice()
        );
    }

    #[test]
    fn invalid_signature_is_rejected() {
        let pair = crypto()
            .issue_pair(
                Uuid::new_v4(),
                Uuid::new_v4(),
                "owner".into(),
                vec![],
                Uuid::new_v4(),
            )
            .unwrap();
        let other =
            AuthCrypto::new(b"abcdef0123456789abcdef0123456789", "fixr", "fixr-api").unwrap();
        assert!(matches!(
            other.validate_access_token(&pair.access_token),
            Err(AuthError::InvalidToken)
        ));
    }

    #[test]
    fn expired_access_token_is_rejected() {
        let pair = crypto()
            .issue_pair_at(
                Uuid::new_v4(),
                Uuid::new_v4(),
                "owner".into(),
                vec![],
                Uuid::new_v4(),
                1,
            )
            .unwrap();
        assert!(matches!(
            crypto().validate_access_token(&pair.access_token),
            Err(AuthError::TokenExpired)
        ));
    }

    #[test]
    fn refresh_tokens_are_random_and_hashable() {
        let a = crypto()
            .issue_pair(
                Uuid::new_v4(),
                Uuid::new_v4(),
                "owner".into(),
                vec![],
                Uuid::new_v4(),
            )
            .unwrap();
        let b = crypto()
            .issue_pair(
                Uuid::new_v4(),
                Uuid::new_v4(),
                "owner".into(),
                vec![],
                Uuid::new_v4(),
            )
            .unwrap();
        assert_ne!(a.refresh_token, b.refresh_token);
        assert_eq!(
            a.refresh_token_hash,
            AuthCrypto::hash_refresh_token(&a.refresh_token)
        );
    }
}
