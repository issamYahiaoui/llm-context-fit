# The walkthrough video (1 to 3 minutes) linked from the README and played on the site.
# Regenerate with `make walkthrough` (needs vhs, ttyd, ffmpeg, jq, the Python package
# installed and the Node package built). CI runs it on every release.

Output docs/walkthrough.mp4

Require tailor
Require jq
Require python
Require node

Set Shell bash
Set FontSize 18
Set Width 1280
Set Height 720
Set Padding 28
# Black, white and greys, like the project site.
Set Theme { "name": "Ink", "background": "#0a0a0a", "foreground": "#f5f5f5", "selection": "#2e2e2e", "cursor": "#f5f5f5", "black": "#141414", "brightBlack": "#757575", "red": "#ffffff", "brightRed": "#ffffff", "green": "#bdbdbd", "brightGreen": "#e0e0e0", "yellow": "#e0e0e0", "brightYellow": "#ffffff", "blue": "#9a9a9a", "brightBlue": "#bdbdbd", "magenta": "#bdbdbd", "brightMagenta": "#e0e0e0", "cyan": "#9a9a9a", "brightCyan": "#bdbdbd", "white": "#f5f5f5", "brightWhite": "#ffffff" }
Set TypingSpeed 30ms

Hide
Type "source demo/setup.sh && clear"
Enter
Show

Hide
Type "caption 'Tailor fits a conversation into a token budget without breaking it.'"
Enter
Show
Sleep 3s

Hide
Type "caption 'The usual fix, cutting a tool result at a character limit, breaks its JSON:'"
Enter
Show
Sleep 2s
Type `python -c "import json; s = json.load(open('examples/agent-session.json'))['messages'][3]['content']; json.loads(s[:2000])" 2>&1 | tail -1`
Enter
Sleep 4s

Hide
Type "clear && caption 'Tailor cuts whole records instead. 20k tokens into 12k:'"
Enter
Show
Sleep 2s
Type "tailor examples/agent-session.json --budget 12000 --out fitted.json"
Enter
Sleep 6s

Hide
Type "caption 'The cut result still parses, and says how much was removed:'"
Enter
Show
Sleep 2s
Type "jq -r '.[3].content' fitted.json | jq -c '.[-1]'"
Enter
Sleep 5s

Hide
Type "clear && caption 'Every change is in the report, with the reason:'"
Enter
Show
Sleep 2s
Type "tailor examples/agent-session.json --budget 12000 --json | jq '.changes[0]'"
Enter
Sleep 7s

Hide
Type "clear && caption 'Dropping keeps pinned messages, and tool calls leave with their results:'"
Enter
Show
Sleep 2s
Type "tailor examples/agent-session.json --budget 10000 --policy examples/policy-drop.json"
Enter
Sleep 8s

Hide
Type "clear && caption 'The same Rust core from Python, here with a summariser callback:'"
Enter
Show
Sleep 2s
Type "python examples/quickstart.py"
Enter
Sleep 7s

Hide
Type "caption 'And from Node:'"
Enter
Show
Sleep 1s
Type "node examples/quickstart.mjs"
Enter
Sleep 7s

Hide
Type "clear && caption 'When the pinned messages alone exceed the budget, it says so:'"
Enter
Show
Sleep 2s
Type "tailor examples/agent-session.json --budget 20"
Enter
Sleep 5s

Hide
Type "caption 'Rust core, Python and Node bindings, one set of test vectors. MIT.'"
Enter
Show
Sleep 6s

Hide
Type "rm -f fitted.json && rm -rf examples/node_modules"
Enter
