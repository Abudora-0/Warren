use serde::ser::{Serialize, SerializeStruct, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum WarrenError {
    #[error("Git was not found on this PC.")]
    GitMissing,
    #[error("Git {0} is too old. Warren needs 2.30 or newer.")]
    GitTooOld(String),
    #[error("Git took too long and was stopped.")]
    Timeout,
    #[error("{0}")]
    Git(String),
    #[error("Git does not know who you are yet. Add a name and email to commit.")]
    IdentityMissing,
    #[error("{0}")]
    Invalid(String),
    #[error("Warren is working offline. Turn that off in Settings to use GitHub.")]
    Offline,
    /// The remote did not accept the sign-in, or there was none to offer.
    #[error("{0}")]
    Auth(String),
    #[error("Stopped.")]
    Cancelled,
    #[error("{0}")]
    Network(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("The Warren cache failed: {0}")]
    Database(#[from] rusqlite::Error),
}

impl WarrenError {
    fn kind(&self) -> &'static str {
        match self {
            Self::GitMissing => "gitMissing",
            Self::GitTooOld(_) => "gitTooOld",
            Self::Timeout => "timeout",
            Self::Git(_) => "git",
            Self::IdentityMissing => "identityMissing",
            Self::Invalid(_) => "invalid",
            Self::Offline => "offline",
            Self::Auth(_) => "auth",
            Self::Cancelled => "cancelled",
            Self::Network(_) => "network",
            Self::Io(_) => "io",
            Self::Database(_) => "database",
        }
    }
}

impl Serialize for WarrenError {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("WarrenError", 2)?;
        state.serialize_field("kind", self.kind())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

pub type Result<T> = std::result::Result<T, WarrenError>;
