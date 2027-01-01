use crate::model::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
}

impl Lang {
    pub fn resolve(setting: Language) -> Lang {
        match setting {
            Language::English => Lang::En,
            Language::Russian => Lang::Ru,
            Language::System => system_lang(),
        }
    }
}

/// Maps the Windows UI language to a supported language (Russian or English).
pub fn system_lang() -> Lang {
    #[cfg(windows)]
    {
        let langid = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        if (langid & 0x3FF) == 0x19 {
            return Lang::Ru;
        }
    }
    Lang::En
}

/// Returns the `(English, Russian)` pair for a key.
fn pair(key: &str) -> Option<(&'static str, &'static str)> {
    Some(match key {
        // Window / title bar
        "app_title" => ("Konserva Manager", "Konserva Manager"),
        "back" => ("Back", "Назад"),
        "settings" => ("Settings", "Настройки"),
        "minimize" => ("Minimize", "Свернуть"),
        "maximize" => ("Maximize", "Развернуть"),
        "close" => ("Close", "Закрыть"),

        // Servers screen
        "search_placeholder" => ("Search...", "Поиск..."),
        "sort" => ("Sort", "Сортировка"),
        "filter" => ("Filter", "Фильтр"),
        "create_server" => ("Create Server", "Создать сервер"),
        "no_servers" => ("No Servers", "Нет серверов"),
        "create_first_server" => (
            "Create your first server to get started",
            "Создайте свой первый сервер, чтобы начать",
        ),
        "sort_name" => ("Name", "Имя"),
        "sort_status" => ("Status", "Статус"),
        "sort_type" => ("Type", "Тип"),
        "sort_version" => ("Version", "Версия"),
        "filter_all_types" => ("All Types", "Все типы"),
        "filter_all_servers" => ("All Servers", "Все серверы"),
        "filter_running" => ("Running", "Запущенные"),
        "filter_stopped" => ("Stopped", "Остановленные"),
        "port" => ("Port", "Порт"),
        "play" => ("Start", "Запустить"),
        "stop" => ("Stop", "Остановить"),
        "open_folder" => ("Open Folder", "Открыть папку"),
        "delete" => ("Delete", "Удалить"),
        "cancel" => ("Cancel", "Отмена"),
        "save" => ("Save", "Сохранить"),
        "create" => ("Create", "Создать"),
        "import" => ("Import", "Импортировать"),
        "refresh" => ("Refresh", "Обновить"),

        // Status bar
        "status_servers" => ("Servers", "Серверы"),
        "status_running" => ("Running", "Запущен"),
        "status_running_short" => ("running", "запущено"),
        "status_stopped" => ("Stopped", "Остановлен"),
        "status_starting" => ("Starting...", "Запускается..."),
        "status_stopping" => ("Stopping...", "Останавливается..."),
        "status_error" => ("Error", "Ошибка"),
        "status_cpu" => ("Server CPU", "ЦП серверов"),
        "status_memory" => ("Server memory", "Память серверов"),
        "status_update" => ("Update", "Обновить"),
        "status_up_to_date" => ("Up to date", "Актуально"),
        "status_checking" => ("Checking...", "Проверка..."),

        // Create server screen
        "name" => ("Name", "Имя"),
        "name_placeholder" => ("My Server", "Мой сервер"),
        "mc_version" => ("Minecraft Version", "Версия Minecraft"),
        "mod_loader" => ("Mod Loader", "Загрузчик модов"),
        "loader_version" => ("Loader Version", "Версия загрузчика"),
        "show_prereleases" => ("Show pre-releases", "Показывать пре-релизы"),
        "folder" => ("Folder", "Папка"),
        "browse" => ("Change", "Изменить"),
        "installing" => ("Installing...", "Установка..."),
        "loading_versions" => ("Loading versions...", "Загрузка версий..."),
        "import_server" => ("Import Server", "Импорт сервера"),

        // Server page tabs
        "tab_console" => ("Console", "Консоль"),
        "tab_mods" => ("Mods", "Моды"),
        "tab_plugins" => ("Plugins", "Плагины"),
        "tab_properties" => ("Properties", "Свойства"),
        "tab_settings" => ("Settings", "Настройки"),
        "console_empty" => (
            "Console is empty — start the server",
            "Консоль пуста — запустите сервер",
        ),
        "send" => ("Send", "Отправить"),
        "clear" => ("Clear", "Очистить"),
        "command_placeholder" => ("Enter a command...", "Введите команду..."),
        "copy_console" => ("Copy console", "Скопировать консоль"),
        "console_copied" => (
            "Console copied to clipboard",
            "Консоль скопирована в буфер обмена",
        ),

        // Toasts / dialogs
        "ok" => ("OK", "ОК"),
        "confirm" => ("Confirm", "Подтвердить"),
        "error" => ("Error", "Ошибка"),
        "success" => ("Success", "Успешно"),
        "info" => ("Info", "Информация"),
        "warning" => ("Warning", "Предупреждение"),
        "launch_error_title" => ("Server failed to start", "Сервер не запустился"),
        "launch_error_message" => (
            "The following problems prevent server \"{}\" from starting:",
            "Запуску сервера \"{}\" мешают следующие проблемы:",
        ),
        "server_crashed_title" => (
            "Server stopped with an error",
            "Сервер завершился с ошибкой",
        ),
        "server_crashed_message" => (
            "The server \"{}\" reported the following errors:",
            "Сервер \"{}\" сообщил о следующих ошибках:",
        ),
        "launch_error_more" => ("...and {} more in the console", "...и ещё {} в консоли"),
        "mods_incompatible_count" => ("Incompatible mods: {}", "Несовместимые моды: {}"),
        "mod_requires" => ("Requires {} {}", "Требуется {} {}"),
        "mod_requires_found" => (
            "Requires {} {} — found {}",
            "Требуется {} {} — установлено {}",
        ),
        "mod_replace_compatible" => (
            "Replace with a version compatible with:",
            "Замените на версию, совместимую с:",
        ),
        "mod_replace_with" => ("Replace with: {}", "Замените на: {}"),
        "mod_any_version" => ("any version", "любая версия"),
        "mod_or_later" => ("{} or later", "{} или новее"),
        "mod_any_series" => ("any {} version", "любая версия {}"),

        // Server actions / dialogs
        "delete_server_title" => ("Delete Server", "Удалить сервер"),
        "delete_server_message" => (
            "Are you sure you want to delete \"{}\"? This will permanently delete all server files.",
            "Вы уверены, что хотите удалить «{}»? Все файлы сервера будут удалены безвозвратно.",
        ),
        "server_deleted" => ("Server deleted", "Сервер удалён"),
        "server_deleted_folder_kept" => (
            "Server deleted, but its folder was kept: {}",
            "Сервер удалён, но его папка сохранена: {}",
        ),
        "server_created" => ("Server created", "Сервер создан"),
        "server_renamed" => ("Server renamed", "Сервер переименован"),
        "rename_server" => ("Rename Server", "Переименовать сервер"),
        "rename" => ("Rename", "Переименовать"),
        "import_not_ready" => (
            "Server import will be available with installation",
            "Импорт сервера станет доступен вместе с установкой",
        ),
        "control_not_ready" => (
            "Server start/stop will be available later",
            "Запуск и остановка сервера появятся позже",
        ),

        // Validation
        "err_name_empty" => ("Server name is required", "Введите имя сервера"),
        "err_duplicate_name" => (
            "A server with this name already exists",
            "Сервер с таким именем уже существует",
        ),
        "err_duplicate_folder" => (
            "Another server already uses this folder",
            "Эта папка уже используется другим сервером",
        ),
        "err_folder_exists" => (
            "Folder already exists: choose another name",
            "Папка уже существует: выберите другое имя",
        ),
        "err_folder_create" => (
            "Failed to create server folder",
            "Не удалось создать папку сервера",
        ),
        "err_folder_delete" => (
            "Failed to delete server folder",
            "Не удалось удалить папку сервера",
        ),
        "err_folder_rename" => (
            "Failed to rename server folder",
            "Не удалось переименовать папку сервера",
        ),
        "err_save_servers" => (
            "Failed to save servers list",
            "Не удалось сохранить список серверов",
        ),
        "err_save_config" => ("Failed to save settings", "Не удалось сохранить настройки"),
        "err_server_not_found" => ("Server not found", "Сервер не найден"),
        "err_invalid_version" => ("Invalid Minecraft version", "Некорректная версия Minecraft"),
        "err_open_folder" => ("Failed to open folder", "Не удалось открыть папку"),
        "err_version_not_found" => (
            "Selected version is not available",
            "Выбранная версия недоступна",
        ),
        "err_download_failed" => ("Download failed", "Ошибка загрузки"),
        "err_install_cancelled" => ("Installation cancelled", "Установка отменена"),
        "err_installer_failed" => (
            "Installer finished with an error",
            "Установщик завершился с ошибкой",
        ),
        "err_install_timeout" => ("Installation timed out", "Время установки истекло"),
        "err_java_not_found" => (
            "Java not found. Install Java or configure it in Settings",
            "Java не найдена. Установите Java или укажите её в настройках",
        ),
        "err_java_invalid" => (
            "Selected file is not a valid Java executable",
            "Выбранный файл не является Java",
        ),
        "err_java_already_added" => ("This Java is already added", "Эта Java уже добавлена"),
        "err_network" => (
            "Network error. Check your internet connection",
            "Ошибка сети. Проверьте подключение к интернету",
        ),
        "err_server_response" => ("Invalid response from server", "Некорректный ответ сервера"),
        "err_download_too_large" => (
            "Download exceeds the size limit",
            "Файл превышает допустимый размер",
        ),
        "err_download_corrupt" => ("Downloaded file is corrupted", "Скачанный файл повреждён"),
        "err_checksum_missing" => (
            "Could not verify the installer checksum",
            "Не удалось проверить контрольную сумму установщика",
        ),
        "err_install_files" => (
            "Failed to write server files",
            "Не удалось записать файлы сервера",
        ),
        "err_install_failed" => (
            "Installation failed. See logs for details",
            "Ошибка установки. Подробности в журнале",
        ),
        "err_import_not_folder" => (
            "Selected path is not a folder",
            "Выбранный путь не является папкой",
        ),
        "err_version_not_detected" => (
            "Could not detect Minecraft version in the folder",
            "Не удалось определить версию Minecraft в папке",
        ),
        "err_import_copy" => (
            "Failed to copy server files",
            "Не удалось скопировать файлы сервера",
        ),
        "err_import_failed" => ("Failed to import server", "Не удалось импортировать сервер"),
        "server_installed" => ("Server installed", "Сервер установлен"),
        "select_version" => ("Select version", "Выберите версию"),
        "cancelling" => ("Cancelling...", "Отмена..."),
        "starting_install" => ("Starting installation...", "Запуск установки..."),
        "importing" => ("Importing server...", "Импорт сервера..."),
        "latest" => ("Latest", "Последняя"),

        // Server process / console
        "err_server_not_running" => ("Server is not running", "Сервер не запущен"),
        "err_command_send" => ("Failed to send command", "Не удалось отправить команду"),
        "err_already_running" => ("Server is already running", "Сервер уже запущен"),
        "err_server_folder_missing" => ("Server folder not found", "Папка сервера не найдена"),
        "err_eula_missing" => (
            "eula.txt not found. Accept the Minecraft EULA to start the server",
            "Файл eula.txt не найден. Примите EULA Minecraft, чтобы запустить сервер",
        ),
        "err_eula_not_accepted" => (
            "EULA is not accepted. Set eula=true in eula.txt",
            "EULA не принята. Установите eula=true в eula.txt",
        ),
        "err_jar_not_found" => ("Server jar not found", "JAR-файл сервера не найден"),
        "err_process_launch" => (
            "Failed to launch the Java process",
            "Не удалось запустить процесс Java",
        ),
        "err_launch_config" => (
            "Invalid launch configuration",
            "Некорректная конфигурация запуска",
        ),
        "err_java_version_mismatch" => (
            "Java {} is required for Minecraft {}, but Java {} ({}) was found",
            "Требуется Java {} для Minecraft {}, но найдена Java {} ({})",
        ),
        "err_port_in_use" => ("Port is already in use", "Порт уже используется"),
        "log_server_starting" => ("Starting server {}...", "Запуск сервера {}..."),
        "log_server_info" => (
            "ID: {} | Loader: {} | Loader version: {} | MC: {}",
            "ID: {} | Загрузчик: {} | Версия загрузчика: {} | MC: {}",
        ),
        "log_jar_file" => ("Jar: {} ({} MB)", "Jar: {} ({} МБ)"),
        "log_java_info" => (
            "Using Java {} {} (required {}+)",
            "Используется Java {} {} (требуется {}+)",
        ),
        "log_java_too_new" => (
            "Warning: {} (Java {}) is newer than required Java {}",
            "Предупреждение: {} (Java {}) новее требуемой Java {}",
        ),
        "log_java8_warning" => (
            "Warning: Java 8 update 400+ may be incompatible with Forge/NeoForge",
            "Предупреждение: Java 8 update 400+ может быть несовместима с Forge/NeoForge",
        ),
        "log_eula_accepted" => ("EULA accepted", "EULA принята"),
        "log_java_args" => ("Arguments: {}", "Аргументы: {}"),
        "log_launching" => ("Launching Java process...", "Запуск процесса Java..."),
        "log_process_started" => ("Process started (PID {})", "Процесс запущен (PID {})"),
        "log_waiting_startup" => (
            "Waiting for server startup...",
            "Ожидание запуска сервера...",
        ),
        "log_server_started" => ("Server started successfully", "Сервер успешно запущен"),
        "log_server_force_stopping" => (
            "Force stopping server...",
            "Принудительная остановка сервера...",
        ),
        "log_stop_timeout" => (
            "Server did not stop in time; forcing termination",
            "Сервер не остановился вовремя; принудительное завершение",
        ),
        "log_server_stopped_success" => {
            ("Server stopped successfully", "Сервер успешно остановлен")
        }
        "log_server_exited" => (
            "Server process exited with code {}",
            "Процесс сервера завершился с кодом {}",
        ),
        "log_auto_restart" => (
            "Auto-restart in {} seconds...",
            "Автоперезапуск через {} сек...",
        ),
        "log_server_crashed" => (
            "Server process terminated unexpectedly",
            "Процесс сервера неожиданно завершился",
        ),
        "log_java_class_file_version" => (
            "Java {} (v{}) is too new for this server. Try installing Java 17 or 21 and restarting the server",
            "Java {} (v{}) слишком новая для этого сервера. Установите Java 17 или 21 и перезапустите сервер",
        ),
        "log_server_config_problem" => (
            "This may indicate a configuration problem",
            "Это может указывать на проблему в конфигурации",
        ),
        "log_memory_problem" => ("or insufficient memory", "или недостаток памяти"),
        // server.properties editor
        "prop_general" => ("General", "Общие"),
        "prop_gamemode" => ("Game Mode", "Режим игры"),
        "prop_world" => ("World", "Мир"),
        "prop_network" => ("Network", "Сеть"),
        "prop_rcon" => ("RCON", "RCON"),
        "prop_permissions" => ("Permissions", "Права"),
        "prop_performance" => ("Performance", "Производительность"),
        "prop_whitelist" => ("Whitelist", "Белый список"),
        "prop_query" => ("Query", "Query"),
        "prop_management" => ("Management Server", "Management Server"),
        "prop_resource_pack" => ("Resource Pack", "Ресурспак"),
        "prop_logging" => ("Logging", "Логирование"),
        "prop_data_packs" => ("Data Packs", "Датапаки"),
        "prop_text_filtering" => ("Text Filtering", "Фильтрация текста"),

        "prop_server_port" => ("Server Port", "Порт сервера"),
        "prop_server_port_desc" => (
            "Game port (forward on router)",
            "Игровой порт (пробросьте на роутере)",
        ),
        "prop_server_ip" => ("Server IP", "IP сервера"),
        "prop_server_ip_desc" => ("Blank = all interfaces", "Пусто = все интерфейсы"),
        "prop_max_players" => ("Max Players", "Макс. игроков"),
        "prop_max_players_desc" => (
            "Maximum concurrent players",
            "Максимум одновременных игроков",
        ),
        "prop_view_distance" => ("View Distance", "Дальность прорисовки"),
        "prop_view_distance_desc" => (
            "Client chunk render distance",
            "Дальность загрузки чанков у клиента",
        ),
        "prop_simulation_distance" => ("Simulation Distance", "Дистанция симуляции"),
        "prop_simulation_distance_desc" => (
            "Entity and world update distance",
            "Дистанция обновления сущностей и мира",
        ),
        "prop_pause_when_empty_seconds" => ("Pause When Empty", "Пауза без игроков"),
        "prop_pause_when_empty_seconds_desc" => (
            "Pause ticks when no players are online",
            "Останавливать тики, когда нет игроков",
        ),
        "prop_motd" => ("MOTD", "MOTD"),
        "prop_motd_desc" => (
            "Message shown in the server list",
            "Сообщение в списке серверов",
        ),
        "prop_enable_status" => ("Enable Status", "Статус сервера"),
        "prop_enable_status_desc" => (
            "Respond to server list pings",
            "Отвечать на запросы списка серверов",
        ),

        "prop_gamemode_desc" => (
            "Default game mode for new players",
            "Режим игры для новых игроков",
        ),
        "prop_opt_survival" => ("Survival", "Выживание"),
        "prop_opt_creative" => ("Creative", "Творческий"),
        "prop_opt_adventure" => ("Adventure", "Приключение"),
        "prop_opt_spectator" => ("Spectator", "Наблюдатель"),
        "prop_force_gamemode" => ("Force Gamemode", "Принудительный режим"),
        "prop_force_gamemode_desc" => (
            "Force server gamemode on players",
            "Принудительно менять режим игрокам",
        ),
        "prop_difficulty" => ("Difficulty", "Сложность"),
        "prop_difficulty_desc" => (
            "Mob damage, hunger, and survival mechanics",
            "Урон мобов, голод и выживание",
        ),
        "prop_opt_peaceful" => ("Peaceful", "Мирная"),
        "prop_opt_easy" => ("Easy", "Лёгкая"),
        "prop_opt_normal" => ("Normal", "Обычная"),
        "prop_opt_hard" => ("Hard", "Сложная"),
        "prop_hardcore" => ("Hardcore", "Хардкор"),
        "prop_hardcore_desc" => (
            "Permanent death (cannot disable on running server)",
            "Постоянная смерть (нельзя отключить на запущенном сервере)",
        ),
        "prop_pvp" => ("PvP", "PvP"),
        "prop_pvp_desc" => (
            "Allow player-to-player combat",
            "Разрешить бой между игроками",
        ),
        "prop_allow_flight" => ("Allow Flight", "Разрешить полёт"),
        "prop_allow_flight_desc" => (
            "Allow flight (enable for flight mods)",
            "Разрешить полёт (для модов на полёт)",
        ),
        "prop_command_block_enabled" => ("Command Blocks", "Командные блоки"),
        "prop_command_block_enabled_desc" => ("Enable command blocks", "Включить командные блоки"),
        "prop_spawn_npcs" => ("Spawn NPCs", "Спавн NPC"),
        "prop_spawn_npcs_desc" => ("NPC spawning (villagers)", "Спавн NPC (жители)"),
        "prop_spawn_animals" => ("Spawn Animals", "Спавн животных"),
        "prop_spawn_animals_desc" => (
            "Animal spawning (cows, pigs, etc.)",
            "Спавн животных (коровы, свиньи и т. д.)",
        ),
        "prop_spawn_monsters" => ("Spawn Monsters", "Спавн монстров"),
        "prop_spawn_monsters_desc" => (
            "Monster spawning (zombies, creepers, etc.)",
            "Спавн монстров (зомби, криперы и т. д.)",
        ),

        "prop_level_name" => ("Level Name", "Имя мира"),
        "prop_level_name_desc" => ("World save folder name", "Имя папки сохранения мира"),
        "prop_level_seed" => ("Level Seed", "Сид мира"),
        "prop_level_seed_desc" => (
            "World seed (blank = random)",
            "Сид мира (пусто = случайный)",
        ),
        "prop_level_type" => ("Level Type", "Тип мира"),
        "prop_level_type_desc" => ("Terrain generation type", "Тип генерации рельефа"),
        "prop_opt_level_normal" => ("Normal", "Обычный"),
        "prop_opt_level_flat" => ("Flat", "Плоский"),
        "prop_opt_level_large_biomes" => ("Large Biomes", "Большие биомы"),
        "prop_opt_level_amplified" => ("Amplified", "Увеличенный"),
        "prop_opt_level_single_biome" => ("Single Biome", "Один биом"),
        "prop_generator_settings" => ("Generator Settings", "Настройки генератора"),
        "prop_generator_settings_desc" => (
            "World generation parameters (JSON)",
            "Параметры генерации мира (JSON)",
        ),
        "prop_max_world_size" => ("Max World Size", "Макс. размер мира"),
        "prop_max_world_size_desc" => (
            "World radius limit in blocks",
            "Лимит радиуса мира в блоках",
        ),
        "prop_generate_structures" => ("Spawn Structures", "Генерация структур"),
        "prop_generate_structures_desc" => (
            "Villages, temples, strongholds, etc.",
            "Деревни, храмы, крепости и т. д.",
        ),
        "prop_allow_nether" => ("Allow Nether", "Разрешить Незер"),
        "prop_allow_nether_desc" => ("Allow Nether portal access", "Разрешить порталы в Незер"),
        "prop_spawn_radius" => ("Spawn Radius", "Радиус спавна"),
        "prop_spawn_radius_desc" => (
            "Player spawn offset from spawn point",
            "Смещение спавна игрока от точки спавна",
        ),

        "prop_online_mode" => ("Online Mode", "Online-режим"),
        "prop_online_mode_desc" => (
            "Disable for cracked clients",
            "Отключите для пиратских клиентов",
        ),
        "prop_enforce_secure_profile" => ("Enforce Secure Profile", "Требовать профиль"),
        "prop_enforce_secure_profile_desc" => (
            "Require signed client profile",
            "Требовать подписанный профиль клиента",
        ),
        "prop_prevent_proxy_connections" => ("Block Proxies", "Блокировать прокси"),
        "prop_prevent_proxy_connections_desc" => (
            "Block proxy connections",
            "Блокировать подключения через прокси",
        ),
        "prop_rate_limit" => ("Rate Limit", "Лимит пакетов"),
        "prop_rate_limit_desc" => (
            "Max packets/second (0 = unlimited)",
            "Макс. пакетов/сек (0 = без лимита)",
        ),
        "prop_network_compression_threshold" => ("Network Compression", "Сжатие сети"),
        "prop_network_compression_threshold_desc" => {
            ("Packet compression threshold", "Порог сжатия пакетов")
        }
        "prop_max_tick_time" => ("Max Tick Time", "Макс. время тика"),
        "prop_max_tick_time_desc" => (
            "Max tick time in ms (-1 = disabled)",
            "Макс. время тика в мс (-1 = отключено)",
        ),
        "prop_player_idle_timeout" => ("Idle Timeout", "Таймаут простоя"),
        "prop_player_idle_timeout_desc" => (
            "Kick after X min idle (0 = off)",
            "Кик после X мин простоя (0 = выкл.)",
        ),
        "prop_accepts_transfers" => ("Accept Transfers", "Принимать переносы"),
        "prop_accepts_transfers_desc" => (
            "Accept world transfers from other servers",
            "Принимать переносы мира с других серверов",
        ),
        "prop_status_heartbeat_interval" => ("Heartbeat Interval", "Интервал пульса"),
        "prop_status_heartbeat_interval_desc" => (
            "Status report interval (0 = default)",
            "Интервал отчёта статуса (0 = по умолчанию)",
        ),

        "prop_enable_rcon" => ("Enable RCON", "Включить RCON"),
        "prop_enable_rcon_desc" => (
            "Remote server management over network",
            "Удалённое управление сервером по сети",
        ),
        "prop_rcon_password" => ("RCON Password", "Пароль RCON"),
        "prop_rcon_password_desc" => (
            "Password for RCON connection",
            "Пароль для подключения RCON",
        ),
        "prop_rcon_port" => ("RCON Port", "Порт RCON"),
        "prop_rcon_port_desc" => ("Port for RCON connections", "Порт для подключений RCON"),

        "prop_spawn_protection" => ("Spawn Protection", "Защита спавна"),
        "prop_spawn_protection_desc" => (
            "Spawn protection radius (0 = off)",
            "Радиус защиты спавна (0 = выкл.)",
        ),
        "prop_op_permission_level" => ("OP Permission Level", "Уровень прав OP"),
        "prop_op_permission_level_desc" => (
            "Max operator access level (1-4)",
            "Макс. уровень доступа оператора (1-4)",
        ),
        "prop_function_permission_level" => ("Function Permission Level", "Уровень прав функций"),
        "prop_function_permission_level_desc" => (
            "Max permission level for functions (1-4)",
            "Макс. уровень прав для функций (1-4)",
        ),

        "prop_max_chained_neighbor_updates" => ("Chained Neighbor Updates", "Цепные обновления"),
        "prop_max_chained_neighbor_updates_desc" => (
            "Max chained neighbor updates (-1 = unlimited)",
            "Макс. цепных обновлений соседей (-1 = без лимита)",
        ),
        "prop_entity_broadcast_range_percentage" => ("Entity Range", "Дальность сущностей"),
        "prop_entity_broadcast_range_percentage_desc" => (
            "Entity broadcast range %",
            "Дальность видимости сущностей, %",
        ),
        "prop_sync_chunk_writes" => ("Sync Chunk Writes", "Синхр. запись чанков"),
        "prop_sync_chunk_writes_desc" => {
            ("Synchronize chunk writes", "Синхронизировать запись чанков")
        }
        "prop_use_native_transport" => ("Native Transport", "Нативный транспорт"),
        "prop_use_native_transport_desc" => ("Native Linux transport", "Нативный транспорт Linux"),
        "prop_region_file_compression" => ("Region File Compression", "Сжатие файлов регионов"),
        "prop_region_file_compression_desc" => (
            "World file compression algorithm",
            "Алгоритм сжатия файлов мира",
        ),
        "prop_opt_deflate" => ("Deflate (Zlib)", "Deflate (Zlib)"),
        "prop_opt_lz4" => ("LZ4", "LZ4"),

        "prop_white_list" => ("Whitelist", "Белый список"),
        "prop_white_list_desc" => (
            "Only whitelisted players can join",
            "Входить могут только игроки из белого списка",
        ),
        "prop_enforce_whitelist" => ("Enforce Whitelist", "Строгий белый список"),
        "prop_enforce_whitelist_desc" => (
            "Kick players removed from whitelist",
            "Кикать игроков, удалённых из белого списка",
        ),
        "prop_hide_online_players" => ("Hide Players", "Скрыть игроков"),
        "prop_hide_online_players_desc" => (
            "Hide players from server status",
            "Скрывать игроков в статусе сервера",
        ),

        "prop_enable_query" => ("Enable Query", "Включить Query"),
        "prop_enable_query_desc" => ("GameSpy 4 query protocol", "Протокол запросов GameSpy 4"),
        "prop_query_port" => ("Query Port", "Порт Query"),
        "prop_query_port_desc" => ("Port for Query requests", "Порт для запросов Query"),

        "prop_management_server_enabled" => {
            ("Enable Management Server", "Включить Management Server")
        }
        "prop_management_server_enabled_desc" => {
            ("Enable management API", "Включить API управления")
        }
        "prop_management_server_host" => ("Management Host", "Хост управления"),
        "prop_management_server_host_desc" => (
            "Management API bind address",
            "Адрес привязки API управления",
        ),
        "prop_management_server_port" => ("Management Port", "Порт управления"),
        "prop_management_server_port_desc" => ("Management API port", "Порт API управления"),
        "prop_management_server_allowed_origins" => ("Allowed Origins", "Разрешённые Origins"),
        "prop_management_server_allowed_origins_desc" => {
            ("Allowed CORS origins", "Разрешённые CORS-источники")
        }
        "prop_management_server_secret" => ("Management Secret", "Секрет управления"),
        "prop_management_server_secret_desc" => ("API secret key", "Секретный ключ API"),
        "prop_management_server_tls_enabled" => ("Management TLS", "TLS управления"),
        "prop_management_server_tls_enabled_desc" => ("Enable TLS for API", "Включить TLS для API"),
        "prop_management_server_tls_keystore" => ("TLS Keystore", "TLS Keystore"),
        "prop_management_server_tls_keystore_desc" => {
            ("Path to keystore file", "Путь к файлу хранилища ключей")
        }
        "prop_management_server_tls_keystore_password" => {
            ("TLS Keystore Password", "Пароль TLS Keystore")
        }
        "prop_management_server_tls_keystore_password_desc" => {
            ("Password for TLS keystore", "Пароль хранилища ключей TLS")
        }

        "prop_resource_pack_url" => ("Resource Pack URL", "URL ресурспака"),
        "prop_resource_pack_url_desc" => (
            "Resource pack download URL",
            "Ссылка на скачивание ресурспака",
        ),
        "prop_resource_pack_sha1" => ("Resource Pack SHA1", "SHA1 ресурспака"),
        "prop_resource_pack_sha1_desc" => ("Resource pack SHA1 hash", "Хеш SHA1 ресурспака"),
        "prop_resource_pack_id" => ("Resource Pack ID", "ID ресурспака"),
        "prop_resource_pack_id_desc" => ("Resource pack identifier", "Идентификатор ресурспака"),
        "prop_resource_pack_prompt" => ("Resource Pack Prompt", "Текст запроса ресурспака"),
        "prop_resource_pack_prompt_desc" => (
            "Prompt text for resource pack request",
            "Текст запроса при загрузке ресурспака",
        ),
        "prop_require_resource_pack" => ("Require Resource Pack", "Требовать ресурспак"),
        "prop_require_resource_pack_desc" => (
            "Force resource pack download",
            "Принудительно загружать ресурспак",
        ),

        "prop_log_ips" => ("Log IPs", "Логировать IP"),
        "prop_log_ips_desc" => ("Log IP addresses", "Записывать IP-адреса в лог"),
        "prop_broadcast_console_to_ops" => ("Console to OPS", "Консоль для OP"),
        "prop_broadcast_console_to_ops_desc" => (
            "Forward console to operators",
            "Пересылать консоль операторам",
        ),
        "prop_broadcast_rcon_to_ops" => ("RCON to OPS", "RCON для OP"),
        "prop_broadcast_rcon_to_ops_desc" => {
            ("Forward RCON to operators", "Пересылать RCON операторам")
        }
        "prop_enable_jmx_monitoring" => ("JMX Monitoring", "JMX-мониторинг"),
        "prop_enable_jmx_monitoring_desc" => ("Enable JMX monitoring", "Включить JMX-мониторинг"),
        "prop_enable_code_of_conduct" => ("Code of Conduct", "Кодекс поведения"),
        "prop_enable_code_of_conduct_desc" => {
            ("Enforce code of conduct", "Применять кодекс поведения")
        }
        "prop_bug_report_link" => ("Bug Report Link", "Ссылка для багов"),
        "prop_bug_report_link_desc" => ("URL for bug reports", "URL для сообщений об ошибках"),

        "prop_initial_enabled_packs" => ("Enabled Datapacks", "Включённые датапаки"),
        "prop_initial_enabled_packs_desc" => (
            "Enabled datapacks (comma-separated)",
            "Включённые датапаки (через запятую)",
        ),
        "prop_initial_disabled_packs" => ("Disabled Datapacks", "Отключённые датапаки"),
        "prop_initial_disabled_packs_desc" => (
            "Disabled datapacks (comma-separated)",
            "Отключённые датапаки (через запятую)",
        ),

        "prop_text_filtering_config" => ("Text Filtering Config", "Конфиг фильтрации текста"),
        "prop_text_filtering_config_desc" => (
            "Path to text filter config",
            "Путь к конфигу фильтрации текста",
        ),
        "prop_text_filtering_version" => ("Text Filtering Version", "Версия фильтрации текста"),
        "prop_text_filtering_version_desc" => (
            "Filter version for config updates",
            "Версия фильтра для обновления конфига",
        ),

        "prop_loaded" => ("Properties loaded", "Свойства загружены"),
        "prop_not_loaded" => ("Error: file not loaded", "Ошибка: файл не загружен"),
        "prop_saved" => ("Properties saved!", "Свойства сохранены!"),
        "prop_save_error" => ("Save error", "Ошибка сохранения"),
        "prop_reset" => ("Properties reset", "Свойства сброшены"),
        "prop_file_missing" => (
            "server.properties not yet created",
            "server.properties ещё не создан",
        ),
        "prop_file_missing_hint" => (
            "Auto-created on first server start",
            "Создаётся автоматически при первом запуске сервера",
        ),
        "prop_load_error" => ("Error loading properties", "Ошибка загрузки свойств"),
        "prop_reset_btn" => ("Reset", "Сбросить"),
        "prop_reload" => ("Reload", "Перезагрузить"),
        "prop_discard_title" => ("Discard Changes?", "Сбросить изменения?"),
        "prop_discard_message" => (
            "Unsaved changes to server.properties will be lost.",
            "Несохранённые изменения server.properties будут потеряны.",
        ),
        "prop_discard_confirm" => ("Discard", "Сбросить"),

        "common_unknown" => ("Unknown", "Неизвестно"),
        "enable" => ("Enable", "Включить"),
        "disable" => ("Disable", "Отключить"),

        "mods_list" => ("Mods List", "Список модов"),
        "mods_count_tooltip" => ("Total mods installed", "Всего установлено модов"),
        "mods_updates_count_tooltip" => (
            "Available mod updates count",
            "Количество доступных обновлений модов",
        ),
        "mods_open_folder" => ("Open mods folder", "Открыть папку mods"),
        "mods_toggle_all" => ("Toggle All", "Вкл/Выкл все"),
        "mods_toggle_all_enable" => ("Enable All Mods", "Включить все моды"),
        "mods_toggle_all_disable" => ("Disable All Mods", "Отключить все моды"),
        "plugins_list" => ("Plugins List", "Список плагинов"),
        "plugins_open_folder" => ("Open plugins folder", "Открыть папку plugins"),
        "plugins_toggle_all" => ("Toggle All", "Вкл/Выкл все"),
        "plugins_toggle_all_enable" => ("Enable All Plugins", "Включить все плагины"),
        "plugins_toggle_all_disable" => ("Disable All Plugins", "Отключить все плагины"),
        "mods_folder_not_found" => (
            "Start the server at least once to create the mods folder",
            "Запустите сервер хотя бы один раз, чтобы появилась папка модов",
        ),
        "plugins_folder_not_found" => (
            "Start the server at least once to create the plugins folder",
            "Запустите сервер хотя бы один раз, чтобы появилась папка плагинов",
        ),
        "delete_mod_title" => ("Delete Mod", "Удаление мода"),
        "delete_mod_confirm" => (
            "Delete mod \"{}\"?\n\nFile: {}",
            "Удалить мод \"{}\"?\n\nФайл: {}",
        ),
        "delete_plugin_title" => ("Delete Plugin", "Удаление плагина"),
        "delete_plugin_confirm" => (
            "Delete plugin \"{}\"?\n\nFile: {}",
            "Удалить плагин \"{}\"?\n\nФайл: {}",
        ),
        "mod_delete_error" => ("Error deleting mod", "Ошибка удаления мода"),
        "mod_toggle_error" => ("Failed to toggle mod", "Не удалось переключить мод"),
        "plugin_delete_error" => ("Error deleting plugin", "Ошибка удаления плагина"),
        "plugin_toggle_error" => ("Failed to toggle plugin", "Не удалось переключить плагин"),
        "mods_check_updates_tooltip" => (
            "Check mod updates via Modrinth",
            "Проверить обновления модов через Modrinth",
        ),
        "mods_update_all_tooltip" => (
            "Update all mods with available updates",
            "Обновить все моды с доступными обновлениями",
        ),
        "mods_checking_updates" => ("Checking for updates...", "Проверка обновлений..."),
        "mods_updates_found" => ("{} update(s) available", "Доступно {} обновлений"),
        "mods_check_updates_error" => (
            "Failed to check for updates",
            "Не удалось проверить обновления",
        ),
        "mods_server_must_be_stopped" => (
            "Stop the server before checking for mod updates",
            "Остановите сервер перед проверкой обновлений модов",
        ),
        "mods_update_not_supported" => (
            "Mod updates are not supported for this server type",
            "Обновления модов не поддерживаются для этого типа сервера",
        ),
        "mods_update_to" => ("Update to", "Обновить до"),
        "mods_updating" => ("Updating:", "Обновление:"),
        "mods_updating_progress" => ("[{}/{}] {}", "[{}/{}] {}"),
        "mods_update_complete" => (
            "{} mod(s) updated successfully",
            "Успешно обновлено {} мод(ов)",
        ),
        "mods_update_complete_single" => ("Mod updated", "Мод обновлён"),
        "mods_update_confirm_title" => ("Stop and Update?", "Остановить и обновить?"),
        "mods_update_confirm_message" => (
            "The server is running. Stop it to install mod updates?",
            "Сервер запущен. Остановить его для установки обновлений?",
        ),
        "mods_update_confirm_yes" => ("Stop & Update", "Остановить и обновить"),
        "mods_update_error" => ("Failed to update mods", "Не удалось обновить моды"),
        "err_mod_file_path_missing" => {
            ("Mod file path not specified", "Не указан путь к файлу мода")
        }
        "err_mod_file_name_unsafe" => ("Invalid mod file name", "Недопустимое имя файла мода"),
        "err_mod_file_name_missing" => (
            "New mod file name not specified",
            "Не указано новое имя файла мода",
        ),
        "err_mod_path_out_of_mods" => (
            "Update path falls outside the mods folder",
            "Путь обновления выходит за пределы папки модов",
        ),
        "err_mod_checksum_mismatch" => (
            "Downloaded file is corrupted (SHA-512 mismatch)",
            "Скачанный файл повреждён (SHA-512 не совпадает)",
        ),
        "modupdate_prefix" => ("Error: {}", "Ошибка: {}"),

        // Tray
        "tray_open" => ("Open Konserva", "Открыть Konserva"),
        "tray_exit" => ("Exit", "Выход"),
        "tray_status" => ("Servers: {}, running: {}", "Серверов: {}, запущено: {}"),
        "tray_tooltip" => (
            "Konserva — Minecraft Server Manager",
            "Konserva — менеджер серверов Minecraft",
        ),

        // Mods list extras
        "mods_refresh" => ("Refresh", "Обновить"),
        "mods_no_items" => ("No mods installed", "Моды не установлены"),
        "plugins_no_items" => ("No plugins installed", "Плагины не установлены"),
        "mods_no_updates" => ("All mods are up to date", "Все моды актуальны"),
        "mods_updates_badge" => ("{} update(s)", "Обновлений: {}"),
        "mod_name_unknown" => ("Unknown mod", "Неизвестный мод"),
        "modmeta_failed" => (
            "Failed to read mod metadata",
            "Не удалось прочитать метаданные модов",
        ),

        // Updates (app)
        "update_preparing" => ("Preparing update...", "Подготовка обновления..."),
        "update_downloading" => ("Downloading update...", "Загрузка обновления..."),
        "update_extracting" => ("Extracting update...", "Распаковка обновления..."),
        "update_verifying" => ("Verifying update...", "Проверка обновления..."),
        "update_preparing_helper" => ("Preparing update helper...", "Подготовка установщика..."),
        "update_launching_helper" => ("Launching update helper...", "Запуск установщика..."),
        "update_failed" => ("Update failed", "Ошибка обновления"),
        "update_confirm_title" => ("Install Update", "Установка обновления"),
        "update_confirm_message" => (
            "Download and install the new version? The app will restart afterwards.",
            "Скачать и установить новую версию? После установки приложение перезапустится.",
        ),
        "update_confirm_yes" => ("Update Now", "Обновить"),
        "update_required_title" => ("Update Required", "Требуется обновление"),
        "update_required_message" => (
            "This update is required to continue using Konserva. Download and install it now?",
            "Это обновление обязательно для дальнейшей работы Konserva. Скачать и установить его сейчас?",
        ),
        "update_restarting" => (
            "Update ready. Restarting...",
            "Обновление готово. Перезапуск...",
        ),

        // Installer progress
        "installer_fetch_mc_list" => (
            "Fetching Minecraft version list...",
            "Получение списка версий Minecraft...",
        ),
        "installer_fetch_version_details" => (
            "Fetching version details...",
            "Получение данных о версии...",
        ),
        "installer_fetch_paper" => ("Fetching Paper builds...", "Получение сборок Paper..."),
        "installer_fetch_fabric_loaders" => (
            "Fetching Fabric loader versions...",
            "Получение версий загрузчика Fabric...",
        ),
        "installer_fetch_fabric_installer" => (
            "Fetching Fabric installer version...",
            "Получение версии установщика Fabric...",
        ),
        "installer_fetch_quilt_installer" => (
            "Fetching Quilt installer...",
            "Получение установщика Quilt...",
        ),
        "installer_resolve_forge" => ("Resolving Forge version...", "Определение версии Forge..."),
        "installer_resolve_neoforge" => (
            "Resolving NeoForge version...",
            "Определение версии NeoForge...",
        ),
        "installer_downloading_file" => ("Downloading {}...", "Загрузка {}..."),
        "installer_complete" => ("Installation complete", "Установка завершена"),

        // App settings
        "settings_global" => ("General", "Общие"),
        "settings_servers_dir" => ("Servers Directory", "Папка серверов"),
        "settings_servers_dir_desc" => (
            "All servers are stored next to the application",
            "Все серверы хранятся рядом с приложением",
        ),
        "settings_open" => ("Open", "Открыть"),
        "settings_ram" => ("Default RAM", "Память по умолчанию"),
        "settings_ram_desc" => (
            "Used when creating a new server",
            "Используется при создании нового сервера",
        ),
        "settings_ram_min" => ("Min", "Мин"),
        "settings_ram_max" => ("Max", "Макс"),
        "settings_tray" => ("Minimize to Tray", "Сворачивать в трей"),
        "settings_tray_desc" => (
            "Keep Konserva running in the system tray",
            "Оставлять Konserva работать в системном трее",
        ),
        "tray_none" => ("Never", "Никогда"),
        "tray_on_close" => ("On Close", "При закрытии"),
        "tray_on_minimize" => ("On Minimize", "При сворачивании"),
        "tray_always" => ("Always", "Всегда"),

        "settings_java" => ("Java", "Java"),
        "settings_java_empty" => (
            "No Java installations found. Click Scan or Add Java.",
            "Java не найдена. Нажмите «Сканировать» или «Добавить Java».",
        ),
        "settings_java_scan" => ("Scan", "Сканировать"),
        "settings_java_scanning" => ("Scanning...", "Поиск..."),
        "settings_java_add" => ("Add Java", "Добавить Java"),
        "settings_select_java" => ("Select java.exe", "Выберите java.exe"),
        "settings_java_scan_success" => (
            "Found {} Java installation(s)",
            "Найдено установок Java: {}",
        ),
        "settings_java_scan_none" => ("No Java installations found", "Установки Java не найдены"),
        "settings_java_scan_error" => {
            ("Failed to scan for Java", "Не удалось выполнить поиск Java")
        }
        "settings_java_added" => ("Java added", "Java добавлена"),
        "settings_java_invalid" => (
            "Selected file is not a valid Java executable",
            "Выбранный файл не является Java",
        ),
        "settings_java_set_default" => ("Set Default", "По умолчанию"),
        "settings_java_delete_title" => ("Remove Java", "Удалить Java"),
        "settings_java_delete_message" => (
            "Remove Java \"{}\" from the list? Files on disk are not deleted.",
            "Удалить Java «{}» из списка? Файлы на диске не удаляются.",
        ),
        "settings_java_delete_failed" => ("Failed to remove Java", "Не удалось удалить Java"),

        "settings_appearance" => ("Appearance", "Внешний вид"),
        "settings_theme" => ("Theme", "Тема"),
        "settings_theme_desc" => ("Application color theme", "Цветовая тема приложения"),
        "theme_system" => ("System", "Системная"),
        "theme_dark" => ("Dark", "Тёмная"),
        "theme_light" => ("Light", "Светлая"),
        "settings_language" => ("Language", "Язык"),
        "settings_language_desc" => ("Interface language", "Язык интерфейса"),
        "settings_language_system" => ("System", "Системный"),
        "settings_language_english" => ("English", "English"),
        "settings_language_russian" => ("Russian", "Русский"),

        "settings_console" => ("Console", "Консоль"),
        "settings_console_autoscroll" => ("Auto-scroll", "Автопрокрутка"),
        "settings_console_autoscroll_desc" => (
            "Scroll to new output automatically",
            "Автоматически прокручивать к новым строкам",
        ),
        "settings_console_wordwrap" => ("Word Wrap", "Перенос строк"),
        "settings_console_wordwrap_desc" => (
            "Wrap long console lines",
            "Переносить длинные строки консоли",
        ),
        "settings_console_copy_button" => ("Copy Button", "Кнопка копирования"),
        "settings_console_copy_button_desc" => (
            "Show a floating copy button when hovering the console",
            "Показывать плавающую кнопку копирования при наведении на консоль",
        ),

        "settings_download" => ("Downloads", "Скачивание"),
        "settings_download_source" => ("Download Source", "Источник скачивания"),
        "settings_download_source_desc" => (
            "Download source for all game files and mod loaders",
            "Источник скачивания всех файлов игры и модлоадеров",
        ),
        "source_vanilla" => ("Mojang", "Mojang"),
        "source_bmcl" => ("BMCLAPI", "BMCLAPI"),

        "settings_updates" => ("Updates", "Обновления"),
        "settings_check_updates" => ("Check for Updates", "Проверять обновления"),
        "settings_check_updates_desc" => (
            "Automatically check for new versions of Konserva on launch",
            "Автоматически проверять новые версии Konserva при запуске",
        ),
        "settings_check_now" => ("Check Now", "Проверить сейчас"),
        "settings_update_available" => ("Update available: v{}", "Доступно обновление: v{}"),
        "settings_update_check_error" => (
            "Failed to check for updates",
            "Не удалось проверить обновления",
        ),

        "settings_about" => ("About", "О приложении"),
        "settings_about_desc" => (
            "Convenient Minecraft server management: create and run servers, manage mods, and configure settings in one place",
            "Удобное управление серверами Minecraft: создание, запуск, моды и настройки в одном месте",
        ),
        "settings_supported_loaders" => ("Supported loaders", "Поддерживаемые загрузчики"),

        // Server settings tab
        "ssettings_general" => ("General", "Общие"),
        "ssettings_name" => ("Server Name", "Имя сервера"),
        "ssettings_name_desc" => (
            "Renaming also renames the server folder",
            "Переименование также меняет имя папки сервера",
        ),
        "ssettings_ram" => ("Memory Allocation", "Выделение памяти"),
        "ssettings_ram_min" => ("Minimum RAM (MB)", "Минимальная память (МБ)"),
        "ssettings_ram_min_desc" => ("-Xms", "-Xms"),
        "ssettings_ram_max" => ("Maximum RAM (MB)", "Максимальная память (МБ)"),
        "ssettings_ram_max_desc" => ("-Xmx", "-Xmx"),
        "ssettings_auto_restart" => ("Auto-Restart", "Автоперезапуск"),
        "ssettings_auto_restart_enable" => ("Restart after crash", "Перезапускать после сбоя"),
        "ssettings_auto_restart_desc" => (
            "Restart the server automatically when it stops unexpectedly",
            "Автоматически перезапускать сервер при неожиданной остановке",
        ),
        "ssettings_auto_restart_delay" => ("Restart Delay", "Задержка перезапуска"),
        "ssettings_auto_restart_delay_desc" => ("Seconds before restart", "Секунд до перезапуска"),
        "ssettings_mods" => ("Mod Updates", "Обновления модов"),
        "ssettings_mod_backup" => ("Backup Mods", "Резервная копия модов"),
        "ssettings_mod_backup_desc" => (
            "Keep a backup of replaced mods when updating",
            "Сохранять копию заменяемых модов при обновлении",
        ),
        "ssettings_mod_backup_clear" => ("Delete All Backups", "Удалить все копии"),
        "mod_backup_clear_title" => ("Delete Mod Backups", "Удаление копий модов"),
        "mod_backup_clear_confirm" => (
            "Delete all saved mod backups for this server?",
            "Удалить все сохранённые копии модов этого сервера?",
        ),
        "mod_backup_clear_done" => ("Mod backups deleted", "Копии модов удалены"),
        "mod_backup_clear_failed" => (
            "Failed to delete mod backups",
            "Не удалось удалить копии модов",
        ),
        "ssettings_channel" => ("Update Channel", "Канал обновлений"),
        "ssettings_channel_desc" => (
            "Which mod versions to offer",
            "Какие версии модов предлагать",
        ),
        "channel_stable" => ("Stable", "Стабильные"),
        "channel_beta" => ("Beta", "Бета"),
        "channel_alpha" => ("Alpha", "Альфа"),
        "channel_any" => ("Any", "Любые"),
        "ssettings_java" => ("Java", "Java"),
        "ssettings_java_auto" => ("Auto-Select Java", "Автовыбор Java"),
        "ssettings_java_auto_desc" => (
            "Pick the right Java version for the Minecraft version",
            "Подбирать подходящую версию Java под версию Minecraft",
        ),
        "ssettings_java_version" => ("Java Version", "Версия Java"),
        "ssettings_java_default" => ("Default", "По умолчанию"),
        "ssettings_jvm_args" => ("JVM Arguments", "Аргументы JVM"),
        "ssettings_jvm_args_desc" => (
            "One argument per line, passed to Java on start",
            "По одному аргументу на строку, передаются в Java при запуске",
        ),
        "ssettings_upnp" => ("UPnP Port Forwarding", "Проброс порта UPnP"),
        "err_upnp_failed" => ("UPnP port forwarding failed", "Ошибка проброса порта UPnP"),
        "ssettings_upnp_enable" => ("Enable UPnP", "Включить UPnP"),
        "ssettings_upnp_enable_desc" => (
            "Forward the server port on the router automatically",
            "Автоматически пробрасывать порт сервера на роутере",
        ),
        "ssettings_upnp_check" => ("Check UPnP", "Проверить UPnP"),
        "ssettings_upnp_check_port" => ("Check Port", "Проверить порт"),
        "ssettings_upnp_available" => (
            "UPnP is available on your router",
            "UPnP доступен на вашем роутере",
        ),
        "ssettings_upnp_not_available" => (
            "UPnP is not available on your router",
            "UPnP недоступен на вашем роутере",
        ),
        "ssettings_upnp_port_open" => ("Port is open and reachable", "Порт открыт и доступен"),
        "ssettings_upnp_port_closed" => (
            "Port is closed. Enable UPnP or forward it manually",
            "Порт закрыт. Включите UPnP или пробросьте порт вручную",
        ),
        "ssettings_upnp_port_unknown" => (
            "Could not check the port (no UPnP gateway)",
            "Не удалось проверить порт (нет UPnP-шлюза)",
        ),
        "settings_running_warning" => (
            "The server is running. Some changes take effect after a restart.",
            "Сервер запущен. Некоторые изменения вступят в силу после перезапуска.",
        ),
        "err_delay_range" => (
            "Restart delay must be a number from 0 to 3600",
            "Задержка перезапуска должна быть числом от 0 до 3600",
        ),
        "message_settings_saved" => ("Settings saved", "Настройки сохранены"),
        "message_changes_saved" => ("Changes saved", "Изменения сохранены"),

        "err_name_too_long" => (
            "Server name must be at most 50 characters",
            "Имя сервера не должно превышать 50 символов",
        ),
        "err_name_invalid_chars" => (
            "Name cannot contain \\ / : * ? \" < > |",
            "Имя не может содержать \\ / : * ? \" < > |",
        ),
        "err_port_range" => (
            "Port must be between 1 and 65535",
            "Порт должен быть от 1 до 65535",
        ),
        "err_ram_range" => (
            "RAM must be between 256 and 65536 MB and Min <= Max",
            "Память должна быть от 256 до 65536 МБ и Min <= Max",
        ),

        _ => return None,
    })
}

