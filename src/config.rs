//! Konfiguration aus der Umgebung.

use std::env;

/// Laufzeit-Konfiguration des Servers.
#[derive(Debug, Clone)]
pub struct Config {
    /// Verbindung zur MariaDB, z. B. `mysql://user:pass@host:3306/db`.
    pub database_url: String,
    /// Adresse, auf der der HTTP-Server lauscht.
    pub bind_addr: String,
}

impl Config {
    /// Liest die Konfiguration aus der Umgebung.
    ///
    /// `DATABASE_URL` ist Pflicht; `BIND_ADDR` hat einen Standard.
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL ist nicht gesetzt".to_string())?;
        let bind_addr = env::var("BIND_ADDR")
            .unwrap_or_else(|_| "127.0.0.1:8787".to_string());
        Ok(Self {
            database_url,
            bind_addr,
        })
    }
}
