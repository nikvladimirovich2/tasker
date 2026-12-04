# Публикация в Microsoft Store («Tasks schedule»)

В Microsoft Store приложение называется **Tasks schedule** (имя «Tasker» там занято). Пакет — **MSIX**. Распространение бесплатное, во всех доступных регионах, на языках интерфейса: английском, русском, сербском (латиница и кириллица) и китайском (упрощённом).

Вручную нужно сделать только то, что требует вашего аккаунта Microsoft. Всё остальное лежит в репозитории или собирается в CI.

## Что есть в репозитории

| Что | Где |
|---|---|
| Манифест MSIX (шаблон) | `packaging/msix/AppxManifest.xml` |
| Логотипы пакета (плитки, панель задач, Store logo) | `packaging/msix/Assets/`, генерирует `python tools/msstore_assets.py package` |
| Сборка `.msix` | `packaging/msix/build-msix.ps1`; в CI это job `windows` → артефакт **`msstore-msix`** |
| Установка для проверки (самоподписанный сертификат) | `packaging/msix/test-install.ps1` |
| Тексты страницы в магазине, 5 языков | `docs/store/msstore/<язык>.md`; лимиты проверяет `python tools/check_msstore_listing.py` |
| Скриншоты 1920×1080, 5 языков × 4 | `docs/store/msstore/screenshots/<язык>/`; рендерит CI (артефакт `store-screenshots`), раскладывает `python tools/msstore_assets.py listing <папка>` |
| Обложки для магазина 1:1 и 2:3 | `docs/store/msstore/images/` |
| Политика конфиденциальности | https://nikvladimirovich2.github.io/tasker/privacy.html |

### Чем версия из Store отличается от setup.exe (код в `crates/app/src/platform/windows.rs`)

- **Автозапуск** работает через startup task пакета (`TaskerStartup`), а не через ключ `HKCU\…\Run`: внутри MSIX Windows этот ключ игнорирует. Флажок «Запускать вместе с системой» в настройках включает и выключает эту задачу. Если пользователь выключил Tasks schedule в «Параметры → Приложения → Автозагрузка», включить обратно может только он сам; приложение в этом случае показывает подсказку.
- **Данные** лежат в `%LOCALAPPDATA%\Packages\<пакет>\LocalState`. Кнопка «Открыть папку с данными» открывает именно её. При удалении приложения Windows удаляет эту папку; об этом сказано в описании магазина.
- **Перенос данных.** При первом запуске, если найден `%APPDATA%\Tasker\tasker.db` от версии с setup.exe, задачи копируются оттуда. Старая папка не трогается.
- **Toast-уведомления** приходят от имени пакета (`<семейство>!Tasker`).
- **Командная строка:** псевдоним `tasker.exe`, поэтому `tasker --add "…"` работает из терминала.
- **Название** в заголовке окна и в трее — «Tasks schedule». Это совпадает с названием в магазине, сертификация такое расхождение проверяет.

## 1. Аккаунт разработчика (один раз)

1. Откройте https://storedeveloper.microsoft.com → **Get started** → войдите учётной записью Microsoft.
2. Тип аккаунта: **Individual** (физическое лицо). [ПРОВЕРИТЬ] С 2025 года регистрация физлиц бесплатна, раньше стоила около $19. Microsoft попросит подтвердить личность документом и селфи; проверка занимает от нескольких часов до нескольких дней.
3. Publisher display name: **nikvladimirovic**. Под этим именем приложение будет показано в магазине; используйте то же значение, что ниже в `MSIX_PUBLISHER_DISPLAY_NAME`.

## 2. Резервирование имени

Partner Center → **Apps and games** → **New product** → **MSIX or PWA app** → имя **Tasks schedule** → **Reserve product name**.

Это имя используется во всех языках: в манифесте одно `DisplayName`. Если позже захочется локализованные названия, каждое нужно отдельно зарезервировать в **Product management → Manage product names** и добавить в манифест через `resources.pri`.

## 3. Идентификатор пакета → переменные GitHub

Partner Center → Tasks schedule → **Product management → Product identity**. Там три значения:

| Partner Center | Переменная репозитория (GitHub → Settings → Secrets and variables → Actions → **Variables**) | Пример |
|---|---|---|
| Package/Identity/Name | `MSIX_IDENTITY_NAME` | `12345Nikvladimirovic.TasksSchedule` |
| Package/Identity/Publisher | `MSIX_PUBLISHER` | `CN=1A2B3C4D-5E6F-…` |
| Package/Properties/PublisherDisplayName | `MSIX_PUBLISHER_DISPLAY_NAME` | `nikvladimirovic` |

