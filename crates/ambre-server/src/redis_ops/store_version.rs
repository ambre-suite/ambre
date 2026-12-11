//! The boot reads the primaries of a cluster, and refuses a store whose
//! oldest primary runs a version under the minimum.

use super::*;

/// A Redis server version, read from the `redis_version` line of `INFO server`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StoreVersion {
    pub major: u16,
    pub minor: u16,
}

/// The oldest Redis the relay runs on. The presence and session scripts call
/// `HEXPIRE`, which Redis 7.4 introduced (`SRV-241`).
pub const MIN_STORE_VERSION: StoreVersion = StoreVersion { major: 7, minor: 4 };

/// Reads the server version from an `INFO server` reply.
///
/// Answers `None` when the reply has no `redis_version` line, or when the line
/// does not start with `major.minor`.
pub fn parse_store_version(info: &str) -> Option<StoreVersion> {
    let version = info
        .lines()
        .find_map(|line| line.trim().strip_prefix("redis_version:"))?;
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some(StoreVersion { major, minor })
}

/// Refuses an `INFO server` reply that names no version, or a version older
/// than [`MIN_STORE_VERSION`].
pub(super) fn check_store_version(info: &str) -> Result<StoreVersion, AppError> {
    let version = parse_store_version(info).ok_or_else(|| {
        AppError::Redis(crate::error::FaultText::bare(
            "INFO server names no redis_version",
        ))
    })?;
    if version < MIN_STORE_VERSION {
        return Err(AppError::Redis(crate::error::FaultText::of(
            "the store is too old for HEXPIRE",
            format_args!(
                "Redis {}.{}, and the relay needs {}.{} or later",
                version.major, version.minor, MIN_STORE_VERSION.major, MIN_STORE_VERSION.minor
            ),
        )));
    }
    Ok(version)
}

/// One connection to each primary node of the store. A command that reads one
/// node alone needs them: a sweep of the keyspace (`SRV-255`), or the version
/// of each server. A single server is its own one primary, and the call hands
/// back the same client.
///
/// On a cluster the call reads `CLUSTER NODES`. It opens a connection of its
/// own to each primary that serves a slot, with the credentials of `redis`.
/// The caller drops them once the sweep ends.
///
/// # Errors
///
/// `AppError::Redis` when the cluster does not answer, names no primary, or
/// one primary refuses the connection.
pub async fn primaries(redis: &Client) -> Result<Vec<Client>, AppError> {
    use rustis::client::ServerConfig;
    use rustis::commands::ClusterCommands;
    if !matches!(redis.config().server, ServerConfig::Cluster(_)) {
        return Ok(vec![redis.clone()]);
    }
    let nodes: String = redis
        .cluster_nodes()
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("CLUSTER NODES", e)))?;
    let servers = primary_servers(&nodes);
    if servers.is_empty() {
        return Err(AppError::Redis(crate::error::FaultText::bare(
            "CLUSTER NODES names no primary",
        )));
    }
    let mut clients = Vec::with_capacity(servers.len());
    for server in servers {
        let mut config = redis.config().clone();
        config.server = server;
        clients.push(Client::connect(config).await.map_err(|e| {
            AppError::Redis(crate::error::FaultText::of("connect to a primary", e))
        })?);
    }
    Ok(clients)
}

/// The primaries a `CLUSTER NODES` reply names: each node flagged `master`
/// that serves at least one slot, and is neither failed nor without an
/// address. A replica, and a primary that serves no slot, hold no key a sweep
/// owes a read.
pub(super) fn primary_servers(nodes: &str) -> Vec<rustis::client::ServerConfig> {
    nodes
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let (address, flags) = (fields.get(1)?, fields.get(2)?);
            let flags: Vec<&str> = flags.split(',').collect();
            let primary = flags.contains(&"master")
                && !flags
                    .iter()
                    .any(|flag| matches!(*flag, "fail" | "fail?" | "noaddr" | "handshake"));
            // The ninth field and on are the slots the node serves.
            if !primary || fields.len() <= 8 {
                return None;
            }
            // `ip:port@cport`, then an optional `,hostname`. An IPv6 address
            // holds colons of its own, so the port is the part after the last.
            let endpoint = address.split(['@', ',']).next()?;
            let (host, port) = endpoint.rsplit_once(':')?;
            Some(rustis::client::ServerConfig::Standalone {
                host: host
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .to_owned(),
                port: port.parse().ok()?,
            })
        })
        .collect()
}

/// Refuses to boot on a Redis older than [`MIN_STORE_VERSION`] (`SRV-241`).
///
/// An older server accepts the connection and every other script. The failure
/// would then surface only at the first presence sample, as an unknown command.
///
/// # Errors
///
/// `AppError::Redis` when `INFO` fails, names no version, or names an older one.
///
/// A cluster answers for each primary, and the oldest one decides.
pub async fn require_store_version(redis: &Client) -> Result<StoreVersion, AppError> {
    let mut oldest = None;
    for node in primaries(redis).await? {
        let info: String = node
            .info([InfoSection::Server])
            .await
            .map_err(|e| AppError::Redis(crate::error::FaultText::of("INFO server", e)))?;
        let version = check_store_version(&info)?;
        oldest = Some(oldest.map_or(version, |o: StoreVersion| o.min(version)));
    }
    oldest.ok_or_else(|| AppError::Redis(crate::error::FaultText::bare("no primary answered INFO")))
}
