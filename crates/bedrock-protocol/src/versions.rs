#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub protocol: u32,
    pub name: &'static str,
}

pub const VERSIONS: &[Version] = &[
    Version {
        protocol: 2259,
        name: "1.26.70",
    },
    Version {
        protocol: 2225,
        name: "1.26.60",
    },
    Version {
        protocol: 2193,
        name: "1.26.50",
    },
    Version {
        protocol: 2169,
        name: "1.26.45",
    },
    Version {
        protocol: 2168,
        name: "1.26.40",
    },
    Version {
        protocol: 1001,
        name: "1.26.30",
    },
    Version {
        protocol: 975,
        name: "1.26.20",
    },
    Version {
        protocol: 944,
        name: "1.26.10",
    },
    Version {
        protocol: 924,
        name: "1.26.0",
    },
    Version {
        protocol: 898,
        name: "1.21.130",
    },
    Version {
        protocol: 860,
        name: "1.21.124",
    },
    Version {
        protocol: 859,
        name: "1.21.120",
    },
    Version {
        protocol: 844,
        name: "1.21.111",
    },
    Version {
        protocol: 827,
        name: "1.21.100",
    },
    Version {
        protocol: 819,
        name: "1.21.93",
    },
    Version {
        protocol: 818,
        name: "1.21.90",
    },
    Version {
        protocol: 800,
        name: "1.21.80",
    },
    Version {
        protocol: 786,
        name: "1.21.70",
    },
    Version {
        protocol: 776,
        name: "1.21.60",
    },
    Version {
        protocol: 766,
        name: "1.21.50",
    },
    Version {
        protocol: 748,
        name: "1.21.40",
    },
    Version {
        protocol: 729,
        name: "1.21.30",
    },
];

pub fn resolve(input: &str) -> Option<u32> {
    let input = input.trim();
    if !input.is_empty() && input.bytes().all(|c| c.is_ascii_digit()) {
        let protocol = input.parse().ok()?;
        return name_of(protocol).map(|_| protocol);
    }
    VERSIONS
        .iter()
        .find(|v| v.name == input)
        .map(|v| v.protocol)
        .or_else(|| crate::catalog::protocol_for_build(input))
}

pub fn name_of(protocol: u32) -> Option<&'static str> {
    VERSIONS
        .iter()
        .find(|v| v.protocol == protocol)
        .map(|v| v.name)
}

pub fn describe(protocol: u32) -> String {
    match name_of(protocol) {
        Some(name) => format!("{name} (protocol {protocol})"),
        None => format!("protocol {protocol}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_table_is_sorted_and_unique() {
        for pair in VERSIONS.windows(2) {
            assert!(
                pair[0].protocol > pair[1].protocol,
                "VERSIONS must be strictly descending: {} then {}",
                pair[0].protocol,
                pair[1].protocol
            );
        }
    }

    #[test]
    fn names_below_924_match_gophertunnel_history_not_1_25_x() {
        for (protocol, name) in [
            (898, "1.21.130"),
            (860, "1.21.124"),
            (859, "1.21.120"),
            (844, "1.21.111"),
            (827, "1.21.100"),
            (819, "1.21.93"),
            (818, "1.21.90"),
            (800, "1.21.80"),
            (786, "1.21.70"),
            (776, "1.21.60"),
            (766, "1.21.50"),
            (748, "1.21.40"),
            (729, "1.21.30"),
        ] {
            assert_eq!(name_of(protocol), Some(name), "protocol {protocol}");
            assert!(
                !name_of(protocol).unwrap().starts_with("1.25."),
                "gophertunnel's history has no 1.25.x release; the real line \
                 runs 1.21.130 -> 1.26.0 with nothing between them",
            );
        }
    }
}
