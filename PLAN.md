# Konserva.Rust — план реализации

Статус: черновик плана. Код приложения ещё не написан.
Исходник для сверки: `G:\Users\Dev\GitClones\Konserva` (C# / WPF-UI, .NET 10, v1.20.2).
Целевая папка: `G:\Users\Dev\Others\Konserva.Rust`.

## 1. Цель и ограничения

- Полный перенос Konserva на чистый Rust. Не Tauri, не Electron, не WebView2.
- Только **Windows 10+ (x64)**. Мультиплатформенность не нужна. Можно свободно
  использовать Win32 API.
- Один файл `Konserva.exe`. Никаких установщиков и внешних runtime.
- Все данные только рядом с exe. Запрещено писать что-либо в `%APPDATA%`,
  `%LOCALAPPDATA%`, `%TEMP%`, `ProgramData`, реестр, документы и т. п.
  Чтение системных путей (PATH, Program Files, шрифты, реестр для списка Java)
  разрешено.
- Дизайн рисуется вручную с нуля: свои кнопки, поля, карточки, иконки, тумблеры,
  выпадающие списки, заголовок окна, статус-бар. Никаких готовых тем.
- Поведение и внешний вид — как у оригинала (тёмная тема Fluent, окно 550×700,
  язык EN/RU, темы Dark/Light/System).

## 2. Что уже лежит в папке

- `Cargo.toml` — заготовка зависимостей (см. ниже).
- `build.rs` — встраивание иконки и версии в exe через `winresource`.
- `.cargo/config.toml` — `-C target-feature=+crt-static` (статический CRT, один exe).
- `assets/app-icon.ico` — иконка из оригинала (MIT).
- `src/main.rs` — пока заглушка `hello`.
- Тулчейн: `rustc/cargo 1.100.1`, `x86_64-pc-windows-msvc`. Сеть и crates.io работают.
- `eframe 0.38.1` / `egui 0.38.1` уже скачаны в cargo-кэш.

## 3. Выбор технологий (Windows-only, 2026)

- **Окно и цикл событий**: `eframe`/`egui` 0.38 с рендерером `glow` (OpenGL).
  Это библиотека отдельного окна и немедленного (immediate-mode) UI, не фреймворк
  уровня Tauri. Даёт ввод, буфер обмена, IME, доступность, масштаб DPI.
  Своя отрисовка через `egui::Painter` — это и есть «дизайн вручную».
  Альтернатива (Win32 + Direct2D + DirectWrite) отвергнута: больше кода,
  дольше и рискованнее без визуальной проверки.
- **Платформенные вещи**: `windows-sys` — один экземпляр (mutex + FindWindowW +
  SetForegroundWindow), трей (`Shell_NotifyIconW`), определение системной темы,
  открытие папок/ссылок через `explorer.exe` / `ShellExecuteW`.
- **Асинхронность**: `tokio` (multi-thread runtime). Задачи шлют события в UI
  через `tokio::sync::mpsc::UnboundedSender<Msg>`; UI читает `try_recv()` каждый
  кадр и вызывает `ctx.request_repaint()`.
- **HTTP**: `reqwest 0.12` с `native-tls` (SChannel Windows), gzip/deflate/stream/json.
  Скачивание потоковое, в файл `.part` рядом с целевым файлом, потом rename.
  Перенаправления https разрешены; для загрузки обновлений — только https.
- **JSON**: `serde` + `serde_json`. Формат файлов совместим с C# (PascalCase),
  неизвестные поля игнорируются, недостающие заполняются значениями по умолчанию.
- **Прочее**: `serde_repr` (enum-числа как в C#), `zip 2.2` (чтение манифеста jar,
  распаковка обновлений), `sha2` (SHA-256 для обновлений, SHA-512 для Modrinth),
  `chrono`, `futures-util`, `sysinfo 0.40` (CPU/память процессов для статус-бара).
- **Шрифты**: Inter (основной, 4 начертания) и JetBrains Mono (консоль).
- **Сборка**: release, `lto = "thin"`, `opt-level = 3`, `strip`, `panic = "abort"`,
  `+crt-static`. Команда: `cargo build --release` → `target/release/Konserva.exe`.

## 4. Структура каталогов рядом с exe

```
konserva.exe
konserva.json               # настройки приложения (PascalCase, как в C#)
servers\
  servers.json              # список серверов (массив, как в C#)
  <Имя сервера>\            # файлы Minecraft-сервера (jar, libraries, mods, world...)
    .konserva-mods-cache.json   # кэш Modrinth для этого сервера (опционально)
    mod-backups\<время>\...     # бэкапы модов перед обновлением
    logs\                   # логи Minecraft-сервера (пишет сам сервер)
logs\
  konserva.log              # лог приложения (потокобезопасный, с датой)
downloads\                  # временные загрузки (инсталляторы Forge/Quilt и т.п.)
cache\
  versions_cache.json       # кэш списков версий (Minecraft/загрузчики)
i18n\                       # не нужен: переводы встроены в exe (папка не создаётся)
```

Правила:
- Корень = `std::env::current_exe()?.parent()`. Все пути строятся только от него.
- `AppConfig.ServersDirectory` из старого config.json игнорируется: серверы всегда
  в `<exe>\Servers`. Поле не пишем (или пишем пустым) для совместимости.
- Импорт сервера: папка копируется в `<exe>\Servers\<Имя>` (данные не остаются
  снаружи). Дубликат пути/имени отклоняется.
- Удаление сервера: удаляется только папка внутри `<exe>\Servers` (проверка
  канонических путей и запрет `..`).
- Атомарная запись JSON: `<file>.tmp` → копия текущего в `<file>.bak` → rename.
  При ошибке чтения — восстановление из `.bak`.
- Java-процесс запускается с `WorkingDirectory = папка сервера`, поэтому
  Minecraft пишет мир/логи/настройки только в неё.

## 5. Модули (`src/`)
- Лучше профессионально структурировать файлы и папки ппроекта,
  что бы не перегружать файлы миллионами строк. То есть важна модульность структуры.

| Файл | Содержимое |
|------|------------|
| `main.rs` | `#![windows_subsystem = "windows"]`, инициализация путей и лога, проверка единственного экземпляра, создание tokio runtime, запуск eframe |
| `paths.rs` | exe-каталог, все пути, создание `Servers`, `Logs`, `downloads`, `cache` |
| `log.rs` | глобальный логгер: `Mutex<File>`, `info/warn/error`, время, модуль |
| `model.rs` | `Server`, `ServerStatus`, `ModLoaderType`, `ModLoader`, `ServerSettings`, `ServerLaunchType`, `AppConfig`, `JavaInstallation`, `UpdateInfo`, `VersionEntry` |
| `store.rs` | чтение/запись JSON с `.tmp`/`.bak`; загрузка и сохранение config.json и servers.json |
| `i18n.rs` | `Lang { En, Ru }`, таблицы строк `t(lang, key)`, `t_fmt(lang, key, args)`, выбор по системе |
| `theme.rs` | палитры Dark/Light, размеры, шрифтовые семейства, определение системной темы |
| `icons.rs` | векторные иконки на `Painter`: play, stop, folder, trash, gear, back, chevron, plus, search, sort, filter, server, clock, memory, check, warning, refresh, save, close, min, max, terminal, cube, plug, file, list, edit, download, info |
| `widgets.rs` | кнопки (Primary/Secondary/Subtle/Danger/Icon), карточки, поля ввода, тумблеры, dropdown с popup, progress, toast, модальное подтверждение, spinner |
| `api.rs` | константы URL; загрузка списков версий MC, Fabric, Quilt, Forge, NeoForge, Paper; кэш в `cache/versions_cache.json`; `download_file` с прогрессом и `.part` |
| `java.rs` | парсинг версии Java, требуемая Java по версии MC, поиск Java (конфиг, JAVA_HOME, PATH, реестр через `reg query`, стандартные папки), `java -version` с таймаутом и без окна, выбор Java для сервера |
| `properties.rs` | редактор `server.properties`: чтение, схема полей (секции, типы Text/Int/Bool/Enum, EN/RU подписи), сохранение с сортировкой, сохранение неизвестных ключей и только присутствовавших ключей |
| `installer.rs` | установка Vanilla/Paper/Fabric/Forge/NeoForge/Quilt, `eula.txt`, `run installer`, ожидание готовности файлов, `.neoforge-launch.json`, копирование universal jar, отмена по `CancellationToken` |
| `launch.rs` | определение типа запуска папки, поиск jar, проверка `Main-Class` в `META-INF/MANIFEST.MF` (zip), сборка аргументов Java (память, кодировки, terminal, JVM-аргументы, `@args`-файлы Forge/NeoForge, `-jar ... nogui`), валидация строк версии и имени класса |
| `process.rs` | запуск Java, чтение stdout/stderr, определение готовности (`Done (`), отправка команд в stdin, мягкая остановка `stop` с таймаутом 60 с и kill, авто-перезапуск, анализ ошибок запуска (Java mismatch, порт занят, EULA) |
| `mods.rs` | список модов/плагинов, включение/выключение (`.disabled`), удаление, SHA-512, Modrinth: метаданные и обновления, проверка канала, бэкап, скачивание, проверка SHA-512, замена, кэш |
| `update.rs` | проверка `version.json` с GitHub (raw), сравнение версий, скачивание архива, SHA-256, распаковка в `downloads`, скрипт замены и перезапуска |
| `tray.rs` | иконка в трее через `Shell_NotifyIconW` (WndProc скрытого окна), меню Open/Exit, статус «серверов: N, запущено: M», режимы Never/OnClose/OnMinimize/Always |
| `single.rs` | named mutex `Global\Konserva.Rust-...`, при втором запуске — `FindWindowW` + `SetForegroundWindow` и выход |
| `app.rs` | состояние приложения, обработка сообщений, навигация, все экраны |

## 6. Модель данных (совместимость с C# JSON)

`konserva.json` (PascalCase):
```json
{
  "Theme": "System",              // System | Dark | Light
  "Language": "System",           // System | English | Russian (принимаем и en/ru)
  "JavaInstallations": [
    { "Id": "a1b2c3d4", "Name": "Oracle Java", "Path": "C:\\...\\javaw.exe",
      "Version": "21.0.2", "MajorVersion": 21, "IsDefault": true,
      "AddedDate": "2026-12-22T10:00:00" }
  ],
  "DefaultJavaId": "a1b2c3d4",
  "DefaultJavaPath": "java",
  "DefaultRamMin": 1024,
  "DefaultRamMax": 4096,
  "CheckUpdates": false,
  "UpdateCheckIntervalHours": 24,
  "MinimizeToTrayMode": "None",   // None | OnClose | OnMinimize | Always
  "DownloadSource": "VanillaApi", // VanillaApi | BMCLAPI
  "ConsoleAutoScroll": true,
  "ConsoleWordWrap": false,
  "LastUpdateCheck": "2026-12-22T10:00:00",
  "RecentServers": []
}
```
Вычисляемые поля C# (`Exists`, `DisplayName`, `IsModded`, `FullName`, `Description`,
`IsRunning`, `JvmArgsText`) не храним; при чтении serde их игнорирует.

