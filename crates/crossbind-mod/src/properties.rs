use std::path::Path;

const NETHERNET_DEFAULT: u32 = 2193;
const LAST_RAKNET_OVERRIDE: u32 = 2225;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Network {
    RakNet,
    NetherNet,
}

impl Network {
    pub fn name(self) -> &'static str {
        match self {
            Self::RakNet => "raknet",
            Self::NetherNet => "nethernet",
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
enum Source {
    Configured,
    Inferred,
    BuildFallback,
    Required,
}

#[derive(Debug, Eq, PartialEq)]
pub struct Config {
    pub network: Network,
    pub port: u16,
    pub online: bool,
    pub bind_ip: String,
    pub udp_ports: String,
    pub players: usize,
    source: Source,
}

impl Config {
    pub fn source(&self) -> &'static str {
        match self.source {
            Source::Configured => "configured",
            Source::Inferred => "inferred; key absent",
            Source::BuildFallback => "inferred; key absent; BDS 1.26.51.1 fallback",
            Source::Required => "required; ignored legacy transport=raknet",
        }
    }
}

pub(super) fn parse(text: &str, protocol: u32, build: &str) -> Result<Config, String> {
    let mut transport = None;
    let mut port = None;
    let mut online = None;
    let mut bind_ip = None;
    let mut udp_ports = None;
    let mut players = None;
    for (line, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let raw = raw.trim();
        if raw.is_empty() || raw.starts_with(['#', ';', '!']) {
            continue;
        }
        let (key, value) = raw.split_once('=').unwrap_or((raw, ""));
        let slot = match key.trim() {
            "transport" => &mut transport,
            "server-port" => &mut port,
            "online-mode" => &mut online,
            "server-ip" => &mut bind_ip,
            "server-udp-ports" => &mut udp_ports,
            "max-players" => &mut players,
            _ => continue,
        };
        if slot.replace(value.trim()).is_some() {
            return Err(format!("duplicate {} at line {}", key.trim(), line + 1));
        }
    }
    let (network, source) = match transport {
        Some("raknet") if protocol > LAST_RAKNET_OVERRIDE => (Network::NetherNet, Source::Required),
        Some("raknet") => (Network::RakNet, Source::Configured),
        Some("nethernet") => (Network::NetherNet, Source::Configured),
        Some(_) => return Err("transport must be raknet or nethernet".into()),
        None if protocol == 2193 && matches!(build, "1.26.51.1" | "v1.26.51.1") => {
            (Network::RakNet, Source::BuildFallback)
        }
        None if protocol >= NETHERNET_DEFAULT => (Network::NetherNet, Source::Inferred),
        None => (Network::RakNet, Source::Inferred),
    };
    let port = port
        .unwrap_or("19132")
        .parse::<u16>()
        .ok()
        .filter(|p| *p != 0)
        .ok_or("invalid server-port")?;
    let online = match online {
        Some("false") => false,
        Some("true") | None => true,
        Some(_) => return Err("invalid online-mode".into()),
    };
    Ok(Config {
        network,
        port,
        online,
        bind_ip: bind_ip.unwrap_or_default().into(),
        udp_ports: udp_ports.unwrap_or_default().into(),
        players: players
            .unwrap_or("10")
            .parse::<usize>()
            .ok()
            .filter(|n| *n != 0)
            .ok_or("invalid max-players")?,
        source,
    })
}

pub fn read(path: &Path, protocol: u32, build: &str) -> Result<Config, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    parse(&text, protocol, build)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_value_wins_where_bds_still_honors_it() {
        let text = "\u{feff} # transport=raknet\r\n\r\n transport = nethernet \r\nserver-port=29259\r\nonline-mode=false\r\n;transport=raknet\n";
        assert_eq!(
            parse(text, 1001, "").unwrap(),
            Config {
                network: Network::NetherNet,
                port: 29259,
                online: false,
                players: 10,
                bind_ip: String::new(),
                udp_ports: String::new(),
                source: Source::Configured,
            }
        );
        for protocol in [2193, 2225] {
            assert_eq!(
                parse("\u{feff}transport=raknet", protocol, "")
                    .unwrap()
                    .network,
                Network::RakNet
            );
        }
        let stale = parse("transport=raknet\nserver-port=32225", 2259, "1.26.70.3").unwrap();
        assert_eq!(stale.network, Network::NetherNet);
        assert_eq!(stale.source, Source::Required);
        assert_eq!(stale.port, 32225);
        assert!(parse("transport=udp", 2259, "").is_err());
    }

    #[test]
    fn observed_26_51_fallback_only_applies_to_an_exact_build_with_no_key() {
        let build = "1.26.51.1";
        let missing = parse("server-port=29193", 2193, build).unwrap();
        assert_eq!(missing.network, Network::RakNet);
        assert_eq!(missing.source, Source::BuildFallback);
        let configured = parse("transport=nethernet", 2193, build).unwrap();
        assert_eq!(configured.network, Network::NetherNet);
        assert_eq!(configured.source, Source::Configured);
        assert_eq!(
            parse("", 2193, "1.26.50").unwrap().network,
            Network::NetherNet
        );
        assert_eq!(parse("", 2225, build).unwrap().network, Network::NetherNet);
        assert!(parse("transport=", 2193, build).is_err());
    }

    #[test]
    fn pier_server_without_transport_keeps_custom_port_and_online_default() {
        let text = "\u{feff}#transport=raknet\r\nserver-port=32225\r\nserver-portv6=32226\r\n";
        let config = parse(text, 2225, "1.26.60.6").unwrap();
        assert_eq!(config.network, Network::NetherNet);
        assert_eq!(config.source, Source::Inferred);
        assert_eq!(config.port, 32225);
        assert!(config.online);
    }

    #[test]
    fn absent_is_distinct_from_invalid_or_unreadable() {
        for (protocol, network) in [
            (860, Network::RakNet),
            (2169, Network::RakNet),
            (2193, Network::NetherNet),
            (2225, Network::NetherNet),
            (2259, Network::NetherNet),
        ] {
            assert_eq!(
                parse("server-name=transport=raknet", protocol, "").unwrap(),
                Config {
                    network,
                    port: 19132,
                    online: true,
                    players: 10,
                    bind_ip: String::new(),
                    udp_ports: String::new(),
                    source: Source::Inferred,
                }
            );
        }
        for text in [
            "transport=",
            "transport=udp",
            "transport",
            "transport=raknet\ntransport=nethernet",
            "server-port=0",
            "server-port=65536",
            "online-mode=invalid",
            "max-players=0",
            "server-ip=\nserver-ip=127.0.0.1",
            "server-udp-ports=19133\nserver-udp-ports=19134",
            "online-mode=true\nonline-mode=false",
        ] {
            assert!(parse(text, 2225, "").is_err());
        }
        assert!(read(
            Path::new("no-such-crossbind-file/server.properties"),
            2225,
            ""
        )
        .is_err());
    }
}
