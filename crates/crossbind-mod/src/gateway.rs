mod frames;
mod properties;
mod routes;

use bedrock_translator::versions;
use properties::{Config, Network};
use routes::PIER_SERVER;
use std::env;
use std::io::{self, Read};
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

const CAP: usize = 16;

fn range(text: &str) -> Option<(u16, u16)> {
    let (a, b) = text.split_once('-').unwrap_or((text, text));
    let (a, b) = (a.parse().ok()?, b.parse().ok()?);
    (a > 0 && a <= b).then_some((a, b))
}

fn check_ports(spec: &str, port: u16) -> Result<(), &'static str> {
    if spec.is_empty() {
        return Ok(());
    }
    let invalid = "invalid server-udp-ports";
    let (public, local) = spec.rsplit_once(':').unwrap_or((spec, spec));
    let public = match public.rsplit_once(':') {
        Some((ip, ports)) => {
            let ip = ip
                .strip_prefix('[')
                .and_then(|v| v.strip_suffix(']'))
                .unwrap_or(ip);
            ip.parse::<IpAddr>().map_err(|_| invalid)?;
            ports
        }
        None => public,
    };
    let (a, b) = range(public).ok_or(invalid)?;
    let (c, d) = range(local).ok_or(invalid)?;
    if b - a != d - c {
        return Err(invalid);
    }
    if (a..=b).contains(&port) || (c..=d).contains(&port) {
        return Err("server-udp-ports overlaps server-port; reserve a separate NetherNet UDP data port before starting the gateway");
    }
    Ok(())
}

fn validate(cfg: &Config, version: &str) -> Result<Ipv4Addr, &'static str> {
    if versions::resolve(version) != Some(PIER_SERVER) || cfg.network != Network::NetherNet {
        return Err("requires a 1.26.60 (2225) NetherNet backend");
    }
    if cfg.online {
        return Err("requires an existing offline lab with explicit online-mode=false");
    }
    check_ports(&cfg.udp_ports, cfg.port)?;
    match cfg.bind_ip.as_str() {
        "" => Ok(Ipv4Addr::UNSPECIFIED),
        addr => addr
            .parse::<Ipv4Addr>()
            .ok()
            .filter(|ip| ip.is_unspecified() || ip.is_loopback() || ip.is_private())
            .ok_or("server-ip must be empty, 0.0.0.0, loopback or a private local IPv4 address"),
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let path = PathBuf::from(args.next().unwrap_or_else(|| "server.properties".into()));
    if args.next().is_some() {
        return Err("usage: crossbind-gateway [server.properties]".into());
    }
    let version = env::var("CROSSBIND_SERVER_VERSION")
        .map_err(|_| "set CROSSBIND_SERVER_VERSION to the actual BDS version")?;
    let cfg =
        properties::read(&path, PIER_SERVER, "").map_err(|e| format!("{}: {e}", path.display()))?;
    let ip = validate(&cfg, &version)?;
    let clients = routes::select(PIER_SERVER, PIER_SERVER, None)?.supported_clients();
    let protocols = clients
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let max = cfg.players.min(CAP);
    let helper = env::current_exe()?
        .with_file_name(format!("crossbind-transport{}", env::consts::EXE_SUFFIX));
    let mut child = Command::new(helper)
        .arg("gateway")
        .arg(ip.to_string())
        .arg(cfg.port.to_string())
        .arg(max.to_string())
        .arg(&protocols)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let mut input = child.stdout.take().ok_or_else(frames::invalid)?;
    let output = child.stdin.take().ok_or_else(frames::invalid)?;
    let result = (|| -> io::Result<()> {
        let mut magic = [0u8; 4];
        input.read_exact(&mut magic)?;
        if &magic != b"CBT2" {
            return Err(frames::invalid());
        }
        eprintln!("[crossbind-gateway] RakNet UDP port {} bound; backend {} ({}) 2225, max sessions {max}, protocols {protocols}", cfg.port, cfg.network.name(), cfg.source());
        frames::serve(input, output, PIER_SERVER, &clients, Some(max))
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result.map_err(|e| format!("transport startup or translation pipe failed: {e} ({status})"))?;
    Err(format!("transport stopped unexpectedly ({status})").into())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("[crossbind-gateway] {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_offline_nethernet_2225_with_local_ipv4() {
        let config = |text| properties::parse(text, 2225, "").unwrap();
        for text in [
            "",
            "online-mode=true",
            "online-mode=false\ntransport=raknet",
            "online-mode=false\nserver-ip=::1",
            "online-mode=false\nserver-ip=203.0.113.1",
        ] {
            assert!(validate(&config(text), "2225").is_err());
        }
        let cfg = config("online-mode=false\nmax-players=3\nserver-ip=127.0.0.1\nserver-port=32225\nserver-udp-ports=19132");
        assert_eq!(cfg.players, 3);
        assert_eq!(validate(&cfg, "1.26.60").unwrap(), Ipv4Addr::LOCALHOST);
        assert!(validate(&cfg, "2259").is_err());
        assert_eq!(
            validate(&config("online-mode=false"), "2225").unwrap(),
            Ipv4Addr::UNSPECIFIED
        );
    }

    #[test]
    fn guards_both_local_and_public_nethernet_data_ranges() {
        for spec in [
            "19132",
            "19132:19133",
            "19133:19132",
            "19131-19135",
            "192.0.2.1:29000-29003:19130-19133",
            "0",
            "19135-19133",
            "a:123",
            "19134-19135:19136",
        ] {
            assert!(check_ports(spec, 19132).is_err(), "{spec}");
        }
        for spec in [
            "",
            "19133",
            "19133-19136",
            "19136:19133",
            "[2001:db8::1]:20000-20010:30000-30010",
        ] {
            assert!(check_ports(spec, 19132).is_ok(), "{spec}");
        }
    }
}
