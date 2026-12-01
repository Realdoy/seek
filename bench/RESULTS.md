# Browser comparison / Browser-Vergleich

Measured 2026-12-01 on 12th Gen Intel(R) Core(TM) i7-12700, 32 GB RAM, Microsoft Windows 11 Home build 26300. Medians of 3 run(s). Lower is better everywhere.
Gemessen am 2026-12-01 auf 12th Gen Intel(R) Core(TM) i7-12700, 32 GB RAM, Microsoft Windows 11 Home build 26300. Median aus 3 Durchgängen. Überall gilt: weniger ist besser.

## English

| Browser | RAM, 1 blank tab | RAM, 5 tabs | RAM, 10 tabs | RAM, 10 tabs after 6 min | CPU idle, 10 tabs | Start-up | Disk |
|---|---|---|---|---|---|---|---|
| Seek 1.0.0 | 200.1 MB | 1079.2 MB | 1849 MB | 1720.9 MB | 0.22 % | 768 ms | 8.8 MB |
| Chrome 158.0.8127.37 | 306.4 MB | 1656.6 MB | 2452.4 MB | 2241.5 MB | 2.6 % | 309 ms | 524.8 MB |
| Brave 158.1.100.59 | 259.5 MB | 1517.5 MB | 2188.6 MB | 1943.8 MB | 2.51 % | 711 ms | 1099.8 MB |
| Firefox 137.0.1.0 | 910.3 MB | 2269.5 MB | 3166 MB | 3049.1 MB | 3.98 % | 2322 ms | 302.9 MB |

How: every browser starts with a fresh, empty profile and no extensions; memory is the private memory of that browser's own processes; the same 10 sites open in the same order. CPU is the share of all 20 logical cores used while idle. Start-up is launch to first window.

Caveats: Seek and Brave block ads by default, Chrome and Firefox don't, which lowers memory on ad-heavy sites. Seek's disk size doesn't include the Microsoft Edge WebView2 Runtime that Windows already has (1151.2 MB). Each browser's own memory saver was left at its default; Seek puts hidden tabs to sleep after a few minutes. The PC was in normal use; a third-party idle-mining helper (RBXIDLE) kept 3-4 of 20 cores busy in the background for every browser. Firefox is the Microsoft Store version, and a brand-new Firefox profile does extra first-start work. 

## Deutsch

| Browser | RAM, 1 leerer Tab | RAM, 5 Tabs | RAM, 10 Tabs | RAM, 10 Tabs nach 6 Min. | CPU im Leerlauf, 10 Tabs | Start | Speicherplatz |
|---|---|---|---|---|---|---|---|
| Seek 1.0.0 | 200.1 MB | 1079.2 MB | 1849 MB | 1720.9 MB | 0.22 % | 768 ms | 8.8 MB |
| Chrome 158.0.8127.37 | 306.4 MB | 1656.6 MB | 2452.4 MB | 2241.5 MB | 2.6 % | 309 ms | 524.8 MB |
| Brave 158.1.100.59 | 259.5 MB | 1517.5 MB | 2188.6 MB | 1943.8 MB | 2.51 % | 711 ms | 1099.8 MB |
| Firefox 137.0.1.0 | 910.3 MB | 2269.5 MB | 3166 MB | 3049.1 MB | 3.98 % | 2322 ms | 302.9 MB |

So gemessen: Jeder Browser startet mit einem frischen, leeren Profil ohne Erweiterungen; gemessen wird der private Arbeitsspeicher seiner eigenen Prozesse; dieselben 10 Seiten in derselben Reihenfolge. CPU ist der Anteil aller 20 logischen Kerne im Leerlauf. Start = vom Aufruf bis zum ersten Fenster.

Hinweise: Seek und Brave blockieren Werbung von Haus aus, Chrome und Firefox nicht – das senkt den Speicherbedarf auf werbelastigen Seiten. Seeks Speicherplatz enthält nicht die Microsoft-Edge-WebView2-Runtime, die Windows schon mitbringt. Die Speichersparfunktionen der Browser blieben auf Standard; Seek schickt versteckte Tabs nach ein paar Minuten schlafen. Der PC wurde nebenbei normal benutzt; ein fremdes Idle-Mining-Programm (RBXIDLE) hielt im Hintergrund bei jedem Browser 3–4 von 20 Kernen beschäftigt. Firefox ist die Microsoft-Store-Version, und ein frisches Firefox-Profil macht beim ersten Start Zusatzarbeit.

Raw numbers: [results.json](results.json). Script: [compare.ps1](compare.ps1).