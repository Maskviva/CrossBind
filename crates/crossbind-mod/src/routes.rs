use bedrock_translator::{build_registry, live_registry, registry_through, versions, Registry};

pub const PIER_SERVER: u32 = 2225;
const TESTED_THROUGH: u32 = 2259;

pub fn select(local: u32, server: u32, setting: Option<&str>) -> Result<Registry, String> {
    for (role, protocol) in [("server", server), ("local host", local)] {
        if !versions::is_translatable(protocol) {
            return Err(format!(
                "unsupported {role} {}",
                versions::describe(protocol)
            ));
        }
    }
    let registry = match setting {
        None if !cfg!(feature = "client") && server == PIER_SERVER => {
            registry_through(server, TESTED_THROUGH)
        }
        None | Some("0") => live_registry(server, false),
        Some("1") => build_registry(server),
        Some(_) => return Err("CROSSBIND_EXPERIMENTAL must be unset, 0 or 1".into()),
    };
    let active = |r: &Registry| r.supported_clients().len() > 1 && r.chain(local).is_some();
    if active(&registry) {
        return Ok(registry);
    }
    let reason = if !active(&build_registry(server)) {
        "missing adjacent translation steps"
    } else if setting == Some("0") {
        "routes restricted by CROSSBIND_EXPERIMENTAL=0"
    } else {
        "routes require CROSSBIND_EXPERIMENTAL=1 on this host"
    };
    Err(format!("{reason} (local {local}, server {server})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(feature = "client"))]
    #[test]
    fn pier_server_registers_tested_routes_without_an_environment_override() {
        let routes = select(2225, 2225, None).unwrap();
        assert_eq!(routes.chain(859).unwrap().len(), 10);
        assert_eq!(routes.chain(2193).unwrap().len(), 1);
        assert!(routes.chain(2225).unwrap().is_empty());
        assert_eq!(routes.chain(2259).unwrap().len(), 1);
        assert!(routes
            .supported_clients()
            .iter()
            .all(|v| *v <= TESTED_THROUGH));
    }

    #[cfg(feature = "client")]
    #[test]
    fn client_does_not_inherit_pier_server_defaults() {
        assert!(select(2225, 2225, None).is_err());
        assert!(select(2225, 2193, None).is_err());
        assert!(select(2225, 2193, Some("1")).is_ok());
    }

    #[test]
    fn explicit_restrictions_and_unsupported_hosts_have_distinct_diagnostics() {
        assert!(select(2225, 2225, Some("0")).is_err_and(|e| e.contains("EXPERIMENTAL=0")));
        assert!(select(2225, 2225, Some("1")).is_ok());
        assert!(select(2225, 2225, Some("invalid")).is_err());
        assert!(select(9999, 9999, None).is_err_and(|e| e.contains("unsupported server")));
        assert!(select(2193, 2193, None).is_err_and(|e| e.contains("EXPERIMENTAL=1")));
        assert!(select(2168, 2168, None).unwrap().chain(2193).is_none());
    }
}
