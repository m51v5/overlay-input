# Usage guide

- [First run](#first-run)
- [The app window](#the-app-window)
- [The tray icon](#the-tray-icon)
- [Using it with OBS](#using-it-with-obs)
- [Profile files](#profile-files)
- [Widgets](#widgets)
- [Limits](#limits)

---

## First run

Put `overlay_input.exe` in its own folder and run it. The app window opens by itself the first time, and these are created next to the exe:

| Created | What it's for |
|---|---|
| `profiles/` | Your overlay layouts, starting with `default` (movement ring above keyboard and mouse) and `gamepad` |
| `settings.toml` | The show/hide hotkey and the start option |
| `state.toml` | What the app remembers: last profile, where the overlay shows, window size and background |
| `logs/` | One file per day (`overlay_input-YYYY-MM-DD.log`), the last 30 days kept. Only warnings and errors are logged; each line has the local time and its UTC offset, e.g. `2026-10-14 21:44:28.820 +03:00` |

The exe is all you need; the zip's `LICENSE` and `THIRD_PARTY_LICENSES.txt` are there for reference. Every start puts back whatever is missing: `settings.toml`, `state.toml` and `profiles/default.toml`. Example profiles you delete stay deleted, and nothing that exists is ever overwritten.

**Later starts:** Overlay Input starts in the tray and shows the last profile you used, else `default.toml`. To open the window at every start, turn on **Open this window at start** on the Settings page. To open it once from the command line, use `overlay_input.exe --window`.

**One copy at a time:** starting it again opens the running copy's window.

**If `default.toml` has a mistake** when it's needed at start, a warning shows the error and asks what to do:

- **Yes** saves your file as `default.toml.bak` (or `.bak-2`, ...) and replaces it with the original default.
- **No** closes Overlay Input so you can fix the file.

---

## The app window

Double-click the tray icon to open it, or use the icon's **Open** item. Closing the window leaves the overlay running.

Tabs across the top switch pages: **Home**, **Profiles**, **Settings**, **About**. The chip on the right shows where the overlay shows, its profile and the hotkey; click it to switch where the overlay shows.

### Home

![Home page](images/home.png)

- **The profile on the overlay,** drawn big. **Edit** opens it in the editor, **Switch** opens all profiles.
- **Where the overlay shows:**

  | Choice | What it does |
  |---|---|
  | On screen | The overlay on your screen, over everything (default) |
  | In a window | The overlay in a normal window instead, for OBS (see [Using it with OBS](#using-it-with-obs)); its background color is set here too |
  | Hidden | Nothing shows, and *all input capture stops* |

- **Recent profiles:** the six you used last, pins first. Click one to show it on the overlay, or ★ to pin it.
- **Quit Overlay Input,** which asks first if you have unsaved changes.

### Profiles

![All profiles](images/gallery.png)

The Profiles tab opens on **all profiles**, as cards with a preview of each:

- **Search** by name, and sort by **Recent** (last used, then last edited) or **A–Z**. Pinned profiles come first.
- **★** pins a profile, so it stays at the top here, in the switcher and in the tray menu.
- **Rest the pointer** on a card and its preview plays some sample input.
- A profile that can't be read shows **⚠** and the reason. It's tried again when the file changes.
- **+ New profile** and **Open folder** are at the top right.

Click a card to open the profile in the editor:

![Profile editor](images/profiles.png)

- **Top:** the profile's name opens the **switcher** (also **Ctrl+P**): type to find a profile, with pinned and recent ones first. **All profiles** goes back to the cards. **Show on overlay** makes this profile the one on the overlay. **⋯** has Rename, Duplicate, Open profiles folder and Delete.
- **Layers, on the left:** the layout as a tree of rows, columns and widgets. Fold a group with ▾, fold everything with ⊟, and **drag a row** to move it: a blue line shows where it lands, and a highlighted group means it goes inside. **+** adds a widget, row or column. Past 15 items, a filter box appears.
- **Stage, in the middle:** the profile drawn by the overlay's own renderer. **Click a widget** to select it, or empty space for the whole overlay's placement. **Close-up** shows it big, **On screen** shows where it sits on the target monitor. **Dark**, **Snow**, **Game** and **Checker** backgrounds check that it stays readable, and **Sample input** holds some keys, buttons and a stick so you can judge colors and glow.
- **Inspector, on the right,** for what's selected:
  - **Nothing selected:** placement. The corner on a mini screen, monitor, offset, opacity, scale and gap.
  - **A row or column:** side by side or stacked, alignment, and widgets to add inside.
  - **A widget:** **Look** (theme, main colors, and **More** for fade, glow, shape and font; **Reset** goes back to the theme), **Keys** on the keyboard (click keys to hide or show them, and give single keys their own colors) or **Buttons** on the mouse and gamepad (colors for single buttons), and **Setup** for everything else. ↑ ↓ move it, ✕ removes it.
- **Save bar, at the bottom:** nothing is written until **Save** (or **Ctrl+S**); **Discard** puts the saved profile back. While you edit, the real overlay shows your unsaved changes; turn that off with **Preview on screen**.

Leaving the editor with unsaved changes asks first: **Save** and go on, **Discard**, or **Cancel**. Closing the window does too.

Saving rewrites the profile file, so comments you typed by hand in that file are not kept.

### Settings

![Settings page](images/settings.png)

- **Where the overlay shows:** the same three choices as on Home, as cards. The current one shows its own settings:
  - **On screen:** **Hide from recordings**. You see the overlay, but screen recordings and screenshots don't.
  - **In a window:** how to capture it, and the **background** color: magenta, black, green, or any color.
- **Show/hide hotkey:** `Ctrl+Alt+F12` by default. Press **Change**, then the new keys; it applies at once. **Remove** leaves no hotkey, **Reset** brings the default back. You can also edit `settings.toml` and restart.
- **Start with Windows:** adds Overlay Input to your Windows startup apps. If you move the exe, turn it on again.
- **Open this window at start:** otherwise only the tray icon shows.

### About

Shows the version, with **Copy** to paste it into a bug report, and links to:

- **Project:** what's new, the source code, the privacy notes and the license.
- **Help:** report a problem on GitHub, with your version already filled in, or open the logs folder.
- **Made by:** the author's site, Telegram and other platforms.

---

## The tray icon

Right-click for the menu:

| Item | What it does |
|---|---|
| Open | Opens the app window, or brings it to the front |
| Profile ▸ | Switches the active profile. Up to 10 profiles, it lists them all. With more, it lists the one on the overlay, your pinned ones and the last 5 used, then **More profiles…**, which opens the app window |
| Hide / Show | Hides the overlay and *stops all input capture*, or brings it back where it was |
| Quit | Exits, asking first if the window has unsaved changes |

Double-click the icon to open the app window.

When a profile's `name` differs from its file name, the tray shows both, e.g. `FPS (fps copy)`, so two profiles with the same `name` stay apart.

---

## Using it with OBS

**On your screen and in OBS:** choose On screen. OBS Display Capture already shows it.

**Only on your screen:** also turn on **Hide from recordings** on the Settings page. Display Capture, screenshots and screen sharing then leave the overlay out.

**Only in OBS:**

1. On Home, choose **In a window**. The overlay moves from your screen to a window, on magenta. Resize it and the overlay redraws sharp at that size.
2. In OBS, add **Window Capture**, pick `Overlay Input — Window`, and set the capture method to **Windows 10 (1903 and up)**.
3. Right-click the source → **Filters** → add **Color Key** with key color magenta, or **Chroma Key** for softer edges.
4. Put the window behind your game or on another monitor. Don't minimize it: Windows stops drawing minimized windows.

**Background color** (Settings page, or Home while the window is showing): magenta is the default because pressed keys and the movement ring are green, which a green key would cut out. Any color works if your key filter matches it. Black needs no key filter: set the source's blending mode to **Screen** (right-click → Blending Mode). Glows then look right, and the dark key fills disappear.

The window draws at full opacity, so use OBS's own opacity setting. Closing it hides the overlay. The hotkey hides it and brings it back where it was, and the next start shows it where it was, at the same window size.

---

## Profile files

Each `.toml` file in `profiles/` is one overlay layout. Use the Profiles page, or write the file by hand. Saving the file applies it immediately. If you save a file with a mistake, the error goes to the log and the current layout stays on screen.

```toml
name = "FPS"
anchor = "bottom-left"   # top-left | top-right | bottom-left | bottom-right | center
offset = [20, 20]        # px from the anchor corner, inward
opacity = 0.6            # 0.0 .. 1.0, outlines and labels
highlight_opacity = 1.0  # optional: pressed keys/buttons, glows, ring; default = opacity
scale = 0.8              # on top of Windows display scaling
monitor = 0              # 0 = primary, then left to right
gap = 8                  # px between widgets

[layout]
column = [
  { widget = "mouse-movement", radius = 150, elements = 24, element_size = [36, 18] },
  { row = [
      { widget = "keyboard", preset = "default" },
      { widget = "mouse" },
  ], align = "end" },
]
```

`row` places items side by side, `column` stacks them, and both nest. `align` (`start` / `center` / `end`) lines items up across the row or column.

---

## Widgets

All options are optional.

| Widget | Shows | Options |
|---|---|---|
| `keyboard` | Keys light up while held and fade on release, in the colors of its theme | `preset = "default"` (gaming cluster) or `"full"` (whole keyboard + numpad); `hidden_keys`, `hide_mode`, `keep_stagger`, `row_fill` (see below); colors and shape (see [Colors and themes](#colors-and-themes)) |
| `mouse` | Buttons light up; wheel arrows animate; scrolling lights the wheel half in blue | `scroll_highlight`, `scroll_color`; colors (see [Colors and themes](#colors-and-themes)) |
| `mouse-movement` | Ring that lights up in the direction the mouse moves | `radius`, `padding`, `elements`, `element_size`, `fade_factor`, `speed_factor`, `affected_neighbours`, `neighbour_fade_factor`, `gradient` |
| `mouse-speed` | Live speed, e.g. `12.34 inch/sec` | `cpi`, `refresh_ms`, `decimals`, `units`, `multiplier`, `font_size`, `gradient` |
| `mouse-flick` | "Flick!" on a fast horizontal flick | `interval_ms`, `threshold`, `display_ms`, `fade_ms`, `text`, `font_size`, `color`, `glow_color`, `glow_blur` |
| `gamepad` | Xbox or DualSense: buttons, sticks (blue while pushed), triggers, D-pad | `style = "xbox" \| "dualsense"`, `source = "auto" \| "xinput" \| "dualsense"`, `index`, `width`, `stick_highlight`, `stick_color`; colors (see [Colors and themes](#colors-and-themes)) |

**Showing only some keys:** list the keys to leave out in `hidden_keys`, by key name, for example `hidden_keys = ["Escape", "F1", "Tab", "CapsLock"]`. Names look like `KeyW`, `Digit1`, `ShiftLeft`, `Space` or `Numpad7`; the clickable keyboard on the Profiles page writes them for you. `hide_mode` sets what the hidden keys leave behind:

- `crop` (default): shown keys stay in place, and the widget shrinks to fit them.
- `keep`: the widget keeps the whole keyboard's size, and hidden keys leave holes.
- `collapse`: shown keys slide left to close the holes, and empty rows are removed. With `keep_stagger = true`, hidden keys at the start of a row keep their room, so the rows stay staggered.

`row_fill` sets what rows shorter than the widest one do: `off` (default, they end where their last key ends), `stretch` (every key gets wider), `stretch-last` (only the last key does), `center` or `right`.

### Colors and themes

The keyboard, mouse and gamepad each take a `theme`, with the same names on all three:

| Theme | Look |
|---|---|
| `classic` | White outlines, green press (default) |
| `square` | Classic with square key corners |
| `mono` | White on a dark fill; held parts turn white |
| `neon` | Cyan outlines, pink press, strong glow |
| `sunset` | Warm orange and red |
| `solid-keys` | Dark filled parts with a thin grey outline, blue press |
| `pill` | Round keys, yellow press, bold labels |

Any option below set beside a theme overrides just that value; the rest comes from the theme. On the Profiles page, the Look tab shows the theme's value for every option you haven't set, and **Reset** goes back to the theme. Colors are `[r, g, b]`, 0–255.

| Option | Widgets | What it sets |
|---|---|---|
| `outline_color` | all three | The outline |
| `label_color` | keyboard, gamepad | Key names; the gamepad's letters and symbols |
| `fill_color`, `fill_opacity` | all three | Inside of parts that aren't pressed; `fill_opacity = 0` leaves them see-through |
| `pressed_color` | all three | Inside of held keys and buttons |
| `pressed_label_color` | keyboard | Key names while held |
| `release_color`, `release_fade_ms` | all three | The color that fades out after a press, and how long it takes; `0` turns it off |
| `glow`, `glow_color` | all three | Glow around held parts; `glow = false` turns it off |
| `glow_blur`, `glow_spread` | keyboard | How soft and how wide the glow is |
| `outline_shadow`, `shadow_color` | all three | A dark edge under outlines and names, so they stay readable on snow and other bright backgrounds |
| `outline_width` | keyboard | Line width; `0` hides the outline |
| `outline_scale` | mouse, gamepad | Line width, times the drawing's (0.5–3) |
| `corner_radius`, `key_gap` | keyboard | Key corners (`0` is square) and the room between keys |
| `press_effect` | keyboard | `"inset"` sets the pressed color a little inside the outline; `"none"` changes only the color |
| `font`, `font_size`, `font_weight` | keyboard | Key names: `calibri`, `segoe-ui`, `bahnschrift`, `consolas`, `verdana` or `arial-black`; weight `regular`, `medium` or `bold` |

**Single keys and buttons** get their own colors, each with `pressed`, `outline` and, on the keyboard and gamepad, `label`:

```toml
{ widget = "keyboard", theme = "neon", key_colors = { KeyW = { pressed = [255, 0, 0] }, Digit3 = { outline = [0, 255, 0] } } }
{ widget = "mouse", button_colors = { left = { pressed = [255, 210, 63] } } }
```

- Keyboard: `key_colors`, by key name, like `hidden_keys`. On the Profiles page, the Keys tab has a key picker for it.
- Mouse: `button_colors` with `left`, `right`, `middle`, `back` and `forward`.
- Gamepad: `button_colors` with `a`, `b`, `x`, `y`, `lb`, `rb`, `lt`, `rt`, `back`, `start`, `l3`, `r3` and `dpad`. The Xbox names are used for the DualSense too: `a` is Cross, `b` Circle, `x` Square, `y` Triangle.

A misspelled key or button name stops the profile from loading, and the error names it.

A `gradient` is a list of stops, for example: `gradient = [{ at = 0.0, rgb = [45, 100, 38], opacity = 0.0 }, { at = 1.0, rgb = [255, 61, 61] }]`.

---

## Limits

- **Exclusive fullscreen games** draw over every overlay. Use borderless or windowed mode.
- **Games running as administrator:** Windows won't deliver their input to a non-admin app. Run Overlay Input as administrator for those games. The log names the game when this happens.
- **DualSense:** one pad at a time via USB or Bluetooth. Through Steam Input or DS4Windows it shows up as an Xbox (XInput) pad instead.
- **Text** uses grayscale anti-aliasing. A transparent overlay can't show ClearType's colored edges.
