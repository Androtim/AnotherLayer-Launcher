use std::time::Duration;

pub const LAUNCHER_USER_AGENT: &str = concat!("AnotherLayer-Launcher/", env!("CARGO_PKG_VERSION"));

/// Builds an HTTPS-capable `ureq::Agent` for the current platform.
///
/// On Windows, `ureq`'s `native-tls` feature requires attaching an explicit
/// `native_tls::TlsConnector` backed by Schannel; without it, every `https://`
/// request fails with `UnknownScheme`. On Linux and other platforms, `ureq`'s
/// `tls` feature configures rustls automatically.
fn build_agent_with_redirects(timeout_secs: u64, redirects: u32) -> Result<ureq::Agent, String> {
    let builder = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout_secs))
        .redirects(redirects)
        .user_agent(LAUNCHER_USER_AGENT);

    #[cfg(windows)]
    {
        let connector = native_tls::TlsConnector::new()
            .map_err(|e| format!("failed initializing Windows TLS connector: {e}"))?;
        Ok(builder
            .tls_connector(std::sync::Arc::new(connector))
            .build())
    }

    #[cfg(not(windows))]
    {
        Ok(builder.build())
    }
}

pub fn build_agent(timeout_secs: u64) -> Result<ureq::Agent, String> {
    build_agent_with_redirects(timeout_secs, 5)
}

/// Builds an HTTPS-capable `ureq::Agent` that does not follow HTTP redirects.
/// Useful for inspecting `Location` headers on GitHub `/releases/latest`.
pub fn build_agent_no_redirect(timeout_secs: u64) -> Result<ureq::Agent, String> {
    build_agent_with_redirects(timeout_secs, 0)
}