`servers/servers.json`:
```json
[{
  "Id": "20261222-0001",
  "Name": "FancyWorld",
  "Path": "<exe>\\Servers\\FancyWorld",
  "McVersion": "1.21.1",
  "ModLoader": { "Type": 3, "Version": "1.21.1", "LoaderVersion": "0.16.0" },
  "Settings": {
    "RamMin": 1024, "RamMax": 4096, "CpuCores": 8,
    "JavaId": null, "JavaAutoSelect": true,
    "JavaArgs": ["-XX:+UseG1GC", "..."],
    "AutoRestart": false, "AutoRestartDelay": 5,
    "EnableUpnp": false, "EnableUpdateNotification": true,
    "ModBackupEnabled": true, "UpdateChannel": 0
  },
  "LastPlayed": null, "CreatedAt": "2026-12-22T10:00:00",
  "Port": 25565, "AutoStart": false, "ServerBuild": null,
  "ErrorDialogShown": false
}]
```
- `ModLoaderType`: Vanilla=0, Forge=1, NeoForge=2, Fabric=3, Quilt=4, Paper=5.
- `UpdateChannel`: Release=0, BetaOnly=1, AlphaOnly=2, All=3.
- `ServerStatus` (не хранится): Stopped, Starting, Running, Stopping, Error.
- Если `JavaArgs` отсутствует — подставить стандартный набор G1GC из оригинала;
  если пустой массив — оставить пустым (как в оригинале).
