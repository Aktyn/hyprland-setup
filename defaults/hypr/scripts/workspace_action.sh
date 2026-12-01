#!/usr/bin/env bash

ACTIVE_ID=$(hyprctl activeworkspace -j | jq -r .id)

# Handle special workspaces (usually negative IDs)
if [ "$ACTIVE_ID" -lt 0 ]; then
    GROUP=0
else
    GROUP=$(( ($ACTIVE_ID - 1) / 10 ))
fi

TARGET=$(( $GROUP * 10 + $2 ))

case "$1" in
    "workspace")
        hyprctl dispatch workspaceid "$TARGET"
        ;;
    "movetoworkspacesilent")
        hyprctl dispatch movetoworkspacesilent "$TARGET"
        ;;
    *)
        # Fallback for other dispatchers
        hyprctl dispatch "$1" "$TARGET"
        ;;
esac
