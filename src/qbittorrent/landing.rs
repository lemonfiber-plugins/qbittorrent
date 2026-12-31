//! Where a torrent given no category lands: below the data folder, which outlives the
//! container.

use std::time::Duration;

use lemonfiber_ports::service::Failure;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::{Qbittorrent, PREFERENCES};

const SAVE_PATH: &str = "save_path";

const TEMP_PATH: &str = "temp_path";

const COMPLETE: Outside = Outside {
    was: "/downloads",
    becomes: "/data/downloads/complete",
};

const INCOMPLETE: Outside = Outside {
    was: "/downloads/incomplete",
    becomes: "/data/downloads/incomplete",
};

/// A folder qBittorrent has started with outside every mount, and the one below the data
/// folder it becomes.
struct Outside {
    was: &'static str,
    becomes: &'static str,
}

#[derive(Deserialize)]
struct Folders {
    #[serde(default)]
    save_path: String,
    #[serde(default)]
    temp_path: String,
    #[serde(default)]
    save_path_changed_tmm_enabled: bool,
}

impl Qbittorrent {
    /// Have a torrent given no category land below the data folder, where qBittorrent still
    /// saves into the folder outside it that it started with. A folder somebody chose stays,
    /// and so does everything where qBittorrent would move torrents along with the change.
    ///
    /// # Errors
    ///
    /// Where qBittorrent cannot be asked, or refuses.
    pub async fn land_in_data(&self) -> Result<(), Failure> {
        let held: Folders = self
            .read(PREFERENCES, "where torrents are saved could not be read")
            .await?;
        if held.save_path_changed_tmm_enabled {
            return Ok(());
        }
        let owed: Map<String, Value> = [
            (SAVE_PATH, &held.save_path, COMPLETE),
            (TEMP_PATH, &held.temp_path, INCOMPLETE),
        ]
        .into_iter()
        .filter(|(_, folder, outside)| folder.trim_end_matches('/') == outside.was)
        .map(|(name, _, outside)| (name.to_owned(), Value::from(outside.becomes)))
        .collect();
        if owed.is_empty() {
            return Ok(());
        }
        self.prefer(owed).await
    }

    /// Look at where torrents land `after` each wait, until qBittorrent could be asked. An
    /// account it refused, or was shut to, is not presented again for it: not until another
    /// one is held, or qBittorrent took it from somebody else who asked.
    pub async fn landing(&self, after: Duration) {
        loop {
            tokio::time::sleep(after).await;
            if self.is_refused() {
                continue;
            }
            if self.land_in_data().await.is_ok() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
