# Tasker — srpski (latinica). Ćirilica (sr-Cyrl.ftl) se generiše iz ove datoteke: tools/gen_sr_cyrl.py
app-title = Tasker

## Views
view-today = Danas
view-upcoming = Predstojeće
view-background = Pozadina
view-onhold = Odloženo / pauza / čekanje
view-done = Završeno
view-settings = Podešavanja
view-empty = Ovde nema ničega.

## Quick add and search
quick-add-hint = Novi zadatak… (!1 visok prioritet, @sutra 18:30 rok)
quick-add-error-title = Prvo upišite naziv, pa onda !prioritet i @datum.
quick-add-error-date = Datum nije prepoznat: { $expr }
search-hint = Pretraga po nazivu i opisu

## Statuses
status-todo = Za uraditi
status-in_progress = U toku
status-waiting = Čekanje
status-paused = Pauzirano
status-postponed = Odloženo
status-done = Urađeno
status-cancelled = Otkazano

## Priorities
priority-high = Visok
priority-medium = Srednji
priority-low = Nizak
priority-none = Bez prioriteta

## Task fields
field-title = Naziv
field-description = Opis
field-status = Status
field-priority = Prioritet
field-due = Rok
field-due-hint = npr. sutra 18:30, 31.12 10:00, za 2h
field-repeat = Ponavljanje
field-return = Vrati u „Za uraditi”
field-created = Napravljen
field-updated = Izmenjen
field-completed = Završen
field-history = Istorija
due-none = Bez roka
due-clear = Ukloni rok
due-invalid = Datum nije prepoznat.
due-today = Danas { $time }
due-tomorrow = Sutra { $time }
due-overdue = Rok je prošao

## Repeat rules
repeat-none = Bez ponavljanja
repeat-daily = Svakog dana
repeat-weekdays = Radnim danima
repeat-weekly = Nedeljno
repeat-monthly = Mesečno (isti dan)
repeat-monthly-last = Mesečno (poslednji dan)
repeat-yearly = Godišnje
repeat-interval = Svakih
repeat-unit = { $unit ->
    [day] { $n ->
        [one] dan
        [few] dana
       *[other] dana
    }
    [week] { $n ->
        [one] nedelju
        [few] nedelje
       *[other] nedelja
    }
    [month] { $n ->
        [one] mesec
        [few] meseca
       *[other] meseci
    }
   *[year] { $n ->
        [one] godinu
        [few] godine
       *[other] godina
    }
}
repeat-needs-due = Prvo postavite rok: zadatku koji se ponavlja on je potreban.
repeat-apply = Primeni ponavljanje

## Week days (Monday first)
wd-mo = Po
wd-tu = Ut
wd-we = Sr
wd-th = Če
wd-fr = Pe
wd-sa = Su
wd-su = Ne

## Actions
action-save = Sačuvaj
action-cancel = Otkaži
action-delete = Obriši
action-delete-confirm = Obrisati zadatak zajedno sa istorijom?
action-done = Urađeno
action-snooze-15 = +15 min
action-snooze-60 = +1 sat
action-snooze-tomorrow = Sutra
action-open = Otvori
action-dismiss = Sakrij
action-set-status = Status
action-set-priority = Prioritet
action-close = Zatvori

## Notifications
notify-due = Rok je sada
notify-pre = Rok za { $min } min
notify-repeat = Još nije urađeno (podsetnik { $n })
notify-returned = Ponovo „Za uraditi”
notify-summary-title = { $n ->
    [one] { $n } zadatku je prošao rok dok Tasker nije radio
    [few] { $n } zadatka su prošla rok dok Tasker nije radio
   *[other] { $n } zadataka je prošlo rok dok Tasker nije radio
}
reminder-counter = { $i } od { $n }

## Overdue counter (title bar and tray)
overdue-count = { $n ->
    [one] { $n } kasni
    [few] { $n } kasne
   *[other] { $n } kasni
}

## Tray
tray-show = Prikaži Tasker
tray-add = Novi zadatak
tray-quit = Izlaz

## Settings
settings-language = Jezik
settings-language-system = Jezik sistema
settings-serbian-script = Srpsko pismo
settings-script-latin = Latinica
settings-script-cyrillic = Ćirilica
settings-first-day = Prvi dan nedelje
settings-autostart = Pokreni sa sistemom (umanjeno)
settings-autostart-windows = Pokretanje može da isključi i Windows: Podešavanja → Aplikacije → Pokretanje.
settings-autostart-open = Otvori
settings-autostart-blocked = Pokretanje sa sistemom je isključeno u podešavanjima Windows-a. Uključite „Tasks schedule” u Podešavanja → Aplikacije → Pokretanje.
settings-pre-remind = Raniji podsetnik
settings-pre-remind-minutes = minuta pre roka
settings-repeat-every = Ponovi ignorisano obaveštenje svakih
settings-repeat-max = puta najviše
settings-minutes = min
settings-hotkey = Globalna prečica za novi zadatak
settings-hotkey-unavailable = Globalne prečice nisu dostupne u ovoj sesiji (Wayland). Dodelite prečicu komandi „tasker --add” u podešavanjima radnog okruženja.
settings-hotkey-invalid = Nepoznata kombinacija. Primer: ctrl+alt+KeyN
settings-close-exits = Zatvaranje prozora gasi aplikaciju
settings-data = Podaci
settings-export = Izvoz u JSON
settings-import = Uvoz iz JSON-a
settings-import-path = Putanja do Tasker JSON izvoza
settings-import-confirm = Uvoz zamenjuje SVE trenutne zadatke. Pre toga se pravi rezervna kopija.
settings-backup-now = Napravi rezervnu kopiju
settings-open-folder = Otvori folder sa podacima
settings-exported = Izvezeno u { $path }
settings-imported = { $n ->
    [one] Uvezen je { $n } zadatak.
    [few] Uvezena su { $n } zadatka.
   *[other] Uvezeno je { $n } zadataka.
}
settings-backed-up = Rezervna kopija: { $path }
settings-error = Greška: { $msg }

## Database problems
db-broken-title = Baza zadataka ne može da se otvori
db-broken-text = Datoteka je možda oštećena: { $msg }
db-restore = Vrati poslednju rezervnu kopiju ({ $file })
db-start-empty = Počni sa praznom bazom (oštećena datoteka ostaje pored)
db-no-backup = Nema rezervnih kopija.

## History
event-created = napravljen
event-edited = izmenjen
event-status = status
event-due = rok
event-priority = prioritet
event-occurrence_done = ponavljanje urađeno, sledeće

## Settings (2)
settings-week-monday = Ponedeljak
settings-week-sunday = Nedelja
settings-no-tray = Sistemska traka nije dostupna: posle zatvaranja prozora Tasker radi u pozadini; pokrenite Tasker ponovo da biste videli prozor.

## Text field menu
edit-cut = Iseci
edit-copy = Kopiraj
edit-paste = Nalepi
edit-select-all = Izaberi sve

## Startup errors
error-no-opengl = Tasker ne može da otvori prozor: drajver grafičke kartice ne podržava OpenGL 2.0 ili noviji. Ažurirajte drajver; u virtuelnoj mašini ili preko udaljene radne površine uključite 3D ubrzanje. Detalji: { $msg }
error-window = Tasker ne može da otvori prozor. Detalji: { $msg }

## Quick-add keywords (comma-separated, lower case; "-" = none)
kw-today = danas
kw-tomorrow = sutra
kw-in = za
kw-after = -
kw-minutes = m, min, minut, minuta, minute
kw-hours = h, č, sat, sata, sati
kw-days = d, dan, dana
