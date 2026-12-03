# Tasker — српски (ћирилица). GENERATED from sr-Latn.ftl by tools/gen_sr_cyrl.py, do not edit.
app-title = Tasker

## Views
view-today = Данас
view-upcoming = Предстојеће
view-background = Позадина
view-onhold = Одложено / пауза / чекање
view-done = Завршено
view-settings = Подешавања
view-empty = Овде нема ничега.

## Quick add and search
quick-add-hint = Нови задатак… (!1 висок приоритет, @сутра 18:30 рок)
quick-add-error-title = Прво упишите назив, па онда !приоритет и @датум.
quick-add-error-date = Датум није препознат: { $expr }
search-hint = Претрага по називу и опису

## Statuses
status-todo = За урадити
status-in_progress = У току
status-waiting = Чекање
status-paused = Паузирано
status-postponed = Одложено
status-done = Урађено
status-cancelled = Отказано

## Priorities
priority-high = Висок
priority-medium = Средњи
priority-low = Низак
priority-none = Без приоритета

## Task fields
field-title = Назив
field-description = Опис
field-status = Статус
field-priority = Приоритет
field-due = Рок
field-due-hint = нпр. сутра 18:30, 31.12 10:00, за 2h
field-repeat = Понављање
field-return = Врати у „За урадити”
field-created = Направљен
field-updated = Измењен
field-completed = Завршен
field-history = Историја
due-none = Без рока
due-clear = Уклони рок
due-invalid = Датум није препознат.
due-today = Данас { $time }
due-tomorrow = Сутра { $time }
due-overdue = Рок је прошао

## Repeat rules
repeat-none = Без понављања
repeat-daily = Сваког дана
repeat-weekdays = Радним данима
repeat-weekly = Недељно
repeat-monthly = Месечно (исти дан)
repeat-monthly-last = Месечно (последњи дан)
repeat-yearly = Годишње
repeat-interval = Сваких
repeat-unit = { $unit ->
    [day] { $n ->
        [one] дан
        [few] дана
       *[other] дана
    }
    [week] { $n ->
        [one] недељу
        [few] недеље
       *[other] недеља
    }
    [month] { $n ->
        [one] месец
        [few] месеца
       *[other] месеци
    }
   *[year] { $n ->
        [one] годину
        [few] године
       *[other] година
    }
}
repeat-needs-due = Прво поставите рок: задатку који се понавља он је потребан.
repeat-apply = Примени понављање

## Week days (Monday first)
wd-mo = По
wd-tu = Ут
wd-we = Ср
wd-th = Че
wd-fr = Пе
wd-sa = Су
wd-su = Не

## Actions
action-save = Сачувај
action-cancel = Откажи
action-delete = Обриши
action-delete-confirm = Обрисати задатак заједно са историјом?
action-done = Урађено
action-snooze-15 = +15 min
action-snooze-60 = +1 сат
action-snooze-tomorrow = Сутра
action-open = Отвори
action-dismiss = Сакриј
action-set-status = Статус
action-set-priority = Приоритет
action-close = Затвори

## Notifications
notify-due = Рок је сада
notify-pre = Рок за { $min } min
notify-repeat = Још није урађено (подсетник { $n })
notify-returned = Поново „За урадити”
notify-summary-title = { $n ->
    [one] { $n } задатку је прошао рок док Tasker није радио
    [few] { $n } задатка су прошла рок док Tasker није радио
   *[other] { $n } задатака је прошло рок док Tasker није радио
}
reminder-counter = { $i } од { $n }

## Overdue counter (title bar and tray)
overdue-count = { $n ->
    [one] { $n } касни
    [few] { $n } касне
   *[other] { $n } касни
}

## Tray
tray-show = Прикажи Tasker
tray-add = Нови задатак
tray-quit = Излаз

## Settings
settings-language = Језик
settings-language-system = Језик система
settings-serbian-script = Српско писмо
settings-script-latin = Латиница
settings-script-cyrillic = Ћирилица
settings-first-day = Први дан недеље
settings-autostart = Покрени са системом (умањено)
settings-autostart-windows = Покретање може да искључи и Windows: Подешавања → Апликације → Покретање.
settings-autostart-open = Отвори
settings-autostart-blocked = Покретање са системом је искључено у подешавањима Windows-а. Укључите „Tasks schedule” у Подешавања → Апликације → Покретање.
settings-pre-remind = Ранији подсетник
settings-pre-remind-minutes = минута пре рока
settings-repeat-every = Понови игнорисано обавештење сваких
settings-repeat-max = пута највише
settings-minutes = min
settings-hotkey = Глобална пречица за нови задатак
settings-hotkey-unavailable = Глобалне пречице нису доступне у овој сесији (Wayland). Доделите пречицу команди „tasker --add” у подешавањима радног окружења.
settings-hotkey-invalid = Непозната комбинација. Пример: ctrl+alt+KeyN
settings-close-exits = Затварање прозора гаси апликацију
settings-data = Подаци
settings-export = Извоз у JSON
settings-import = Увоз из JSON-а
settings-import-path = Путања до Tasker JSON извоза
settings-import-confirm = Увоз замењује СВЕ тренутне задатке. Пре тога се прави резервна копија.
settings-backup-now = Направи резервну копију
settings-open-folder = Отвори фолдер са подацима
settings-exported = Извезено у { $path }
settings-imported = { $n ->
    [one] Увезен је { $n } задатак.
    [few] Увезена су { $n } задатка.
   *[other] Увезено је { $n } задатака.
}
settings-backed-up = Резервна копија: { $path }
settings-error = Грешка: { $msg }

## Database problems
db-broken-title = База задатака не може да се отвори
db-broken-text = Датотека је можда оштећена: { $msg }
db-restore = Врати последњу резервну копију ({ $file })
db-start-empty = Почни са празном базом (оштећена датотека остаје поред)
db-no-backup = Нема резервних копија.

## History
event-created = направљен
event-edited = измењен
event-status = статус
event-due = рок
event-priority = приоритет
event-occurrence_done = понављање урађено, следеће

## Settings (2)
settings-week-monday = Понедељак
settings-week-sunday = Недеља
settings-no-tray = Системска трака није доступна: после затварања прозора Tasker ради у позадини; покрените Tasker поново да бисте видели прозор.

## Text field menu
edit-cut = Исеци
edit-copy = Копирај
edit-paste = Налепи
edit-select-all = Изабери све

## Startup errors
error-no-opengl = Tasker не може да отвори прозор: драјвер графичке картице не подржава OpenGL 2.0 или новији. Ажурирајте драјвер; у виртуелној машини или преко удаљене радне површине укључите 3D убрзање. Детаљи: { $msg }
error-window = Tasker не може да отвори прозор. Детаљи: { $msg }

## Quick-add keywords (comma-separated, lower case; "-" = none)
kw-today = данас, danas
kw-tomorrow = сутра, sutra
kw-in = за, za
kw-after = -
kw-minutes = m, min, минут, минута, минуте, minut, minuta, minute
kw-hours = h, ч, сат, сата, сати, č, sat, sata, sati
kw-days = d, дан, дана, dan, dana
