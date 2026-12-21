# Sourced by ~/.bashrc: holds that wait on you, then what arch-autoupdate updated since the last
# terminal, then the command that hands what needs judgment to Claude.
__aau_hard=
for f in /var/lib/arch-autoupdate/attention-check.txt /var/lib/arch-autoupdate/attention-install.txt; do
    [ -s "$f" ] && cat "$f" && __aau_hard=1
done
__aau_seen=~/.cache/arch-autoupdate-seen
for f in /var/lib/arch-autoupdate/updated/*.txt; do
    [ -e "$f" ] || break
    [ -e "$__aau_seen" ] && [ ! "$f" -nt "$__aau_seen" ] && continue
    cat "$f"
    command grep -q -e 'to merge' -e 'to look at' -e 'FAILED' "$f" && __aau_hard=1
done
[ -n "$__aau_hard" ] && echo "arch-autoupdate: hand what needs judgment to Claude with: update claude"
mkdir -p ~/.cache && touch "$__aau_seen"
unset f __aau_seen __aau_hard
