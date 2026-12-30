# Privacy page: text for Google Analytics (NOT in use yet)

Put this into `site/privacy.html` in the same step that turns Google Analytics on (realdoy.github.io PR 9, `statsId` in seek-nav.js). Not before: the page must not
claim something that isn't running. If Google Analytics is dropped, delete this file.

First check in the Analytics account how long Google keeps the data (Admin, Data retention) and put it where `[RETENTION]` stands.

## English

1. "In short": replace "Our websites count visits without recording who you are." with
   "Our websites count visits without recording who you are. Only if you agree, Google Analytics counts them too."
2. After the section "Visit counts", add:

```html
  <h2>Google Analytics, only if you agree</h2>
  <p>On most pages of seek.lu we ask whether <b>Google Analytics</b> may count your visit. Nothing is sent to it and none of its cookies are set unless you accept (consent, Art. 6(1)(a) GDPR). If you refuse, the site works just the same. It shows us which pages people visit.</p>
  <p>If you accept, Google Ireland Limited receives the pages you view, clicks and scrolling, the site you came from, your device and browser, your approximate location and a random visitor number. Your IP address reaches Google with every request. Google can also process this data in the USA. Ad features are off. Google keeps the data for [RETENTION] (<a href="https://policies.google.com/privacy">Google's privacy policy</a>).</p>
  <p>You can change your mind at any time under "Cookies" in the menu. If you refuse there, the counting stops and the Analytics cookies are deleted. That doesn't affect what was counted before.</p>
```
3. "What we store on your device": replace the first paragraph with
   "Nothing here is used for ads. Apart from the Google Analytics cookies, it is all needed for something you asked for, so we don't ask for consent first." and add to the list:

```html
    <li><b>Google Analytics cookies</b> (<code>_ga</code> and <code>_ga_</code> with a number), only if you agree, for up to 12 months.</li>
    <li><b>Your answer</b> to the question about Google Analytics (<code>seek-stats</code>). We ask again after 12 months.</li>
```

## German

1. „Kurz gesagt“: replace "Unsere Websites zählen Besuche, ohne festzuhalten, wer du bist." with
   "Unsere Websites zählen Besuche, ohne festzuhalten, wer du bist. Nur wenn du zustimmst, zählt auch Google Analytics mit."
2. After the section „Besuche zählen“, add:

```html
  <h2>Google Analytics, nur wenn du zustimmst</h2>
  <p>Auf den meisten Seiten von seek.lu fragen wir, ob <b>Google Analytics</b> deinen Besuch zählen darf. Ohne deine Zustimmung wird nichts dorthin gesendet und keines seiner Cookies gesetzt (Einwilligung, Art. 6 Abs. 1 lit. a DSGVO). Wenn du ablehnst, funktioniert die Website genauso. So sehen wir, welche Seiten besucht werden.</p>
  <p>Wenn du zustimmst, bekommt Google Ireland Limited die Seiten, die du ansiehst, Klicks und Scrollen, die Website, von der du kommst, dein Gerät und deinen Browser, deinen ungefähren Standort und eine zufällige Besuchernummer. Deine IP-Adresse erreicht Google bei jeder Anfrage. Google kann diese Daten auch in den USA verarbeiten. Werbefunktionen sind aus. Google behält die Daten [RETENTION] (<a href="https://policies.google.com/privacy">Datenschutzerklärung von Google</a>).</p>
  <p>Du kannst deine Wahl jederzeit im Menü unter „Cookies“ ändern. Wenn du dort ablehnst, hört das Zählen auf und die Cookies von Analytics werden gelöscht. Was vorher gezählt wurde, bleibt davon unberührt.</p>
```
3. „Was wir auf deinem Gerät speichern“: replace the first paragraph with
   "Nichts davon dient Werbung. Bis auf die Cookies von Google Analytics ist alles für etwas nötig, das du selbst aufgerufen hast. Deshalb fragen wir dafür nicht vorher um Erlaubnis." and add to the list:

```html
    <li><b>Cookies von Google Analytics</b> (<code>_ga</code> und <code>_ga_</code> mit einer Nummer), nur wenn du zustimmst, bis zu 12 Monate.</li>
    <li><b>Deine Antwort</b> auf die Frage zu Google Analytics (<code>seek-stats</code>). Nach 12 Monaten fragen wir wieder.</li>
```

Also change the date at the top of the page in both languages.
