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

pub fn build_nickname(clan_tag: &str, prefix: Option<&str>, base_name: &str) -> String {
    let nickname = match prefix {
        Some(prefix) => format!("{clan_tag} {prefix} {base_name}"),
        None => format!("{clan_tag} {base_name}"),
    };

    truncate_nickname(nickname)
}

pub fn compute_nickname(
    current_display: Option<&str>,
    fallback_username: &str,
    member_role_ids: &[u64],
    config: &Config,
    resolved_roles: &[ResolvedRole],
) -> String {
    let known_prefixes = config.known_prefixes();
    let base_name = current_display
        .map(|display| extract_base_name(display, &config.guild.clan_tag, &known_prefixes))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| fallback_username.to_string());

    let prefix = resolve_prefix(member_role_ids, resolved_roles);
    build_nickname(&config.guild.clan_tag, prefix, &base_name)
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
    use crate::config::{GuildConfig, RoleEntry};

    fn test_config() -> Config {
        Config {
            guild: GuildConfig {
                id: 1,
                clan_tag: "[CLAN]".to_string(),
            },
            roles: vec![
                RoleEntry {
                    name: Some("master".to_string()),
                    id: Some(100),
                    prefix: Some("☆☆☆".to_string()),
                },
                RoleEntry {
                    name: Some("officer".to_string()),
                    id: Some(200),
                    prefix: Some("★★".to_string()),
                },
                RoleEntry {
                    name: Some("member".to_string()),
                    id: Some(300),
                    prefix: None,
                },
            ],
        }
    }

    fn test_resolved_roles() -> Vec<ResolvedRole> {
        vec![
            ResolvedRole {
                role_id: 100,
                prefix: "☆☆☆".to_string(),
                priority: 0,
            },
            ResolvedRole {
                role_id: 200,
                prefix: "★★".to_string(),
                priority: 1,
            },
        ]
    }

    #[test]
    fn extracts_base_name_with_clan_and_prefix() {
        let prefixes = vec!["☆☆☆".to_string(), "★★".to_string()];
        let base = extract_base_name("[CLAN] ☆☆☆ Alice", "[CLAN]", &prefixes);
        assert_eq!(base, "Alice");
    }

    #[test]
    fn extracts_base_name_without_prefix() {
        let prefixes = vec!["☆☆☆".to_string()];
        let base = extract_base_name("[CLAN] Alice", "[CLAN]", &prefixes);
        assert_eq!(base, "Alice");
    }

    #[test]
    fn resolves_highest_priority_role() {
        let resolved = test_resolved_roles();
        let prefix = resolve_prefix(&[300, 200, 100], &resolved);
        assert_eq!(prefix, Some("☆☆☆"));
    }

    #[test]
    fn resolves_second_priority_when_top_missing() {
        let resolved = test_resolved_roles();
        let prefix = resolve_prefix(&[300, 200], &resolved);
        assert_eq!(prefix, Some("★★"));
    }

    #[test]
    fn no_prefix_when_only_non_prefix_roles() {
        let resolved = test_resolved_roles();
        let prefix = resolve_prefix(&[300], &resolved);
        assert_eq!(prefix, None);
    }

    #[test]
    fn builds_nickname_with_prefix() {
        let nickname = build_nickname("[CLAN]", Some("☆☆☆"), "Alice");
        assert_eq!(nickname, "[CLAN] ☆☆☆ Alice");
    }

    #[test]
    fn builds_nickname_without_prefix() {
        let nickname = build_nickname("[CLAN]", None, "Alice");
        assert_eq!(nickname, "[CLAN] Alice");
    }

    #[test]
    fn updates_wrong_prefix() {
        let config = test_config();
        let resolved = test_resolved_roles();
        let nickname = compute_nickname(
            Some("[CLAN] ★★ Alice"),
            "Alice",
            &[100],
            &config,
            &resolved,
        );
        assert_eq!(nickname, "[CLAN] ☆☆☆ Alice");
    }

    #[test]
    fn leaves_correct_nickname_unchanged() {
        let config = test_config();
        let resolved = test_resolved_roles();
        let nickname = compute_nickname(
            Some("[CLAN] ☆☆☆ Alice"),
            "Alice",
            &[100],
            &config,
            &resolved,
        );
        assert_eq!(nickname, "[CLAN] ☆☆☆ Alice");
    }
}