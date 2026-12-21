#!/bin/sh
# Link exactly one client. Moving the app to another directory requires relinking.
set -eu
if [ "$#" -gt 1 ]; then
    echo "Usage: $0 [path-to-PodList.app]" >&2
    exit 2
fi
app=${1:-/Applications/PodList.app}
dir=$(cd "$app/Contents/MacOS" && pwd -P)
if ! [ -x "$dir/podlist-cli" ] || ! [ -x "$dir/podlist-mcp" ]; then
    echo "This app lacks the command-line tools." >&2
    exit 1
fi
bindir="$HOME/.local/bin"
link=$bindir/podlist
mkdir -p "$bindir"
if [ -L "$link" ] && [ "$(readlink "$link")" = "$dir/podlist-cli" ]; then
    echo "$link already points to this app."
elif [ -e "$link" ] || [ -L "$link" ]; then
    echo "Refusing to replace $link. Inspect the existing command before linking another client." >&2
    exit 1
else
    ln -s "$dir/podlist-cli" "$link"
    echo "Linked $link to $dir/podlist-cli"
fi
case ":${PATH:-}:" in
    *:"$bindir":*) ;;
    *) echo "Add $bindir to PATH to use podlist." ;;
esac
