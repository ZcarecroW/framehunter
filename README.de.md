<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt=""></p>
<h1 align="center">FrameHunter</h1>
<p align="center">Borderlands 4 optimieren und modden - jede Änderung erklärt, messbar und umkehrbar.</p>
<p align="center"><a href="README.md">English</a></p>

> [!WARNING]
> **Noch gibt es nichts zum Herunterladen.** Die erste Alpha erscheint nach den Tests im laufenden Spiel. Baust du FrameHunter vorher selbst, rechne mit
> Fehlern und kopiere zuerst deine Spielstände (`Dokumente\My Games\Borderlands 4\Saved`).

## Was es kann

- **Optimierungen mit Autopilot.** Sag, was dir wichtig ist: ruhiges Spielen, viele Bilder, Aussehen oder ein schwacher PC. FrameHunter sieht sich deinen PC an
  und schlägt vor, was passt. Du siehst jeden einzelnen Wert, bevor er geschrieben wird. Jede Optimierung hat ihren eigenen Schalter, mit Gewinn, sichtbarer
  Wirkung und Beleg.
- **Ruckler-Jäger.** Nimmt dein Spiel von außen auf und zeigt, wo es gehakt hat und woran es wahrscheinlich lag: ein Shader wurde gebaut, der Grafikspeicher war
  voll, ein anderes Programm war aktiv. Zwei Aufnahmen lassen sich vergleichen, und nur echte Unterschiede zählen.
- **Mod-Manager.** Fügt Pak-Mods und Mods für das Python-SDK hinzu, installiert das SDK aus der offiziellen Quelle, findet Mods in der offenen Datenbank, warnt
  vor Konflikten und vor Code, der mehr tut als erwartet. „Aus“ heißt: Die Datei ist wirklich aus dem Spielordner verschwunden.
- **Pflege.** Prüft deinen PC, erklärt Abstürze in einfachen Worten, sichert Spielstände, entfernt wirkungslose Zeilen aus Tweak-Paketen und schafft Platz: Alte
  Kopien aus Updates und Stimmen in anderen Sprachen belegen bis zu 127 der 189 GB des Spiels.
- **Mythen.** Beliebte Tipps, die in diesem Spiel nichts bringen, mit Beleg.
- **Spielen-Knopf.** Sichert die Spielstände, überspringt die Logos und startet das Spiel. Ob andere Programme geschlossen werden oder aufgenommen wird,
  entscheidest du.

## Was es verspricht

- Nichts ändert sich, bevor du es gesehen und bestätigt hast. Alles lässt sich zurücknehmen, einzeln oder auf einmal, und FrameHunter vergleicht deine Dateien mit
  dem Zustand davor. Einzige Ausnahme ist freigegebener Speicherplatz: Diese Daten holt Steam oder Epic zurück, und das sagt FrameHunter dir vorher.
- Es greift nicht in das laufende Spiel ein und liest nie dessen Speicher.
- Einstellungen außerhalb von Borderlands 4 sind aus, stehen in einem eigenen Bereich und werden nie vorgeschlagen.
- Kein Konto, keine Datensammlung. FrameHunter spricht nur mit GitHub: für Updates, die Liste der Optimierungen, das SDK und Mods, die du haben willst.

## Installieren

Du brauchst Windows 10 oder 11 (64 Bit) und Borderlands 4 von Steam oder Epic.

1. Lade die neueste `FrameHunter_…_x64-setup.exe` unter [Releases](https://github.com/ZcarecroW/framehunter/releases) herunter.
2. Windows meldet vielleicht, es habe deinen PC geschützt, weil das Programm nicht mit einem gekauften Zertifikat signiert ist. Klick auf „Weitere
   Informationen“ und dann auf „Trotzdem ausführen“. Wer sichergehen will, woher die Datei stammt: GitHub baut sie aus dem Quelltext, der hier liegt,
   und `gh attestation verify <Datei> -R ZcarecroW/framehunter` beweist es.
3. Starte Borderlands 4 einmal, bevor du FrameHunter benutzt: Das Spiel schreibt seine Einstellungsdatei beim ersten Start.

FrameHunter sucht von selbst nach Updates, anfangs täglich. In den Einstellungen kannst du das ändern oder abschalten und jederzeit selbst nachsehen.

**Wieder loswerden:** „Verlauf“, „Alles zurücknehmen“, Mods ausschalten, dann FrameHunter wie jedes andere Programm deinstallieren.

## Für Modder und Entwickler

Alles, was wir über das Spiel herausgefunden haben, steht in den [Skills](README.md#knowledge-for-modders) auf Englisch, ebenso die
[Bauanleitung](README.md#build).

## Rechtliches

MIT-Lizenz. FrameHunter ist ein inoffizielles Fanprojekt. Borderlands ist eine Marke von Gearbox und 2K, die dieses Programm weder gemacht noch freigegeben haben.
Hier liegen keine Dateien des Spiels. Icons: [Nucleo](https://nucleoapp.com), © Nucleo, nicht Teil der MIT-Lizenz.