- Имя сервера: 1–50 символов, обрезать; запрет `\/:*?"<>|`.
- Порт: 1–65535, по умолчанию 25565.
- RAM: min 256, max 65536, `RamMin <= RamMax`; по умолчанию 1024/4096.
- ID: `yyyyMMdd-XXXX` (hex), счётчик продолжается от максимума загруженных.

## 7. Внешние API (из оригинала)

| Назначение | URL |
|---|---|
| Манифест версий MC | `https://launchermeta.mojang.com/mc/game/version_manifest.json` (зеркало: `https://bmclapi2.bangbang93.com/mc/game/version_manifest.json`) |
| JSON версии MC | поле `versions[].url`, внутри `downloads.server.url` |
| Fabric loader | `https://meta.fabricmc.net/v2/versions/loader/{mc}` → `[].loader.version` |
| Fabric installer | `https://meta.fabricmc.net/v2/versions/installer` → `[0].version` |
| Fabric server jar | `.../v2/versions/loader/{mc}/{loader}/{installer}/server/jar` (fallback BMCLAPI fabric-meta) |
| Quilt loader | `https://meta.quiltmc.org/v3/versions/loader/{mc}` → `[].loader.version` (стабильные первыми, потом `-beta`) |
| Quilt installer | `https://meta.quiltmc.org/v3/versions/installer` → `[0].url`, `[0].version` |
| Forge версии | `https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml` (теги `<version>` с префиксом `{mc}-`, срезать префикс, 50 шт.) / BMCLAPI `https://bmclapi2.bangbang93.com/forge/minecraft/{mc}` → `[].version` |
| Forge promos | `https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json` → `promos["{mc}-latest|recommended"]` |
| Forge installer | `https://maven.minecraftforge.net/net/minecraftforge/forge/{mc}-{ver}/forge-{mc}-{ver}-installer.jar` (fallback files.minecraftforge.net/maven/...) |
| NeoForge версии | `https://bmclapi2.bangbang93.com/neoforge/list/{mc}` → `[].version`; fallback Maven XML `https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml` (префикс `21.1.` для MC 1.21.1) |
| NeoForge installer | `https://maven.neoforged.net/releases/net/neoforged/{neoforge|forge}/{ver}/...-installer.jar`; для MC < 1.21 пробовать оба пути; fallback `https://maven.neoforged.net/api/v1/installer/{mc}-{ver}` |
| Paper версии | `https://fill.papermc.io/v3/projects/paper/versions` |
| Paper builds | `https://fill.papermc.io/v3/projects/paper/versions/{mc}/builds` → `[].id`, `channel` (`STABLE`/`ALPHA`), `downloads["server:default"].url` |
| Modrinth | `https://api.modrinth.com/v2`; POST `/version_files`, `/version_files/update`, GET `/projects?ids=[...]` |
| Обновление приложения | `https://raw.githubusercontent.com/vanja-san/Konserva/master/.github/version.json` |

