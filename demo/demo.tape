# The README demo. Regenerate with `make demo` (needs vhs, ttyd, ffmpeg, jq).
# CI runs this on every release, so the GIF always shows the latest version.

Output assets/demo.gif

Require tailor
Require jq

Set Shell bash
Set FontSize 17
Set Width 1180
Set Height 470
Set Padding 24
# Black, white and greys, like the project site.
Set Theme { "name": "Ink", "background": "#0a0a0a", "foreground": "#f5f5f5", "selection": "#2e2e2e", "cursor": "#f5f5f5", "black": "#141414", "brightBlack": "#757575", "red": "#ffffff", "brightRed": "#ffffff", "green": "#bdbdbd", "brightGreen": "#e0e0e0", "yellow": "#e0e0e0", "brightYellow": "#ffffff", "blue": "#9a9a9a", "brightBlue": "#bdbdbd", "magenta": "#bdbdbd", "brightMagenta": "#e0e0e0", "cyan": "#9a9a9a", "brightCyan": "#bdbdbd", "white": "#f5f5f5", "brightWhite": "#ffffff" }
Set TypingSpeed 35ms

Hide
Type "export PS1='$ ' && clear"
Enter
Show

Type "# 15 recorded agent messages, 20k tokens. Fit them into 12,000:"
Enter
Sleep 400ms
Type "tailor examples/agent-session.json --budget 12000 --out fitted.json"
Sleep 300ms
Enter
Sleep 5s

Type "# The cut tool result is still valid JSON and says what it dropped:"
Enter
Sleep 400ms
Type "jq -r '.[3].content' fitted.json | jq -c '.[-1]'"
Sleep 300ms
Enter
Sleep 3s
Screenshot assets/demo.png
Sleep 1s

Hide
Type "rm -f fitted.json"
Enter
