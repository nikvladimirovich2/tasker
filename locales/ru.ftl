# Tasker — русский
app-title = Tasker

## Views
view-today = Сегодня
view-upcoming = Предстоящие
view-background = Фон
view-onhold = Отложено / пауза / ожидание
view-done = Завершённые
view-settings = Настройки
view-empty = Здесь пусто.

## Quick add and search
quick-add-hint = Новая задача… (!1 высокий приоритет, @завтра 18:30 срок)
quick-add-error-title = Сначала введите название, потом !приоритет и @дату.
quick-add-error-date = Не удалось понять дату: { $expr }
search-hint = Поиск по названию и описанию

## Statuses
status-todo = К выполнению
status-in_progress = В работе
status-waiting = Ожидание
status-paused = На паузе
status-postponed = Отложено
status-done = Выполнено
status-cancelled = Отменено

## Priorities
priority-high = Высокий
priority-medium = Средний
priority-low = Низкий
priority-none = Без приоритета

## Task fields
field-title = Название
field-description = Описание
field-status = Статус
field-priority = Приоритет
field-due = Срок
field-due-hint = напр. завтра 18:30, 31.12 10:00, через 2ч
field-repeat = Повтор
field-return = Вернуть в «К выполнению»
field-created = Создана
field-updated = Изменена
field-completed = Завершена
field-history = История
due-none = Без срока
due-clear = Убрать срок
due-invalid = Не удалось понять дату.
due-today = Сегодня { $time }
due-tomorrow = Завтра { $time }
due-overdue = Просрочено

## Repeat rules
repeat-none = Не повторять
repeat-daily = Ежедневно
repeat-weekdays = По будням
repeat-weekly = Еженедельно
repeat-monthly = Ежемесячно (то же число)
repeat-monthly-last = Ежемесячно (последний день)
repeat-yearly = Ежегодно
repeat-interval = Каждые
repeat-unit = { $unit ->
    [day] { $n ->
        [one] день
        [few] дня
       *[many] дней
    }
    [week] { $n ->
        [one] неделю
        [few] недели
       *[many] недель
    }
    [month] { $n ->
        [one] месяц
        [few] месяца
       *[many] месяцев
    }
   *[year] { $n ->
        [one] год
        [few] года
       *[many] лет
    }
}
repeat-needs-due = Сначала задайте срок: повторяющейся задаче он нужен.
repeat-apply = Применить повтор

## Week days (Monday first)
wd-mo = Пн
wd-tu = Вт
wd-we = Ср
wd-th = Чт
wd-fr = Пт
wd-sa = Сб
wd-su = Вс

## Actions
action-save = Сохранить
action-cancel = Отмена
action-delete = Удалить
action-delete-confirm = Удалить задачу вместе с историей?
action-done = Выполнено
action-snooze-15 = +15 мин
action-snooze-60 = +1 час
action-snooze-tomorrow = Завтра
action-open = Открыть
action-dismiss = Скрыть
action-set-status = Статус
action-set-priority = Приоритет
action-close = Закрыть

## Notifications
notify-due = Срок наступил
notify-pre = Срок через { $min } мин
notify-repeat = Всё ещё не выполнено (напоминание { $n })
notify-returned = Снова «К выполнению»
notify-summary-title = { $n ->
    [one] { $n } задача просрочена, пока Tasker не работал
    [few] { $n } задачи просрочены, пока Tasker не работал
   *[many] { $n } задач просрочено, пока Tasker не работал
}
reminder-counter = { $i } из { $n }

## Overdue counter (title bar and tray)
overdue-count = { $n ->
    [one] { $n } просрочена
    [few] { $n } просрочены
   *[many] { $n } просрочено
}

## Tray
tray-show = Показать Tasker
tray-add = Новая задача
tray-quit = Выход

## Settings
settings-language = Язык
settings-language-system = Язык системы
settings-serbian-script = Сербская письменность
settings-script-latin = Латиница
settings-script-cyrillic = Кириллица
settings-first-day = Первый день недели
settings-autostart = Запускать вместе с системой (свёрнутым)
settings-autostart-windows = Отключить автозапуск может и Windows: Параметры → Приложения → Автозагрузка.
settings-autostart-open = Открыть
settings-autostart-blocked = Автозапуск выключен в параметрах Windows. Включите «Tasks schedule» в разделе Параметры → Приложения → Автозагрузка.
settings-pre-remind = Предварительное напоминание
settings-pre-remind-minutes = минут до срока
settings-repeat-every = Повторять проигнорированное уведомление каждые
settings-repeat-max = раз, не больше
settings-minutes = мин
settings-hotkey = Глобальная горячая клавиша «новая задача»
settings-hotkey-unavailable = Глобальные горячие клавиши недоступны в этом сеансе (Wayland). Назначьте сочетание на команду «tasker --add» в настройках рабочего стола.
settings-hotkey-invalid = Неизвестное сочетание. Пример: ctrl+alt+KeyN
settings-close-exits = Закрытие окна завершает приложение
settings-data = Данные
settings-export = Экспорт в JSON
settings-import = Импорт из JSON
settings-import-path = Путь к файлу экспорта Tasker (JSON)
settings-import-confirm = Импорт заменит ВСЕ текущие задачи. Перед этим будет сделан бэкап.
settings-backup-now = Сделать бэкап сейчас
settings-open-folder = Открыть папку с данными
settings-exported = Экспортировано в { $path }
settings-imported = { $n ->
    [one] Импортирована { $n } задача.
    [few] Импортировано { $n } задачи.
   *[many] Импортировано { $n } задач.
}
settings-backed-up = Бэкап записан в { $path }
settings-error = Ошибка: { $msg }

## Database problems
db-broken-title = Не удаётся открыть базу задач
db-broken-text = Возможно, файл повреждён: { $msg }
db-restore = Восстановить последний бэкап ({ $file })
db-start-empty = Начать с пустой базы (повреждённый файл останется рядом)
db-no-backup = Бэкапов не найдено.

## History
event-created = создана
event-edited = изменена
event-status = статус
event-due = срок
event-priority = приоритет
event-occurrence_done = вхождение выполнено, следующее

## Settings (2)
settings-week-monday = Понедельник
settings-week-sunday = Воскресенье
settings-no-tray = Системного трея нет: после закрытия окна Tasker продолжает работать в фоне; чтобы показать окно, запустите Tasker ещё раз.

## Text field menu
edit-cut = Вырезать
edit-copy = Копировать
edit-paste = Вставить
edit-select-all = Выделить всё

## Startup errors
error-no-opengl = Tasker не может открыть окно: драйвер видеокарты не поддерживает OpenGL 2.0 или новее. Обновите драйвер видеокарты; в виртуальной машине или по удалённому рабочему столу включите 3D-ускорение. Подробности: { $msg }
error-window = Tasker не может открыть окно. Подробности: { $msg }

## Quick-add keywords (comma-separated, lower case; "-" = none)
kw-today = сегодня
kw-tomorrow = завтра
kw-in = через
kw-after = -
kw-minutes = м, мин, минута, минуту, минуты, минут
kw-hours = ч, час, часа, часов
kw-days = д, день, дня, дней