Таймауты: списки 10–15 с, скачивание 5 мин, инсталляторы 5 мин. User-Agent
`Konserva/1.0`. Ретрай 1–2 раза для GET списков.

## 8. Установка серверов

Общее: создать папку сервера, по прогрессу слать строки в UI, в конце создать
`eula.txt` (`eula=true`, дата). При отмене — токен и kill процесса инсталлятора.

- **Vanilla**: манифест → JSON версии → `downloads.server.url` → `server.jar`.
- **Paper**: выбрать `loaderVersion` (номер билда из строки «131 (ALPHA)»), иначе
  первый STABLE, иначе первый; скачать `server.jar`; сохранить `ServerBuild`.
- **Fabric**: выбрать loader; installer версию; `fabric-server-launch.jar`.
- **Quilt**: скачать `quilt-installer.jar` в `downloads`; выполнить
  `java -Dfile.encoding=UTF-8 -jar <installer> install server {mc} --download-server`
  в папке сервера; перенести содержимое `server\*` в корень; удалить инсталлятор;
  успех = код 0 или есть `quilt-server-*.jar`.
- **Forge**: определить версию; скачать `downloads\forge-installer.jar`; выполнить
  `java -Dfile.encoding=UTF-8 -jar <installer> --installServer` в папке сервера;
  успех = `installed successfully` / код 0 / есть `run.bat` / `libraries` /
  `forge-*.jar`; скопировать `forge-*-universal.jar` из `libraries` в корень как
  `forge-{ver}.jar`.
