#!/bin/sh
# UniFFI templates emit trailing spaces and blank lines. Normalize in the
# generator's temporary directory before updating the checked-in binding.
set -eu
LC_ALL=C awk '
    { sub(/[[:blank:]]+$/, "") }
    !length($0) { blanks++; next }
    { while (blanks > 0) { print ""; blanks-- }; print }
' "$1" > "$1.clean"
if ! cmp -s "$1.clean" "$2"; then
    cp -f "$1.clean" "$2"
fi
