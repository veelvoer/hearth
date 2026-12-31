# Hearth's look: Material 3 Expressive, kept minimal
Phone and desktop follow this. When in doubt: leave it out.

**Minimal**
- One thing per screen is loud (the ring on Home, the text box in a new chat). The rest is quiet.
- No lines around things. A tone sets things apart, not a border. Only an input with the cursor, a warning and "Don't allow" get a line.
- Things that belong together are one group, not a stack of boxes: rows 3 dp apart, 28 dp corners outside, 6 dp inside.
- No text that repeats what you see. Explanations sit behind (i).

**Expressive**
- Shape: 28 dp for cards and groups, full round for buttons and fields, a cookie shape for the one loud thing. Corners change when you press or choose.
- Type: big, heavy titles (36/600), 22/600 for headings, 16 for text. System font.
- Colour: calm neutral surfaces, so orange means something. Primary for the main action and the loud thing, primary/secondary/tertiary containers for icons. With "System" colours the wallpaper decides.
- Motion on the phone: springs that overshoot a little for position, size and shape; no overshoot for colour and fading. Nothing moves when the phone says "remove animations".
- Motion on the desktop is calmer, because you sit close to it and read: a page or menu fades in once over 8 px (0.18 s), a marker glides and stops, a pressed thing sinks by a hair. Nothing overshoots, scales or arrives one by one. Words never move because you point at them. A height that is measured is settled in the same frame (`ui::settle`), and what is live looks exactly like what it becomes.
- The desktop has one bar with the places, always at the left; a narrow window shows the list or the chat.

- Glass (phone, optional): only the floating bar and its add button are glass. One lens, one light (top left to bottom right), one movement: lift, stretch, glide, settle. Words and icons stay sharp; only the page behind bends. It is made of the app's own colours: the dock's surface, the "chosen" colour for the lens, no outline, only a glint. At rest the lens is a quiet mark; only while it moves is it clear glass. The page fades away behind the bar. At rest it draws nothing. See LiquidGlass.kt.

**Always**
- 4.5:1 for text, 3:1 for controls, 48 dp to tap, words on buttons, states in words.