- **NeoForge**: аналогично Forge; после установки сохранить
  `.neoforge-launch.json`: `{ "ClassPath": "<относительный путь к win_args.txt или classpath>", "MainClass": "net.neoforged.bootstrap.Bootstrap", "ArgsFile": "win_args.txt"|null }`.
- После установки Forge/NeoForge/Quilt — ждать стабилизацию файлов (до 60 с,
  проверка возможности открыть jar на чтение с share=none).
- Скачивание: поток в `.part`, репорт процентов; при ошибке primary URL (Fabric) —
  переключиться на зеркало.

## 9. Запуск сервера

Порядок старта:
1. Статус `Starting`. Записи в консоль: заголовок, параметры сервера.
2. Проверить папку, `eula.txt` (`eula=true`), найти jar и тип запуска.
3. Выбрать Java:
   - `JavaAutoSelect`: ищем среди установленных с `MajorVersion >= required`,
     сначала точное совпадение; иначе default.
   - Иначе — Java из `settings.JavaId`; если не найдена — default; иначе любая.
   - Проверить Java (`java.exe -version`, таймаут 10 с, без окна).
4. `required = get_required_java_version(mcVersion)`:
   - major >= 26 → 25;
   - 1.21+ → 21; 1.20.5+ → 21;
   - 1.18–1.20.4 → 17; 1.17 → 16; иначе 8.
   Если найденная Java меньше требуемой — ошибка с понятным текстом.
   Для Java 8 + Forge/NeoForge и версии >= 8u400 — предупреждение.
5. Аргументы:
   - `-Xms{RamMin}M -Xmx{RamMax}M`
   - `-Dfile.encoding=UTF-8 -Dstdout.encoding=UTF-8 -Dstderr.encoding=UTF-8`
   - `-Dterminal.jline=false -Dterminal.ansi=false`
   - пользовательские `JavaArgs` (пропускать `ParallelRefProcEnabled` при Java >= 26)
   - для NeoForge: из `.neoforge-launch.json`; если `ArgsFile` — прочитать
     относительный файл аргументов (`win_args.txt`) и вставить его токены; иначе
     `-cp "<ClassPath>" <MainClass>`; в конце `nogui`. Валидировать `MainClass`
     (Java-идентификаторы через точку) и что `ClassPath` относительный.
   - для Forge без `Main-Class` в jar: найти
     `libraries/net/minecraftforge/forge/<самая новая>/win_args.txt`, вставить
     аргументы, `nogui`.
   - иначе `-jar "<имя или относительный путь>" nogui`.
6. Если `server.properties` отсутствует — создать пустой файл.
7. Запуск процесса без окна (`CREATE_NO_WINDOW`), рабочая папка = папка сервера.
   stdout и stderr читать построчно в UTF-8, слать в UI и писать в
   `Logs\konserva.log`. Готовность: строка содержит `Done (` или
   `For help, type` → статус `Running`, запись «Server started successfully».
   Считать игроков по `joined the game` / `left the game` (для статуса).
8. Остановка: если не готов — kill; если готов — команда `stop`, ждать до 60 с,
   потом kill. Статус `Stopping` → `Stopped`.
9. Выход процесса: статус `Stopped` (или `Error`), если был `AutoRestart` и
   остановка не ручная — через `AutoRestartDelay` секунд запустить заново.
10. Отправка команд из UI: писать в stdin + `\n`, дублировать в консоль как `> cmd`.
11. При выходе из приложения — остановить все серверы (таймаут 15 с + kill
    дерева процессов), потокобезопасно.
12. Ошибки старта: «Java не найдена», «несовместимая Java», «EULA не принята»,
    «jar не найден», «порт занят» (`BindException`/`Address already in use`),
    «Java 8 ≥ 8u400» — показывать через toast/диалог и в консоли.

## 10. Моды, плагины, обновления

- Папка: `mods` (Vanilla нет; Paper → `plugins`). Если папки нет — подсказка
  «запустите сервер хотя бы раз».
- Файлы `.jar` и `.jar.disabled`: включён/выключен, размер, имя, версия.
- Действия: включить/выключить (переименование), удалить (с подтверждением),
  открыть папку, «включить/выключить все», обновить список.
