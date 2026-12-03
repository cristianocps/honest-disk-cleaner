//! Notificações do macOS via `osascript` — zero dependências nativas.

use std::process::Command;

/// Envia uma notificação do sistema. Falha silenciosa fora do macOS.
pub fn notify(title: &str, body: &str) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let script = format!(
        "display notification {} with title {}",
        apple_str(body),
        apple_str(title),
    );
    let _ = Command::new("osascript").arg("-e").arg(script).output();
}

/// Escapa uma string para literal AppleScript.
fn apple_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_seguro() {
        assert_eq!(apple_str("oi"), "\"oi\"");
        assert_eq!(apple_str("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }
}