Это не секреты: Microsoft сам публикует их в каждом пакете. Без этих переменных CI собирает MSIX с заглушками. Такой пакет годится для проверки, но Partner Center его отклонит, а сборка по тегу `v*` без переменных падает.

## 4. Сборка пакета

1. Обновите версию в `Cargo.toml` (`[workspace.package] version`) и `CHANGELOG.md`, закоммитьте.
2. `git tag v1.0.2 && git push origin main v1.0.2`.
3. GitHub → Actions → запуск ci для тега → **Artifacts** → скачайте **`msstore-msix`**. Внутри `Tasker-1.0.2-x64.msix`; именно этот файл загружается в Store.
   - Версия пакета — `1.0.2.0`: четвёртая цифра всегда 0, этого требует Store.
   - Каждая следующая загрузка должна иметь версию больше предыдущей.
   - Пакет не подписан: его подписывает Microsoft после сертификации.
   - На GitHub Release MSIX не попадает: неподписанный пакет вне Store не устанавливается.

Собрать локально (нужен Windows SDK: `winget install Microsoft.WindowsSDK.10.0.26100`):
```powershell
cargo build --release -p tasker
cargo about generate --workspace about.hbs -o THIRD_PARTY_LICENSES.html   # cargo install cargo-about --features cli
$env:MSIX_IDENTITY_NAME="…"; $env:MSIX_PUBLISHER="CN=…"; $env:MSIX_PUBLISHER_DISPLAY_NAME="nikvladimirovic"
pwsh packaging\msix\build-msix.ps1 -Version 1.0.2      # -> dist\Tasker-1.0.2-x64.msix
```

## 5. Проверка на своём ПК перед загрузкой

В PowerShell **от администратора**:
```powershell
pwsh -File packaging\msix\test-install.ps1 .\Tasker-1.0.2-x64.msix     # подписывает копию тестовым сертификатом и ставит
```
Что проверить:
- [ ] «Tasks schedule» есть в меню «Пуск» с синей иконкой с галочкой; окно открывается, в заголовке «Tasks schedule».
- [ ] Настройки → «Запускать вместе с системой» включён. В «Параметры → Приложения → Автозагрузка» есть Tasks schedule. После перезахода в Windows приложение запускается свёрнутым в трей.
- [ ] Задача со сроком через 2 минуты: приходит toast от «Tasks schedule» и окно-напоминание с кнопками.
- [ ] В терминале `tasker --add "Проверка @через 1ч"` добавляет задачу в запущенное окно.
- [ ] «Открыть папку с данными» открывает `…\Packages\…\LocalState`, в ней `tasker.db`.
- [ ] Если стояла версия из setup.exe, её задачи появились.

Удалить: `pwsh -File packaging\msix\test-install.ps1 .\Tasker-1.0.2-x64.msix -Uninstall`.

Дополнительно можно прогнать Windows App Certification Kit из SDK: те же проверки делает Store.
```powershell
& "${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe" test -appxpackagepath .\Tasker-1.0.2-x64.test-signed.msix -reportoutputpath $env:TEMP\wack.xml
```

## 6. Отправка (Partner Center → Tasks schedule → **Start your submission**)

### Pricing and availability
- **Markets:** выберите все (**Select all**). Список рынков определяет Microsoft; если какой-то рынок недоступен, он просто не показан.
- **Visibility:** Public audience, *Make this product available and discoverable in the Store*.
- **Pricing:** **Free**. Free trial — нет. Sale pricing — нет.
- **Schedule:** *As soon as possible* (или выбранная дата).

### Properties
- **Category:** Productivity. Subcategory нет.
- **Privacy policy URL:** `https://nikvladimirovich2.github.io/tasker/privacy.html`
- **Website:** `https://github.com/nikvladimirovich2/tasker`
- **Support contact info:** `nikvladimirovich2@gmail.com` (или `https://github.com/nikvladimirovich2/tasker/issues`)
- **Product declarations:**
  - «This app allows users to make purchases, but does not use the Microsoft Store commerce system» — **нет**.
  - «Customers can install this app to alternate drives or removable storage» — **да**.
  - «Windows can include this app's data in automatic backups to OneDrive» — по желанию; данные — это задачи пользователя, **да** разумно.
  - «This product has been tested to meet accessibility guidelines» — **нет**.