pub fn t(lang: Lang, key: &str) -> &'static str {
    match pair(key) {
        Some((en, ru)) => match lang {
            Lang::En => en,
            Lang::Ru => ru,
        },
        None => "?",
    }
}

/// Translates `key` or `key|details`; returns `None` for non-key errors.
pub fn t_err(lang: Lang, err: &str) -> Option<String> {
    let key = err.split('|').next().unwrap_or(err);
    if !key.starts_with("err_") {
        return None;
    }
    pair(key).map(|_| t(lang, key).to_string())
}

/// Replaces `{}` placeholders in the translated string, left to right.
pub fn t_fmt(lang: Lang, key: &str, args: &[&str]) -> String {
    let mut out = t(lang, key).to_string();
    for arg in args {
        if let Some(pos) = out.find("{}") {
            out.replace_range(pos..pos + 2, arg);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_both_languages() {
        for key in ["app_title", "no_servers", "create_server", "err_name_empty"] {
            assert_ne!(t(Lang::En, key), "?");
            assert_ne!(t(Lang::Ru, key), "?");
        }
        assert_ne!(t(Lang::En, "no_servers"), t(Lang::Ru, "no_servers"));
    }

    #[test]
    fn format_replaces_placeholders() {
        assert_eq!(t_fmt(Lang::En, "search_placeholder", &[]), "Search...");
        assert_eq!(t_fmt(Lang::En, "unknown_key", &["x"]), "?");
    }

    fn collect_sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_sources(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }

    #[test]
    fn every_literal_key_is_defined() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        collect_sources(&root, &mut files);
        let mut missing = Vec::new();
        for path in files {
            if path.file_name().and_then(|n| n.to_str()) == Some("i18n.rs") {
                continue;
            }
            // Schema helpers are named `t` but take property keys; schema tests cover their i18n keys.
            if path.file_name().and_then(|n| n.to_str()) == Some("schema.rs") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            for marker in ["t(", "t_fmt(", "Note::key(", ".tr("] {
                let mut offset = 0;
                while let Some(found) = text[offset..].find(marker) {
                    let pos = offset + found;
                    offset = pos + marker.len();
                    let prev = text[..pos].chars().next_back();
                    if marker == "t(" && prev.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let rest = &text[offset..];
                    let mut literal = None;
                    for (i, c) in rest.char_indices() {
                        if c == '"' {
                            let body = &rest[i + 1..];
                            if let Some(end) = body.find('"') {
                                literal = Some(body[..end].to_string());
                            }
                            break;
                        }
                        if c == ')' || c == ';' {
                            break;
                        }
                    }
                    if let Some(key) = literal
                        && pair(&key).is_none()
                    {
                        missing.push(format!("{}: {key}", path.display()));
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "undefined i18n keys:\n{}",
            missing.join("\n")
        );
    }
}
