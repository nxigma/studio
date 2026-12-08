//! Errors raised while validating the application model.

#[derive(Debug, PartialEq, Eq)]
pub enum ModelError {
    /// A readiness check needs a port to probe.
    ReadyCheckWithoutPort(String),
    DuplicateName(String),
    Cycle(Vec<String>),
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateName(n) => write!(f, "duplicate resource name: {n}"),
            Self::ReadyCheckWithoutPort(n) => {
                write!(f, "resource '{n}' has a readiness check but no port (use with_port)")
            }
            Self::Cycle(n) => write!(f, "dependency cycle among: {}", n.join(", ")),
        }
    }
}

impl std::error::Error for ModelError {}
