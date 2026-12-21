//! The adapter's process: read the plugin's key, then answer the core until stopped.

use std::process::ExitCode;
use std::sync::Arc;

use lemonfiber_adapter_kit::credential::UpstreamAccount;
use lemonfiber_adapter_kit::web::Web;
use qbittorrent_adapter::adapter::{kit, ADDRESS};
use qbittorrent_adapter::qbittorrent::Qbittorrent;

#[tokio::main]
async fn main() -> ExitCode {
    let said = |said: &str| eprintln!("qbittorrent-adapter: {said}");
    lemonfiber_adapter_kit::run(
        ADDRESS,
        std::env::args().skip(1),
        said,
        |settings, key| async move {
            let web = Web::keeping_sessions()
                .map_err(|why| format!("no HTTP client could be made: {why}"))?;
            let account = Arc::new(UpstreamAccount::in_directory(&settings.configuration));
            let qbittorrent = Qbittorrent::new(Arc::new(web), settings.upstream, account);
            Ok(kit(key, Arc::new(qbittorrent)))
        },
    )
    .await
}