- **System requirements:** Minimum hardware — ничего не отмечать. Текст про OpenGL 2.0 — в поле *Additional system requirements* листинга.

### Age ratings
Заполните анкету IARC:
- тип — *Productivity / Utility* («All other app types», если такого варианта нет);
- на все вопросы о насилии, азартных играх, общении пользователей, покупках, местоположении и персональных данных — **No**;
- приложение не делится данными и не позволяет пользователям общаться.

Ожидаемый рейтинг — 3+ / Everyone.

### Packages
Загрузите `Tasker-<версия>-x64.msix`. Device families: только **Windows 10/11 Desktop**. Остальные (Xbox, Team, Holographic) снимите, если Partner Center их отметил.

После загрузки Partner Center покажет языки из манифеста: en-US, ru-RU, sr-Latn-RS, sr-Cyrl-RS, zh-Hans-CN.

### Store listings
Для каждого из пяти языков (**Add/remove languages**, если какого-то нет) скопируйте поля из `docs/store/msstore/<язык>.md`. Заголовки разделов файла совпадают с названиями полей Partner Center.
- **Screenshots (Desktop):** `docs/store/msstore/screenshots/<язык>/1-today.png … 4-settings.png` (1920×1080) с подписями из раздела *Screenshot captions*.
- **Store logos:** *2:3 poster art* → `docs/store/msstore/images/poster-720x1080.png`, *1:1 box art* → `box-art-1080x1080.png`, *1:1 app tile icon / Store logo 300×300* → `store-logo-300x300.png` (все в `docs/store/msstore/images/`). Они общие для всех языков: в каждом листинге можно выбрать уже загруженные.
- **Product name** везде **Tasks schedule**.

### Submission options → Notes for certification
```
Tasks schedule is a fully offline desktop task manager (Win32, Rust + OpenGL 2.0). No account or login is required; it makes no network requests.
How to test: type "Test !1 @in 2m" in the field at the top and press Enter; after 2 minutes a toast and an always-on-top reminder window with Done / +15 min / +1 hour / Tomorrow appear. Settings (left list) contains language, reminders, hotkey (Ctrl+Alt+N), start with Windows (StartupTask) and JSON export/import.
The app needs a graphics driver with OpenGL 2.0 or newer. On a VM without a GPU driver it shows a message explaining this instead of the window; please test on a PC or a VM with GPU acceleration.
Closing the window hides the app to the system tray (notification area); use the tray menu "Quit" to exit.
```

### Restricted capability `runFullTrust` → justification
При загрузке пакета Partner Center спросит, зачем нужна эта возможность. Ответ:
```
Tasks schedule is a classic Win32 desktop application (Rust, OpenGL rendering) packaged as MSIX with the Desktop Bridge; it is not a UWP app. runFullTrust is required for any packaged Win32 desktop app: it uses a system tray icon, a global hotkey (RegisterHotKey), a local named pipe for single-instance and its command line (tasker --add), and stores its SQLite database in the package's LocalState folder. It does not elevate, install drivers or services, or access the network.
```

**Submit to the Store.** Сертификация обычно занимает от нескольких часов до 3 рабочих дней. Результат приходит на почту и виден в Partner Center.

## 7. После публикации

- В Partner Center → **Product identity** есть ссылка на страницу (`https://apps.microsoft.com/detail/<Store ID>`). Добавьте её в README, в таблицу «Install».
- Обновления: новая версия в `Cargo.toml` → тег → артефакт `msstore-msix` → в Partner Center **Update** submission → Packages: загрузите новый `.msix`, старый удалите → **What's new in this version** во всех языках → Submit.

## Риски, которые стоит знать заранее

- **OpenGL 2.0.** Если тестировщик Microsoft запустит приложение на виртуальной машине без видеодрайвера, вместо окна будет сообщение об ошибке, и пакет могут отклонить по политике 10.1.2 («app must be functional»). Примечание для сертификации это объясняет. Надёжное решение — запасной рендерер wgpu/WARP, он запланирован на 1.1 (`docs/ROADMAP.md`).
- **Удаление стирает данные** Store-версии. Это стандартное поведение MSIX. В описании магазина и в политике конфиденциальности об этом сказано; экспорт в JSON есть в настройках.
- **Сербская кириллица и китайский** в листинге — мои переводы, как и в самом приложении (`docs/STATUS.md`). Перед публикацией их желательно показать носителям.
