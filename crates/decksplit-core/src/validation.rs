//! Pure input validation for offline aliases and optional server endpoints.

pub fn validate_alias(alias: &str) -> Result<(), String> {
    let len = alias.len();
    if !(3..=16).contains(&len) {
        return Err("Offline alias must be 3-16 characters.".into());
    }
    if !alias
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("Offline alias may only use ASCII letters, digits and underscore.".into());
    }
    Ok(())
}

/// Optional server endpoint. Empty means manual LAN join. Accepted shape: `host:port`.
pub fn validate_server(address: &str) -> Result<(), String> {
    let address = address.trim();
    if address.is_empty() {
        return Ok(());
    }
    if address.chars().any(char::is_whitespace) {
        return Err("Server address must not contain spaces.".into());
    }
    let Some((host, port)) = address.rsplit_once(':') else {
        return Err("Server address must be host:port, for example 192.168.1.20:25565.".into());
    };
    if host.is_empty()
        || host.len() > 253
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        || host.starts_with('.')
        || host.ends_with('.')
        || host.contains("..")
    {
        return Err(format!("Invalid server host '{host}'."));
    }
    match port.parse::<u16>() {
        Ok(1..=65535) => Ok(()),
        _ => Err(format!("Invalid server port '{port}'; expected 1-65535.")),
    }
}

/// Editable server draft. Editing never mutates committed lobby state until a valid apply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerDraft {
    text: String,
}

impl ServerDraft {
    pub fn new(committed: &str) -> Self {
        Self {
            text: committed.to_owned(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn edit(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn set_lan(&mut self) {
        self.text.clear();
    }

    pub fn validation(&self) -> Result<(), String> {
        validate_server(&self.text)
    }

    pub fn can_apply(&self) -> bool {
        self.validation().is_ok()
    }

    /// Trimmed committed value; empty means manual LAN.
    pub fn applied_value(&self) -> Result<String, String> {
        self.validation()?;
        Ok(self.text.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_draft_applies_only_valid_values_and_lan_is_empty() {
        let mut draft = ServerDraft::new("192.168.1.20:25565");
        draft.edit("bad host");
        assert!(!draft.can_apply());
        assert!(draft.validation().is_err());
        // Rejected apply does not rewrite the draft.
        assert_eq!(draft.text(), "bad host");
        draft.edit("  192.168.1.50:25565  ");
        assert!(draft.can_apply());
        assert_eq!(draft.applied_value().unwrap(), "192.168.1.50:25565");
        draft.set_lan();
        assert!(draft.can_apply());
        assert_eq!(draft.applied_value().unwrap(), "");
    }
}