- Метаданные и обновления (Modrinth):
  - SHA-512 каждого jar; POST `version_files` → локальная версия (id, project_id,
    version_number, date_published); POST `version_files/update` с `loaders`,
    `game_versions=[mcVersion]`, `version_types` по каналу (Release→release,
    BetaOnly→beta, AlphaOnly→alpha, All→release+beta+alpha) → последняя версия.
  - Обновление есть, если SHA-512 нового primary-файла отличается и
    `date_published` новее локальной. Запасной вариант: GET версии проекта и
    мягкое сравнение major.minor.
  - Маппинг загрузчиков: Fabric→fabric, Forge→forge, NeoForge→neoforge,
    Quilt→quilt; Paper — обновления плагинов не поддерживаются.
  - Кэш: `<server>/.konserva-mods-cache.json` (хеши, заголовки, апдейты, время).
  - Применение: скачать во временный файл в той же папке, проверить SHA-512,
    бэкап старого в `mod-backups/<yyyyMMdd-HHmmss>/` (если включён), заменить
    (сохранить `.disabled`, если был выключен). Имя файла из API — только базовое
    имя без `..` и разделителей.
  - Обновления только при остановленном сервере.

## 11. Обновление приложения

- GET `version.json` → `latestVersion`, `downloads.full/deps {url, sizeBytes, sha256}`.
- Сравнить с `1.20.2`. Если новее — кнопка «Доступно обновление» в статус-баре.
- Скачать выбранный архив в `downloads`, проверить SHA-256 и размер.
- Распаковать в `downloads/update-<ver>/`, записать `downloads/apply-update.cmd`
  (ждёт завершения Konserva.exe, копирует новый exe рядом, запускает его и
  удаляется), запустить скрипт и закрыть приложение.
- Все файлы — только в `downloads` рядом с exe.

## 12. Дизайн UI (как на скриншотах оригинала)

Окно 550×700 (мин. 550×500), без системной рамки, своя строка заголовка 32 px:
- слева: стрелка «назад» (на внутренних страницах), иконка, «Konserva Manager»;
- справа: шестерёнка (настройки), разделитель, свернуть, развернуть, закрыть.
- Перетаскивание окна: `ViewportCommand::StartDrag`; кнопки: `Minimized`,
  `Maximized`, `Close`. Двойной клик по заголовку — развернуть.

### Экран «Серверы»
- Строка поиска (placeholder «Search...») + dropdown сортировки (иконка) +
  dropdown фильтра (тип/статус) + акцентная кнопка «+ Create Server».
- Список карточек (высота ~64): иконка сервера, имя (14 SemiBold), вторая строка
  `26.1 • Fabric • Port: 25565` (12, третичный цвет); справа точка статуса
  (серый/accent/зелёный/красный, мигание при Starting/Stopping), кнопки
  Play/Stop, папка, корзина, шеврон вправо.
- Клик по карточке → детальная страница; Play/Stop — запуск/остановка.
- Пусто: по центру «No Servers» и «Create your first server to get started».
- Сортировки: Name, Status, Type, Version; фильтры: All Types/…; All Servers/
  Running/Stopped.

### Экран «Создать сервер»
- Прокручиваемая группа карточек: Name + Minecraft Version (dropdown с
  версиями; загрузка в фоне); Mod Loader + Loader Version (dropdown со
  спиннером загрузки версий); тумблер «Show pre-releases»; Folder
  (путь по умолчанию `<exe>\servers\<Name>`, кнопка Browse — нативный диалог
  выбора папки); ошибки валидации красным 11 px.
- Нижняя панель: Import, статус установки со спиннером и процентами, кнопка
  Create (Primary), во время установки — Cancel. При ошибке — красный текст.
- Import: выбрать папку → найти jar (server.jar, fabric-server-launch.jar,
  quilt-server-*.jar, forge-*.jar, neoforge-*.jar), определить версию по
  `version.json`/имени, скопировать в `servers\<Name>`, добавить в список.

### Экран «Сервер»
- Шапка: имя (16 Bold), строка `1.21.1 • Fabric` (12), справа кнопка
  Start/Stop с иконкой и текстом, папка, корзина (красная).
- Панель вкладок: Console | Mods | Plugins слева; справа иконки
  Properties (файл) и Settings (шестерёнка). Активная вкладка подсвечена фоном.
- **Console**: большая панель `#2D2D2D`, строки лога (моно, автоскролл, перенос
  по настройке), пустое состояние «Console is empty — start the server»;
  снизу поле ввода команды + кнопка Send; кнопка очистки.
