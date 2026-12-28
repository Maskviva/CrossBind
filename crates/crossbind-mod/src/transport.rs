use super::properties::{read, Config};
use levilamina::prelude::ModContext;

pub fn load(ctx: &ModContext) -> Option<Config> {
    let logger = ctx.logger();
    let path = match std::env::current_exe() {
        Ok(exe) => exe.with_file_name("server.properties"),
        Err(err) => {
            logger.warn(&format!(
                "cannot locate server.properties: {err}; native negotiation and bridge disabled"
            ));
            return None;
        }
    };
    let build = ctx.host().bds_version().unwrap_or_default();
    let result = ctx
        .host()
        .protocol_version()
        .map_err(|e| e.to_string())
        .and_then(|protocol| read(&path, protocol, build.trim()));
    match result {
        Ok(config) => {
            let source = config.source();
            logger.info(&format!(
                "{}: transport={} ({source}), server-port={}, online-mode={}",
                path.display(),
                config.network.name(),
                config.port,
                config.online
            ));
            Some(config)
        }
        Err(err) => {
            logger.warn(&format!(
                "{}: {err}; preserving native transport, native negotiation and bridge disabled",
                path.display()
            ));
            None
        }
    }
}
