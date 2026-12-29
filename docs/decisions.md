# FrameHunter - decisions

Interview with the project owner, 2026-12-29, after the research of 2026-12-28. A decision that changes is changed here first.

| Topic | Decision |
|---|---|
| Purpose | One app for everything about **optimizing and modding Borderlands 4**: it takes the work off the player, explains every change, measures it, and removes it without a trace |
| Name | FrameHunter, "for Borderlands 4". Not "BL4 Optimizer": a tool with that name exists on Nexus Mods |
| Core | Autopilot on the start page plus a catalogue in which every change has its own switch |
| First priority | Stutters and hitches |
| Reach | Game settings and config files, Windows settings, NVIDIA driver profile for this game, game folder clean-up. Third-party add-ons (OptiScaler, SCSKiller) only as explained links, never bundled or installed |
| Outside the game | Everything outside Borderlands 4 (Windows settings, NVIDIA profile, power plan or refresh rate while playing) is **off by default**, stands in its own section and is never part of the autopilot's plan: it is not the focus (2026-12-29) |
| While playing | Play button that prepares the PC, starts the game and restores everything; a tray watcher as an option |
| Measuring | "Stutter hunter": records from outside with PresentMon, names the cause of each hitch, plus a guided before/after test |
| Staying current | Signed list of optimizations from this repository, loaded automatically; after a game patch every switch is checked against the new version |
| App updates | "Check for updates" in the menu at any time, plus automatic checks at an interval the user sets: every start, daily, weekly, monthly or never (2026-12-29). The optimization list follows the same setting |
| First release | An **alpha**, published on GitHub as a pre-release, **not before the live tests are done** (2026-12-29); until then `0.1.0-alpha.1` stays a draft. The note at the very top, now "none of it has been tested yet", then says what was tested and what was not |
| Disk space | Old copies of patched data and voices in other languages can be emptied, after a question that says how the data comes back. Nobody can know which voices the player listens to, so none is ticked (2026-12-29) |
| Myths | Own page with the proof why popular tips do nothing or are risky; they cannot be switched on; leftovers of other tools can be cleaned up |
| Explanations | One plain sentence first, everything else to unfold: what you notice, gain, risk, proof with sources, exact lines |
| Pictures | None |
| Goals of the autopilot | Smooth (default), Maximum FPS, Looks first, Weak PC / handheld |
| Look | Calm fabula look with a loot accent: ink outlines on illustrations, rarity colours for the strength of an optimization, a little humour in empty screens. Accent Vault orange `#F28C13` |
| Mods | **Full mod manager**: install, switch on and off, update |
| Extras | PC health check, crash helper, save game backups, share my setup |
| Systems | Windows only |
| Licence | MIT. No code from GPL projects; their documentation is a source of facts, credited |
| Repository | `ZcarecroW/framehunter`, public from the first commit |
| Languages | English and German |
| Live tests | Only after the owner's go. The Python SDK may be installed permanently for reading values back; a new test character and one of the owner's own are used, with a save backup before |

## Rules that follow

1. **No nasty surprises.** Every write is planned, shown, recorded and reversible. Nothing is written while the game runs.
2. **Honest marks.** Each optimization shows how sure we are: measured here, official, read from the game's files, community, unproven. Without a live test
   an effect is never presented as certain.
3. **The running game is off limits.** No injection, no reading of its memory, no driver, no service.
4. **Security before comfort.** Windows protection is never weakened (no antivirus exclusions, no Control Flow Guard or Memory Integrity off, no "run as
   administrator" for the game). Administrator rights only for single named steps.
5. **A remote list can never do more than the app allows.** The signed catalogue holds data only; what a change may touch is fixed in the program.
6. **Foreign files stay foreign.** The app only deletes what it installed itself, checked by hash. Files of Vortex or Mod Organizer are shown, not touched.
7. **Quiet.** The app talks to GitHub and, when the user opens the mod browser, to the mod database. No telemetry, no accounts.
