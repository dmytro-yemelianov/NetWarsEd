# Interactive single-player session checks

The GUI samples operating-system events in `spatial_gui.rs` and passes them to
three shared components: `postgame_controls` dispatches title-menu, selector
and initials events; `mission_flow` handles restart, intro, victory and death
acknowledgement; `spatial_controls` converts frame-level keys and mouse buttons
to flight and weapon input. Audio-device operations and score-file persistence
remain in the GUI. These components can be driven without creating a window.

`check_classic_menu.py` executes the original DOS menu routine at `582a` and
the GUI's shared dispatcher on 2,512 stateful events: 52,752 output fields
match. Its original cursor and key values are supplied directly and drawing,
the mouse driver, audio playback and full DOS startup are excluded. The Rust
test also verifies that menu changes reach scene graphics, steering and mute
state. A separate test uses mouse clicks to select settings and a starting
level, and keyboard input to start another level and enter high-score initials.

`check_mission_timed_trace.py` starts the Rust scene through the same GUI menu
dispatcher, acknowledges the intro, supplies the recorded flight using the GUI
control-frame translation and LMB/RMB edges, and uses the GUI transition code
for the next stage. It compares 210,224 state fields over 712 updates with the
original DOS new-game entry, mission loop and interstage; the selected level is
supplied to the DOS harness. The input schedule and interrupt phase are
synthetic, and the native run suppresses the original input driver, video and
audio services. The comparison starts after the DOS menu, so it does not prove
the complete original startup or one continuous native menu-to-mission run.

`check_mission_timed_loss.py` follows the shared GUI route through an idle
first-stage defeat. It matches 601,444 fields against the original over 2,291
updates, including lethal damage at tick 2,226, the prompt at 2,290 and Enter
acknowledgement at 2,291. The native input adapter supplies the raw Enter key;
the GUI still suppresses missile requests while the player is dead. This run
uses synthetic frame timings and shares the input, startup and hardware limits
above.

The `mission_flow` integration tests start from the shared title and selector,
compare sampled victory and loss states with retained DOS observations,
advance through the next-stage intro and acknowledge defeat. They also check
that a held LMB used to dismiss the intro cannot become an accidental shot.
The `spatial_controls` tests cover short LMB/RMB clicks between simulation
updates, vertical keyboard flight and normal/reversed mouse steering.

These are controlled event and rendering checks, not a test of actual keyboard
or mouse delivery by the operating system, a human playthrough, audible sound,
wall-clock pacing, or physical VGA output. The existing GPU smoke test checks
rendered scenes and audio-buffer setup but does not inject OS input.
