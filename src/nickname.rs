use crate::config::Config;

const DISCORD_NICKNAME_LIMIT: usize = 32;

#[derive(Debug, Clone)]
pub struct ResolvedRole {
    pub role_id: u64,
    pub prefix: String,
    pub priority: usize,
}

/// Strip the clan tag and any configured role prefix, returning the base display name.
pub fn extract_base_name(display: &str, clan_tag: &str, known_prefixes: &[String]) -> String {
    let mut name = display.trim().to_string();

    if let Some(rest) = name.strip_prefix(clan_tag) {
        name = rest.trim_start().to_string();
    }

    let mut prefixes: Vec<&str> = known_prefixes.iter().map(String::as_str).collect();
    prefixes.sort_by_key(|prefix| std::cmp::Reverse(prefix.len()));

    for prefix in prefixes {
        if let Some(rest) = name.strip_prefix(prefix) {
            name = rest.trim_start().to_string();
            break;
        }
    }

    name
}

pub fn resolve_prefix<'a>(
    member_role_ids: &[u64],
    resolved_roles: &'a [ResolvedRole],
) -> Option<&'a str> {
    resolved_roles
        .iter()
        .filter(|role| member_role_ids.contains(&role.role_id))
        .min_by_key(|role| role.priority)
        .map(|role| role.prefix.as_str())
}

pub fn build_nickname(
    clan_tag: Option<&str>,
    prefix: Option<&str>,
    base_name: &str,
) -> String {
    let nickname = match (clan_tag, prefix) {
        (Some(clan_tag), Some(prefix)) => format!("{clan_tag} {prefix} {base_name}"),
        (Some(clan_tag), None) => format!("{clan_tag} {base_name}"),
        (None, Some(prefix)) => format!("{prefix} {base_name}"),
        (None, None) => base_name.to_string(),
    };

    truncate_nickname(nickname)
}

pub fn compute_nickname(
    current_display: Option<&str>,
    fallback_username: &str,
    member_role_ids: &[u64],
    config: &Config,
    resolved_roles: &[ResolvedRole],
    clan_role_configured: bool,
    has_clan_role: bool,
) -> String {
    let known_prefixes = config.known_prefixes();
    let had_clan_tag = current_display
        .is_some_and(|display| display.trim().starts_with(&config.guild.clan_tag));

    let base_name = current_display
        .map(|display| extract_base_name(display, &config.guild.clan_tag, &known_prefixes))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| fallback_username.to_string());

    let prefix = resolve_prefix(member_role_ids, resolved_roles);
    let include_clan_tag = if clan_role_configured {
        has_clan_role
    } else {
        had_clan_tag
    };
    let clan_tag = include_clan_tag.then(|| config.guild.clan_tag.as_str());

    build_nickname(clan_tag, prefix, &base_name)
}

