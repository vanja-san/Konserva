#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Int,
    Bool,
    Enum(&'static [EnumOption]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumOption {
    pub value: &'static str,
    pub label_key: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct FieldDef {
    pub key: &'static str,
    pub kind: FieldKind,
    pub label_key: &'static str,
    pub desc_key: &'static str,
    pub default: &'static str,
}

pub struct SectionDef {
    pub title_key: &'static str,
    pub fields: &'static [FieldDef],
}

static GAMEMODE_OPTIONS: [EnumOption; 4] = [
    EnumOption {
        value: "survival",
        label_key: "prop_opt_survival",
    },
    EnumOption {
        value: "creative",
        label_key: "prop_opt_creative",
    },
    EnumOption {
        value: "adventure",
        label_key: "prop_opt_adventure",
    },
    EnumOption {
        value: "spectator",
        label_key: "prop_opt_spectator",
    },
];

static DIFFICULTY_OPTIONS: [EnumOption; 4] = [
    EnumOption {
        value: "peaceful",
        label_key: "prop_opt_peaceful",
    },
    EnumOption {
        value: "easy",
        label_key: "prop_opt_easy",
    },
    EnumOption {
        value: "normal",
        label_key: "prop_opt_normal",
    },
    EnumOption {
        value: "hard",
        label_key: "prop_opt_hard",
    },
];

static LEVEL_TYPE_OPTIONS: [EnumOption; 5] = [
    EnumOption {
        value: "minecraft:normal",
        label_key: "prop_opt_level_normal",
    },
    EnumOption {
        value: "minecraft:flat",
        label_key: "prop_opt_level_flat",
    },
    EnumOption {
        value: "minecraft:large_biomes",
        label_key: "prop_opt_level_large_biomes",
    },
    EnumOption {
        value: "minecraft:amplified",
        label_key: "prop_opt_level_amplified",
    },
    EnumOption {
        value: "minecraft:single_biome_surface",
        label_key: "prop_opt_level_single_biome",
    },
];

static REGION_COMPRESSION_OPTIONS: [EnumOption; 2] = [
    EnumOption {
        value: "deflate",
        label_key: "prop_opt_deflate",
    },
    EnumOption {
        value: "lz4",
        label_key: "prop_opt_lz4",
    },
];

const fn f(
    key: &'static str,
    kind: FieldKind,
    label_key: &'static str,
    desc_key: &'static str,
    default: &'static str,
) -> FieldDef {
    FieldDef {
        key,
        kind,
        label_key,
        desc_key,
        default,
    }
}

const fn t(
    key: &'static str,
    label_key: &'static str,
    desc_key: &'static str,
    default: &'static str,
) -> FieldDef {
    f(key, FieldKind::Text, label_key, desc_key, default)
}

const fn i(
    key: &'static str,
    label_key: &'static str,
    desc_key: &'static str,
    default: &'static str,
) -> FieldDef {
    f(key, FieldKind::Int, label_key, desc_key, default)
}

const fn b(
    key: &'static str,
    label_key: &'static str,
    desc_key: &'static str,
    default: &'static str,
) -> FieldDef {
    f(key, FieldKind::Bool, label_key, desc_key, default)
}

const fn e(
    key: &'static str,
    options: &'static [EnumOption],
    label_key: &'static str,
    desc_key: &'static str,
    default: &'static str,
) -> FieldDef {
    f(key, FieldKind::Enum(options), label_key, desc_key, default)
}

static SECTIONS: [SectionDef; 14] = [
    SectionDef {
        title_key: "prop_general",
        fields: &[
            i(
                "server-port",
                "prop_server_port",
                "prop_server_port_desc",
                "25565",
            ),
            t("server-ip", "prop_server_ip", "prop_server_ip_desc", ""),
            i(
                "max-players",
                "prop_max_players",
                "prop_max_players_desc",
                "20",
            ),
            i(
                "view-distance",
                "prop_view_distance",
                "prop_view_distance_desc",
                "10",
            ),
            i(
                "simulation-distance",
                "prop_simulation_distance",
                "prop_simulation_distance_desc",
                "10",
            ),
            i(
                "pause-when-empty-seconds",
                "prop_pause_when_empty_seconds",
                "prop_pause_when_empty_seconds_desc",
                "60",
            ),
            t("motd", "prop_motd", "prop_motd_desc", "A Minecraft Server"),
            b(
                "enable-status",
                "prop_enable_status",
                "prop_enable_status_desc",
                "true",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_gamemode",
        fields: &[
            e(
                "gamemode",
                &GAMEMODE_OPTIONS,
                "prop_gamemode",
                "prop_gamemode_desc",
                "survival",
            ),
            b(
                "force-gamemode",
                "prop_force_gamemode",
                "prop_force_gamemode_desc",
                "false",
            ),
            e(
                "difficulty",
                &DIFFICULTY_OPTIONS,
                "prop_difficulty",
                "prop_difficulty_desc",
                "easy",
            ),
            b("hardcore", "prop_hardcore", "prop_hardcore_desc", "false"),
            b("pvp", "prop_pvp", "prop_pvp_desc", "true"),
            b(
                "allow-flight",
                "prop_allow_flight",
                "prop_allow_flight_desc",
                "false",
            ),
            b(
                "command-block-enabled",
                "prop_command_block_enabled",
                "prop_command_block_enabled_desc",
                "true",
            ),
            b(
                "spawn-npcs",
                "prop_spawn_npcs",
                "prop_spawn_npcs_desc",
                "true",
            ),
            b(
                "spawn-animals",
                "prop_spawn_animals",
                "prop_spawn_animals_desc",
                "true",
            ),
            b(
                "spawn-monsters",
                "prop_spawn_monsters",
                "prop_spawn_monsters_desc",
                "true",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_world",
        fields: &[
            t(
                "level-name",
                "prop_level_name",
                "prop_level_name_desc",
                "world",
            ),
            t("level-seed", "prop_level_seed", "prop_level_seed_desc", ""),
            e(
                "level-type",
                &LEVEL_TYPE_OPTIONS,
                "prop_level_type",
                "prop_level_type_desc",
                "minecraft:normal",
            ),
            t(
                "generator-settings",
                "prop_generator_settings",
                "prop_generator_settings_desc",
                "{}",
            ),
            i(
                "max-world-size",
                "prop_max_world_size",
                "prop_max_world_size_desc",
                "29999984",
            ),
            b(
                "generate-structures",
                "prop_generate_structures",
                "prop_generate_structures_desc",
                "true",
            ),
            b(
                "allow-nether",
                "prop_allow_nether",
                "prop_allow_nether_desc",
                "true",
            ),
            i(
                "spawn-radius",
                "prop_spawn_radius",
                "prop_spawn_radius_desc",
                "10",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_network",
        fields: &[
            b(
                "online-mode",
                "prop_online_mode",
                "prop_online_mode_desc",
                "true",
            ),
            b(
                "enforce-secure-profile",
                "prop_enforce_secure_profile",
                "prop_enforce_secure_profile_desc",
                "true",
            ),
            b(
                "prevent-proxy-connections",
                "prop_prevent_proxy_connections",
                "prop_prevent_proxy_connections_desc",
                "false",
            ),
            i("rate-limit", "prop_rate_limit", "prop_rate_limit_desc", "0"),
            i(
                "network-compression-threshold",
                "prop_network_compression_threshold",
                "prop_network_compression_threshold_desc",
                "256",
            ),
            i(
                "max-tick-time",
                "prop_max_tick_time",
                "prop_max_tick_time_desc",
                "60000",
            ),
            i(
                "player-idle-timeout",
                "prop_player_idle_timeout",
                "prop_player_idle_timeout_desc",
                "0",
            ),
            b(
                "accepts-transfers",
                "prop_accepts_transfers",
                "prop_accepts_transfers_desc",
                "false",
            ),
            i(
                "status-heartbeat-interval",
                "prop_status_heartbeat_interval",
                "prop_status_heartbeat_interval_desc",
                "0",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_rcon",
        fields: &[
            b(
                "enable-rcon",
                "prop_enable_rcon",
                "prop_enable_rcon_desc",
                "false",
            ),
            t(
                "rcon.password",
                "prop_rcon_password",
                "prop_rcon_password_desc",
                "",
            ),
            i(
                "rcon.port",
                "prop_rcon_port",
                "prop_rcon_port_desc",
                "25575",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_permissions",
        fields: &[
            i(
                "spawn-protection",
                "prop_spawn_protection",
                "prop_spawn_protection_desc",
                "16",
            ),
            i(
                "op-permission-level",
                "prop_op_permission_level",
                "prop_op_permission_level_desc",
                "4",
            ),
            i(
                "function-permission-level",
                "prop_function_permission_level",
                "prop_function_permission_level_desc",
                "2",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_performance",
        fields: &[
            i(
                "max-chained-neighbor-updates",
                "prop_max_chained_neighbor_updates",
                "prop_max_chained_neighbor_updates_desc",
                "1000000",
            ),
            i(
                "entity-broadcast-range-percentage",
                "prop_entity_broadcast_range_percentage",
                "prop_entity_broadcast_range_percentage_desc",
                "100",
            ),
            b(
                "sync-chunk-writes",
                "prop_sync_chunk_writes",
                "prop_sync_chunk_writes_desc",
                "true",
            ),
            b(
                "use-native-transport",
                "prop_use_native_transport",
                "prop_use_native_transport_desc",
                "true",
            ),
            e(
                "region-file-compression",
                &REGION_COMPRESSION_OPTIONS,
                "prop_region_file_compression",
                "prop_region_file_compression_desc",
                "deflate",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_whitelist",
        fields: &[
            b(
                "white-list",
                "prop_white_list",
                "prop_white_list_desc",
                "false",
            ),
            b(
                "enforce-whitelist",
                "prop_enforce_whitelist",
                "prop_enforce_whitelist_desc",
                "false",
            ),
            b(
                "hide-online-players",
                "prop_hide_online_players",
                "prop_hide_online_players_desc",
                "false",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_query",
        fields: &[
            b(
                "enable-query",
                "prop_enable_query",
                "prop_enable_query_desc",
                "false",
            ),
            i(
                "query.port",
                "prop_query_port",
                "prop_query_port_desc",
                "25565",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_management",
        fields: &[
            b(
                "management-server-enabled",
                "prop_management_server_enabled",
                "prop_management_server_enabled_desc",
                "false",
            ),
            t(
                "management-server-host",
                "prop_management_server_host",
                "prop_management_server_host_desc",
                "localhost",
            ),
            i(
                "management-server-port",
                "prop_management_server_port",
                "prop_management_server_port_desc",
                "0",
            ),
            t(
                "management-server-allowed-origins",
                "prop_management_server_allowed_origins",
                "prop_management_server_allowed_origins_desc",
                "",
            ),
            t(
                "management-server-secret",
                "prop_management_server_secret",
                "prop_management_server_secret_desc",
                "",
            ),
            b(
                "management-server-tls-enabled",
                "prop_management_server_tls_enabled",
                "prop_management_server_tls_enabled_desc",
                "true",
            ),
            t(
                "management-server-tls-keystore",
                "prop_management_server_tls_keystore",
                "prop_management_server_tls_keystore_desc",
                "",
            ),
            t(
                "management-server-tls-keystore-password",
                "prop_management_server_tls_keystore_password",
                "prop_management_server_tls_keystore_password_desc",
                "",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_resource_pack",
        fields: &[
            t(
                "resource-pack",
                "prop_resource_pack_url",
                "prop_resource_pack_url_desc",
                "",
            ),
            t(
                "resource-pack-sha1",
                "prop_resource_pack_sha1",
                "prop_resource_pack_sha1_desc",
                "",
            ),
            t(
                "resource-pack-id",
                "prop_resource_pack_id",
                "prop_resource_pack_id_desc",
                "",
            ),
            t(
                "resource-pack-prompt",
                "prop_resource_pack_prompt",
                "prop_resource_pack_prompt_desc",
                "",
            ),
            b(
                "require-resource-pack",
                "prop_require_resource_pack",
                "prop_require_resource_pack_desc",
                "false",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_logging",
        fields: &[
            b("log-ips", "prop_log_ips", "prop_log_ips_desc", "true"),
            b(
                "broadcast-console-to-ops",
                "prop_broadcast_console_to_ops",
                "prop_broadcast_console_to_ops_desc",
                "true",
            ),
            b(
                "broadcast-rcon-to-ops",
                "prop_broadcast_rcon_to_ops",
                "prop_broadcast_rcon_to_ops_desc",
                "true",
            ),
            b(
                "enable-jmx-monitoring",
                "prop_enable_jmx_monitoring",
                "prop_enable_jmx_monitoring_desc",
                "false",
            ),
            b(
                "enable-code-of-conduct",
                "prop_enable_code_of_conduct",
                "prop_enable_code_of_conduct_desc",
                "false",
            ),
            t(
                "bug-report-link",
                "prop_bug_report_link",
                "prop_bug_report_link_desc",
                "",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_data_packs",
        fields: &[
            t(
                "initial-enabled-packs",
                "prop_initial_enabled_packs",
                "prop_initial_enabled_packs_desc",
                "vanilla",
            ),
            t(
                "initial-disabled-packs",
                "prop_initial_disabled_packs",
                "prop_initial_disabled_packs_desc",
                "",
            ),
        ],
    },
    SectionDef {
        title_key: "prop_text_filtering",
        fields: &[
            t(
                "text-filtering-config",
                "prop_text_filtering_config",
                "prop_text_filtering_config_desc",
                "",
            ),
            i(
                "text-filtering-version",
                "prop_text_filtering_version",
                "prop_text_filtering_version_desc",
                "0",
            ),
        ],
    },
];

pub fn sections() -> &'static [SectionDef] {
    &SECTIONS
}

pub fn field(key: &str) -> Option<&'static FieldDef> {
    SECTIONS
        .iter()
        .flat_map(|s| s.fields.iter())
        .find(|f| f.key == key)
}
