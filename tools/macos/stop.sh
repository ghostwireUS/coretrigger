#!/bin/sh
# Stop a running coretrigger the way Ctrl-C does (SIGINT), so it shuts down cleanly: trackers
# stop, the overlay and the menu bar item go away. The same as the menu's Quit or ⌃⌥⌘Q.
if pkill -INT -x coretrigger; then
    echo "stopping coretrigger"
else
    echo "coretrigger is not running"
fi