fn truncate_nickname(mut nickname: String) -> String {
    if nickname.len() <= DISCORD_NICKNAME_LIMIT {
        return nickname;
    }

    nickname.truncate(DISCORD_NICKNAME_LIMIT);
    nickname
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BotConfig, GuildConfig, RoleEntry};

    const CLAN_TAG: &str = "[CLAN]";
    const CLAN_ROLE_ID: u64 = 50;
    const MASTER_ROLE_ID: u64 = 100;
    const OFFICER_ROLE_ID: u64 = 200;
    const MEMBER_ROLE_ID: u64 = 300;

    fn test_config() -> Config {
        test_config_with_clan_role(Some("clan".to_string()), Some(CLAN_ROLE_ID))
    }

    fn test_config_with_clan_role(
        clan_role_name: Option<String>,
        clan_role_id: Option<u64>,
    ) -> Config {
        Config {
            guild: GuildConfig {
                id: 1,
                clan_tag: CLAN_TAG.to_string(),
                clan_role_name,
                clan_role_id,
            },
            bot: BotConfig::default(),
            roles: vec![
                RoleEntry {
                    name: Some("master".to_string()),
                    id: Some(MASTER_ROLE_ID),
                    prefix: Some("☆☆☆".to_string()),
                },
                RoleEntry {
                    name: Some("officer".to_string()),
                    id: Some(OFFICER_ROLE_ID),
                    prefix: Some("★★".to_string()),
                },
                RoleEntry {
                    name: Some("member".to_string()),
                    id: Some(MEMBER_ROLE_ID),
                    prefix: None,
                },
            ],
        }
    }

    fn test_resolved_roles() -> Vec<ResolvedRole> {
        vec![
            ResolvedRole {
                role_id: MASTER_ROLE_ID,
                prefix: "☆☆☆".to_string(),
                priority: 0,
            },
            ResolvedRole {
                role_id: OFFICER_ROLE_ID,
                prefix: "★★".to_string(),
                priority: 1,
            },
        ]
    }

    fn known_prefixes() -> Vec<String> {
        test_config().known_prefixes()
    }

    struct ComputeScenario {
        name: &'static str,
        current: Option<&'static str>,
        username: &'static str,
        member_roles: &'static [u64],
        clan_role_configured: bool,
        has_clan_role: bool,
        expected: &'static str,
    }

    fn assert_compute_nickname(scenario: ComputeScenario) {
        let config = if scenario.clan_role_configured {
            test_config()
        } else {
            test_config_with_clan_role(None, None)
        };
        let resolved = test_resolved_roles();

        let actual = compute_nickname(
            scenario.current,
            scenario.username,
            scenario.member_roles,
            &config,
            &resolved,
            scenario.clan_role_configured,
            scenario.has_clan_role,
        );

        assert_eq!(
            actual, scenario.expected,
            "scenario failed: {}",
            scenario.name
        );
    }

    mod extract_base_name_tests {
        use super::*;

        #[test]
        fn strips_clan_tag_and_prefix() {
            let base = extract_base_name("[CLAN] ☆☆☆ Alice", CLAN_TAG, &known_prefixes());
            assert_eq!(base, "Alice");
        }

        #[test]
        fn strips_clan_tag_only() {
            let base = extract_base_name("[CLAN] Alice", CLAN_TAG, &known_prefixes());
            assert_eq!(base, "Alice");
        }

        #[test]
        fn strips_prefix_only() {
            let base = extract_base_name("☆☆☆ Alice", CLAN_TAG, &known_prefixes());
            assert_eq!(base, "Alice");
        }

        #[test]
        fn leaves_plain_name_unchanged() {
            let base = extract_base_name("Alice", CLAN_TAG, &known_prefixes());
            assert_eq!(base, "Alice");
        }

        #[test]
        fn strips_longest_prefix_first() {
            let base = extract_base_name("★★ Alice", CLAN_TAG, &known_prefixes());
            assert_eq!(base, "Alice");
        }

        #[test]
        fn trims_surrounding_whitespace() {
            let base = extract_base_name("  [CLAN] ☆☆☆ Alice  ", CLAN_TAG, &known_prefixes());
            assert_eq!(base, "Alice");
        }
    }

    mod resolve_prefix_tests {
        use super::*;

        #[test]
        fn picks_highest_priority_role() {
            let resolved = test_resolved_roles();
            let prefix = resolve_prefix(
                &[MEMBER_ROLE_ID, OFFICER_ROLE_ID, MASTER_ROLE_ID],
                &resolved,
            );
            assert_eq!(prefix, Some("☆☆☆"));
        }

        #[test]
        fn picks_second_priority_when_top_missing() {
            let resolved = test_resolved_roles();
            let prefix = resolve_prefix(&[MEMBER_ROLE_ID, OFFICER_ROLE_ID], &resolved);
            assert_eq!(prefix, Some("★★"));
        }

        #[test]
        fn returns_none_for_non_prefix_roles() {
            let resolved = test_resolved_roles();
            let prefix = resolve_prefix(&[MEMBER_ROLE_ID], &resolved);
            assert_eq!(prefix, None);
        }

        #[test]
        fn returns_none_for_no_roles() {
            let resolved = test_resolved_roles();
            let prefix = resolve_prefix(&[], &resolved);
            assert_eq!(prefix, None);
        }
    }

    mod build_nickname_tests {
        use super::*;

        #[test]
        fn builds_with_clan_tag_and_prefix() {
            assert_eq!(
                build_nickname(Some(CLAN_TAG), Some("☆☆☆"), "Alice"),
                "[CLAN] ☆☆☆ Alice"
            );
        }

        #[test]
        fn builds_with_clan_tag_only() {
            assert_eq!(build_nickname(Some(CLAN_TAG), None, "Alice"), "[CLAN] Alice");
        }

        #[test]
        fn builds_with_prefix_only() {
            assert_eq!(build_nickname(None, Some("☆☆☆"), "Alice"), "☆☆☆ Alice");
        }

        #[test]
        fn builds_base_name_only() {
            assert_eq!(build_nickname(None, None, "Alice"), "Alice");
        }

        #[test]
        fn truncates_to_discord_limit() {
            let long_name = "A".repeat(30);
            let nickname = build_nickname(Some(CLAN_TAG), Some("☆☆☆"), &long_name);
            assert_eq!(nickname.len(), 32);
            assert!(nickname.starts_with("[CLAN] ☆☆☆ "));
        }
    }

    mod compute_nickname_clan_configured_tests {
        use super::*;

        #[test]
        fn all_scenarios() {
            let scenarios = [
                ComputeScenario {
                    name: "clan member without nickname gets clan tag and prefix",
                    current: Some("Alice"),
                    username: "Alice",
                    member_roles: &[CLAN_ROLE_ID, MASTER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: true,
                    expected: "[CLAN] ☆☆☆ Alice",
                },
                ComputeScenario {
                    name: "clan member with clan tag only keeps it",
                    current: Some("[CLAN] Alice"),
                    username: "Alice",
                    member_roles: &[CLAN_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: true,
                    expected: "[CLAN] Alice",
                },
                ComputeScenario {
                    name: "clan member with correct nickname is unchanged",
                    current: Some("[CLAN] ☆☆☆ Alice"),
                    username: "Alice",
                    member_roles: &[CLAN_ROLE_ID, MASTER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: true,
                    expected: "[CLAN] ☆☆☆ Alice",
                },
                ComputeScenario {
                    name: "clan member with wrong prefix is corrected",
                    current: Some("[CLAN] ★★ Alice"),
                    username: "Alice",
                    member_roles: &[CLAN_ROLE_ID, MASTER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: true,
                    expected: "[CLAN] ☆☆☆ Alice",
                },
                ComputeScenario {
                    name: "clan member losing prefixed role keeps clan tag",
                    current: Some("[CLAN] ☆☆☆ Alice"),
                    username: "Alice",
                    member_roles: &[CLAN_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: true,
                    expected: "[CLAN] Alice",
                },
                ComputeScenario {
                    name: "clan member without nickname uses username as base",
                    current: None,
                    username: "Bob",
                    member_roles: &[CLAN_ROLE_ID, MASTER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: true,
                    expected: "[CLAN] ☆☆☆ Bob",
                },
                ComputeScenario {
                    name: "non-clan member without roles is unchanged",
                    current: Some("Alice"),
                    username: "Alice",
                    member_roles: &[MEMBER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: false,
                    expected: "Alice",
                },
                ComputeScenario {
                    name: "non-clan member gets prefix without clan tag",
                    current: Some("Alice"),
                    username: "Alice",
                    member_roles: &[MASTER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: false,
                    expected: "☆☆☆ Alice",
                },
                ComputeScenario {
                    name: "non-clan member without nickname gets prefix from username",
                    current: None,
                    username: "Bob",
                    member_roles: &[MASTER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: false,
                    expected: "☆☆☆ Bob",
                },
                ComputeScenario {
                    name: "non-clan member has clan tag stripped but keeps prefix",
                    current: Some("[CLAN] ☆☆☆ Alice"),
                    username: "Alice",
                    member_roles: &[MASTER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: false,
                    expected: "☆☆☆ Alice",
                },
                ComputeScenario {
                    name: "non-clan member has clan tag and prefix stripped",
                    current: Some("[CLAN] ☆☆☆ Alice"),
                    username: "Alice",
                    member_roles: &[MEMBER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: false,
                    expected: "Alice",
                },
                ComputeScenario {
                    name: "lost clan role and master leaves base name only",
                    current: Some("[CLAN] ☆☆☆ Alice"),
                    username: "Alice",
                    member_roles: &[],
                    clan_role_configured: true,
                    has_clan_role: false,
                    expected: "Alice",
                },
                ComputeScenario {
                    name: "lost clan role only keeps prefix",
                    current: Some("[CLAN] ☆☆☆ Alice"),
                    username: "Alice",
                    member_roles: &[MASTER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: false,
                    expected: "☆☆☆ Alice",
                },
                ComputeScenario {
                    name: "lost master only keeps clan tag",
                    current: Some("[CLAN] ☆☆☆ Alice"),
                    username: "Alice",
                    member_roles: &[CLAN_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: true,
                    expected: "[CLAN] Alice",
                },
                ComputeScenario {
                    name: "officer prefix applied for non-clan member",
                    current: Some("Alice"),
                    username: "Alice",
                    member_roles: &[OFFICER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: false,
                    expected: "★★ Alice",
                },
                ComputeScenario {
                    name: "master wins over officer for clan member",
                    current: Some("[CLAN] ★★ Alice"),
                    username: "Alice",
                    member_roles: &[CLAN_ROLE_ID, OFFICER_ROLE_ID, MASTER_ROLE_ID],
                    clan_role_configured: true,
                    has_clan_role: true,
                    expected: "[CLAN] ☆☆☆ Alice",
                },
            ];

            for scenario in scenarios {
                assert_compute_nickname(scenario);
            }
        }
    }

    mod compute_nickname_clan_unconfigured_tests {
        use super::*;

        #[test]
        fn all_scenarios() {
            let scenarios = [
                ComputeScenario {
                    name: "existing clan tag is preserved without roles",
                    current: Some("[CLAN] Alice"),
                    username: "Alice",
                    member_roles: &[MEMBER_ROLE_ID],
                    clan_role_configured: false,
                    has_clan_role: false,
                    expected: "[CLAN] Alice",
                },
                ComputeScenario {
                    name: "clan tag is not added to plain name",
                    current: Some("Alice"),
                    username: "Alice",
                    member_roles: &[MASTER_ROLE_ID],
                    clan_role_configured: false,
                    has_clan_role: false,
                    expected: "☆☆☆ Alice",
                },
                ComputeScenario {
                    name: "prefix is updated but clan tag is kept",
                    current: Some("[CLAN] ★★ Alice"),
                    username: "Alice",
                    member_roles: &[MASTER_ROLE_ID],
                    clan_role_configured: false,
                    has_clan_role: false,
                    expected: "[CLAN] ☆☆☆ Alice",
                },
                ComputeScenario {
                    name: "stale prefix removed but clan tag is kept",
                    current: Some("[CLAN] ☆☆☆ Alice"),
                    username: "Alice",
                    member_roles: &[MEMBER_ROLE_ID],
                    clan_role_configured: false,
                    has_clan_role: false,
                    expected: "[CLAN] Alice",
                },
                ComputeScenario {
                    name: "plain name without roles stays unchanged",
                    current: Some("Alice"),
                    username: "Alice",
                    member_roles: &[],
                    clan_role_configured: false,
                    has_clan_role: false,
                    expected: "Alice",
                },
                ComputeScenario {
                    name: "no nickname uses username without adding clan tag",
                    current: None,
                    username: "Bob",
                    member_roles: &[MASTER_ROLE_ID],
                    clan_role_configured: false,
                    has_clan_role: false,
                    expected: "☆☆☆ Bob",
                },
                ComputeScenario {
                    name: "correct nickname with clan tag is unchanged",
                    current: Some("[CLAN] ☆☆☆ Alice"),
                    username: "Alice",
                    member_roles: &[MASTER_ROLE_ID],
                    clan_role_configured: false,
                    has_clan_role: false,
                    expected: "[CLAN] ☆☆☆ Alice",
                },
            ];

            for scenario in scenarios {
                assert_compute_nickname(scenario);
            }
        }
    }

    mod guild_config_tests {
        use super::*;

        #[test]
        fn clan_role_configured_with_name() {
            let config = test_config_with_clan_role(Some("clan".to_string()), None);
            assert!(config.guild.clan_role_configured());
        }

        #[test]
        fn clan_role_configured_with_id() {
            let config = test_config_with_clan_role(None, Some(CLAN_ROLE_ID));
            assert!(config.guild.clan_role_configured());
        }

        #[test]
        fn clan_role_not_configured_when_both_missing() {
            let config = test_config_with_clan_role(None, None);
            assert!(!config.guild.clan_role_configured());
        }
    }
}