- **Mods/Plugins**: заголовок «Installed Mods List» + счётчик, кнопки
  «обновить список», «папка», «проверить обновления», «обновить все»;
  прокручиваемый список карточек: иконка куба, имя/версия (при апдейте
  `1.0 -> 1.2`), справа кнопка обновления, тумблер, корзина.
- **Settings**: карточки: Server name; Memory Allocation (Min/Max RAM);
  Auto-Restart (тумблер + задержка); Mod updates (бэкап, канал, удалить бэкапы);
  Java (авто-выбор + dropdown Java); JVM Arguments (многострочное поле);
  UPnP (тумблер, Check UPnP / Check Port). Предупреждение, если сервер запущен.
  Кнопка Save внизу; изменения применяются к `servers.json`.
- **Properties**: прокручиваемые секции (General, Game Mode, World, Network,
  RCON, Permissions, Performance, Whitelist, Query, Management Server, Resource
  Pack, Logging, Data Packs, Text Filtering) с подписями и описаниями;
  поля Text/Int/Bool/Enum; внизу Save / Reset / Reload и статус
  «Properties loaded/saved». Сохранять только ключи, которые были в файле
  (если файл существовал), неизвестные ключи сохранять без изменений.

### Экран «Настройки»
- Секции-карточки: Appearance (Theme, Language); Console (Auto-scroll, Word
  Wrap); Downloads (Download Source); General (Servers Directory — только
  отображение/открыть, Global RAM defaults); Java (список установленных с
  версией/путём/«по умолчанию», Scan, Add Java через диалог выбора файла,
  Delete); Updates (Check for Updates, On Launch/Scheduled, интервал);
  Minimize to Tray; About (иконка, версия, поддерживаемые загрузчики, ссылки).
- Изменения сохраняются сразу в `konserva.json`, тема и язык применяются на лету.

### Статус-бар (28 px)
Иконка серверов + всего; зелёная галочка + запущено; часы + CPU %; память +
MB; имя выбранной Java; справа `v1.20.2` и статус обновления (кнопка
«Update»/спиннер/галочка).

### Общие элементы
- Toast-уведомления внизу по центру: успех/ошибка/инфо, автоскрытие 4–5 с.
- Модальное подтверждение (удаление сервера/мода, удаление Java) с кнопками
  Delete/Cancel, затемнение фона.
- Спиннер: дуга, вращающаяся по таймеру (request_repaint каждые 16 мс,
  только пока есть активные спиннеры).
- Dropdown: popup `Area` под кнопкой, фон `#2B2B2B`, рамка, тень, скругление 6,
  подсветка hover, галочка/полоса у выбранного, закрытие по клику вне.

## 13. Локализация

- `Lang::En` / `Lang::Ru`; «System» → по `GetUserDefaultUILanguage()` /
  `CurrentUICulture`: `ru` → Ru, иначе En.
- Все строки UI через `t(lang, key)`; у каждой строки есть EN и RU вариант.
- Названия загрузчиков и версии не переводятся.
- Сообщения консоли Konserva (старт, Java, ошибки) — через словарь.

## 14. Трей и единственный экземпляр (Windows-only)

- Mutex `Global\Konserva.Rust-{guid}` через `CreateMutexW`. Если уже занят —
  найти окно по заголовку (`FindWindowW`), `ShowWindow(SW_RESTORE)`,
  `SetForegroundWindow`, выйти.
- Трей: скрытое окно + `Shell_NotifyIconW` (иконка из ресурса), WM_APP-сообщение
  для клика/меню, всплывающее меню `CreatePopupMenu`/`TrackPopupMenu`
  (Open Konserva, статус, Exit). Режимы: OnClose — при закрытии окна в трей;
  OnMinimize — при сворачивании; Always — и то, и другое; Never — обычный выход.
  Приложение без окна продолжает работать, пока серверы запущены.

## 15. Надёжность и безопасность

- Валидация версий MC (`^[0-9A-Za-z][0-9A-Za-z._-]*$`, ≤ 64) перед подстановкой
  в URL и аргументы; валидация `MainClass`; запрет абсолютного `ClassPath`.
- Все имена файлов из внешних API — только базовое имя, без `..` и разделителей.
- Удаление сервера — только путь внутри `<exe>\servers`.
- Все загрузки — в `downloads` или папку сервера; временные `.part` удалять.
- SHA-256 для обновлений приложения, SHA-512 для модов.
- Ошибки сети/файлов логировать и показывать пользователю, не падать.
- Лог приложения: `Logs\konserva.log`, ротация при > 2 МБ (старый → `.old`).

