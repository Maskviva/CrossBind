use super::frames::{invalid, serve};
use super::properties::{Config, Network};
use super::routes::PIER_SERVER;
use levilamina::{ModContext, ModDir};
use std::io::{self, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub struct Bridge {
    child: Child,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn command(
    path: &std::path::Path,
    config: &Config,
    server: u32,
    clients: &[u32],
) -> io::Result<Command> {
    if server != PIER_SERVER || config.online || config.network != Network::NetherNet {
        return Err(io::Error::other(
            "local bridge requires an offline 2225 NetherNet test instance",
        ));
    }
    let mut cmd = Command::new(path);
    cmd.arg(config.network.name())
        .arg(config.port.to_string())
        .arg(
            clients
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(","),
        );
    Ok(cmd)
}

pub fn enable(ctx: &ModContext, config: &Config, server: u32, clients: Vec<u32>) -> Option<Bridge> {
    let logger = ctx.logger();
    if std::env::var_os("CROSSBIND_LOCAL_BRIDGE_PORT").is_some() {
        logger.warn("CROSSBIND_LOCAL_BRIDGE_PORT is obsolete and ignored; set CROSSBIND_LOCAL_BRIDGE=1 to share server-port");
    }
    if std::env::var("CROSSBIND_LOCAL_BRIDGE").as_deref() != Ok("1") {
        logger.info("local transport bridge off; no additional listener");
        return None;
    }
    if config.network != Network::NetherNet {
        logger.warn("local bridge disabled: only RakNet -> NetherNet is supported; preserving native transport");
        return None;
    }
    let frontend = "raknet";
    let port = config.port;
    let result = ctx
        .host()
        .dir(ModDir::Mod)
        .map_err(io::Error::other)
        .and_then(|dir| {
            let path = dir.join("crossbind-transport.exe").canonicalize()?;
            launch(command(&path, config, server, &clients)?, server, clients)
        });
    match result {
        Ok(bridge) => {
            logger.warn(&format!("local test bridge ready: {frontend} 127.0.0.1:{port} -> {} 127.0.0.1:{port}; shared server-port; single test identity CBLab", config.network.name()));
            Some(bridge)
        }
        Err(err) => {
            logger.warn(&format!("local bridge disabled for {frontend} 127.0.0.1:{port}: {err}; no fallback port; preserving native transport"));
            None
        }
    }
}

fn launch(mut cmd: Command, server: u32, clients: Vec<u32>) -> io::Result<Bridge> {
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut bridge = Bridge {
        child: cmd.spawn()?,
        worker: None,
    };
    let mut input = bridge.child.stdout.take().ok_or_else(invalid)?;
    let output = bridge.child.stdin.take().ok_or_else(invalid)?;
    let (ready, ack) = mpsc::sync_channel(1);
    bridge.worker = Some(
        thread::Builder::new()
            .name("crossbind-transport".into())
            .spawn(move || {
                let mut magic = [0; 4];
                if input.read_exact(&mut magic).is_ok()
                    && &magic == b"CBT1"
                    && ready.send(()).is_ok()
                {
                    if let Err(err) = serve(input, output, server, &clients, None) {
                        eprintln!("crossbind: local bridge stopped: {err}");
                    }
                }
            })?,
    );
    ack.recv_timeout(Duration::from_secs(5))
        .map_err(|_| io::Error::other("helper failed to bind or did not acknowledge startup"))?;
    Ok(bridge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::properties::parse;

    #[test]
    fn shared_port_only_uses_the_configured_endpoint() {
        let path = std::path::Path::new("crossbind-transport.exe");
        for (network, port) in [("raknet", "32765"), ("nethernet", "32225")] {
            let text = format!("transport={network}\nserver-port={port}\nserver-portv6=31234\nserver-udp-ports=32123\nonline-mode=false");
            let config = parse(&text, 2225, "1.26.60.6").unwrap();
            if network == "raknet" {
                assert!(command(path, &config, 2225, &[2193, 2225]).is_err());
                continue;
            }
            let cmd = command(path, &config, 2225, &[2193, 2225]).unwrap();
            let args: Vec<_> = cmd.get_args().collect();
            assert_eq!(args.len(), 3);
            assert_eq!(args[0], network);
            assert_eq!(args[1], port);
            assert_eq!(args[2], "2193,2225");
            assert!(command(path, &config, 2259, &[2225]).is_err());
        }
        let default = parse("online-mode=false", 2225, "1.26.60.6").unwrap();
        let cmd = command(path, &default, 2225, &[2225]).unwrap();
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args[0], "nethernet");
        assert_eq!(args[1], "19132");
    }

    #[test]
    fn online_hosts_cannot_start_a_bridge() {
        for raw in [
            "server-port=32225",
            "transport=nethernet",
            "online-mode=true\ntransport=raknet",
        ] {
            let config = parse(raw, 2225, "1.26.60.6").unwrap();
            assert!(command(std::path::Path::new("helper"), &config, 2225, &[2225]).is_err());
        }
    }
}
