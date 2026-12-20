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