## 16. Этапы реализации

1. **Каркас**: `paths`, `log`, `model`, `store`, `i18n`, `theme`, `icons`,
   `widgets`; окно eframe с кастомным заголовком, статус-баром и пустыми
   экранами; проверить `cargo build`.
2. **Серверы**: список, поиск/сортировка/фильтр, добавление/удаление/переименование,
   создание папки, открытие папки, сохранение `servers.json`.
3. **Версии и установка**: `api`, `java`, `installer`, `launch`; страница
   создания со всеми загрузчиками, импорт, прогресс, `eula.txt`.
4. **Процесс**: `process`, консоль, запуск/остановка/команды, авто-перезапуск,
   статусы, анализ ошибок, автообновление статус-бара.
5. **Свойства**: `properties` и экран редактора.
6. **Моды**: `mods`, экран модов/плагинов, Modrinth.
7. **Настройки**: тема, язык, Java-скан, источники загрузки, трей.
8. **Обновление приложения**: `update`, проверка, скачивание, установка.
9. **Полировка**: тосты, модальные окна, анимации, DPI, иконка, winresource.
10. **Проверка**: `cargo build --release`, запуск exe, ручная проверка экранов,
    создание Vanilla-сервера, запуск/остановка, отсутствие записей вне папки
    (проверить `%APPDATA%`, `%LOCALAPPDATA%`, `%TEMP%` до/после запуска).

## 17. Проверка результата

- `cargo build --release` без ошибок и предупреждений (включить
  `#![deny(warnings)]` или `-D warnings` для своего кода).
- `target/release/konserva.exe` запускается на Windows 10+ x64, один файл.
- После запуска и работы новые файлы появляются только в папке exe
  (`config.json`, `servers\`, `logs\`, `downloads\`, `cache\`).
- Сценарии: создание Vanilla/Fabric/Paper сервера, старт, консоль, стоп,
  редактор свойств, список модов, смена языка/темы, повторный запуск exe не
  открывает второе окно.
- Ограничения честно перечислить в итоговом отчёте (что не проверено вживую).

## 18. Заметки по оригиналу (полезные детали)

- Стандартные JVM-аргументы: `-XX:+UseG1GC -XX:MaxGCPauseMillis=200
  -XX:+ParallelRefProcEnabled -XX:+UnlockExperimentalVMOptions
  -XX:+DisableExplicitGC -XX:+AlwaysPreTouch -XX:G1NewSizePercent=30
  -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20
  -XX:G1HeapWastePercent=5 -XX:G1MixedGCCountTarget=4
  -XX:InitiatingHeapOccupancyPercent=15`.
- Определение типа запуска по файлам: `fabric-server-launch.jar` → Fabric;
  `quilt-server-*.jar` → Quilt; `forge-*.jar`/`*-shim.jar` → Forge;
  `neoforge-*.jar`/`.neoforge-launch.json` → NeoForge; иначе Standard.
- Поиск jar: `server.jar`, `fabric-server-launch.jar`, `quilt-server-*.jar`,
  `paper.jar`, `forge-*.jar` (только с `Main-Class`), `*-shim.jar` (только с
  `Main-Class`); для современного Forge/NeoForge — пусто.
- Аргументы-файлы Forge: `libraries\net\minecraftforge\forge\<версия>\win_args.txt`;
  NeoForge: `libraries\net\neoforged\{neoforge|forge}\<версия>\win_args.txt`.
- Ошибка Java: форматы сообщений `Java X+`, `class file version XX.0`,
  `Current Java is X but we require at least Y`, `Java X`.
- Версия Java из вывода: `version "21.0.2"` → 21; `1.8.0_392` → 8.
- Paper build из строки «131 (ALPHA)» — ведущее число.
- Сравнение версий загрузчиков — по числовым частям через точку; у Paper
  сравнивать число до пробела.
- Сохранение `server.properties`: заголовок `#Minecraft server properties`,
  вторая строка с датой, ключи по алфавиту, булевы `true/false` в нижнем
  регистре.
- `ModUpdateChannel` → version_types: Release→["release"], BetaOnly→["beta"],
  AlphaOnly→["alpha"], All→["release","beta","alpha"].
