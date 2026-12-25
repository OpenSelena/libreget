use tauri::ipc::Invoke;
use tauri::Wry;

pub fn allowed(label: &str, _command: &str) -> bool {
    match label {
        "main" => true,
        _ => false,
    }
}

pub fn guard<F>(handler: F) -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static
where
    F: Fn(Invoke<Wry>) -> bool + Send + Sync + 'static,
{
    move |invoke: Invoke<Wry>| {
        let label = invoke.message.webview_ref().label().to_string();
        if !allowed(&label, invoke.message.command()) {
            tracing::warn!(
                "[ipc_guard] blocked `{}` from webview `{}`",
                invoke.message.command(),
                label
            );
            invoke.resolver.reject(format!(
                "ERR_IPC_FORBIDDEN: command not allowed from `{label}`"
            ));
            return true;
        }
        handler(invoke)
    }
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn main_window_may_call_any_command() {
        assert!(allowed("main", "open_auth_webview"));
        assert!(allowed("main", "cookies_read"));
        assert!(allowed("main", "anything_else"));
    }

    #[test]
    fn auth_windows_may_call_nothing() {
        assert!(!allowed("auth-123", "open_auth_webview"));
        assert!(!allowed("auth-123", "cookies_read"));
        assert!(!allowed("auth-123", "debug_report"));
    }

    #[test]
    fn other_and_empty_labels_may_call_nothing() {
        assert!(!allowed("other", "open_auth_webview"));
        assert!(!allowed("other", "cookies_read"));
        assert!(!allowed("", "open_auth_webview"));
        assert!(!allowed("", "cookies_read"));
    }
}
