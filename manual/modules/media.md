# Media controls with MPRIS

[简体中文](./media.zh-CN.md) · [Modules](./README.md) · [Configuration](../configuration/README.md) · [CLI and IPC](../integration/cli.md)

`modules.media` is on by default. Click the clock to see the current track, artist, album, artwork and position when available. `ses open media` opens just the player. SES needs a player that exports MPRIS on the same session D-Bus and permission to access it. Use [Audio](./audio.md) to adjust playback volume.

## Layouts

A clock with the default hub provides access to media. `media` cannot be placed directly in a bar array.

```toml
[bar]
left = []
center = ["clock"]
right = []
```

To use SES as a standalone media panel alongside another bar, hide its bar and remove the other hub sections. Bind `ses toggle media` or `ses toggle hub` in the compositor. Set `modules.media = false` to remove media and its IPC controls.

```toml
[bar]
enable = false

[modules]
media = true
calendar = false
notifications = false
```

## Select and control a player

- SES discovers `org.mpris.MediaPlayer2.*` names and uses `org.mpris.MediaPlayer2.Player` at `/org/mpris/MediaPlayer2`. It prefers playing, then paused, then stopped players. Recent activity breaks ties. A stopped player must still supply a track ID or title to appear.
- With several candidates, click the title area to cycle and keep the selected player preferred while SES tracks it. Hover for details. The choice is temporary. Once no panel or IPC client needs media, SES can drop the registry. Reopening may pick a different player.
- Click previous, play/pause or next. Click or drag the progress bar to seek. Use Tab or Up/Down for focus, Enter or Space to activate a button and Esc to close. With the progress bar focused, Left/Right seek by 5% of track duration. Elsewhere in a hub with a calendar, Left/Right change months.
- Bind `ses key previous`, `ses key play-pause` and `ses key next` in the compositor. They target the selected player and can affect live playback. Seeking and player selection are panel actions only. In native read-only mode (`services.readOnly = true` or `--read-only`), selection still works but transport controls are disabled.

## Check playback

Run these commands against the same daemon. End the subscription with Ctrl+C.

```sh
ses get media --json
ses subscribe media --json
```

| Symptom | What to check |
|---|---|
| No player | The hub omits the card. Try `ses open media` to see the empty or error state. Start playback, enable the player's MPRIS integration and check the session bus. Repeat `get` and look for `hasTrack` and `count`. |
| Disabled controls | Check read-only mode and the player's `CanControl` and individual playback capabilities. A live stream may lack a valid `mpris:trackid` or positive `mpris:length`. Both are required along with `CanSeek` for `SetPosition`. Check `canSeek`. Unknown position displays `--:--`. |
| Missing cover | The card hides covers below 320 logical pixels wide. `hasArt` reports decoded player art, which can arrive later. Check the source and dimensions below. |

## Artwork, privacy and overhead

SES accepts local `file:` cover URIs from players. It skips symlinks and remote URLs. Player art must be a regular PNG or JPEG up to 4 MiB and 2048 × 2048 pixels. SES decodes one cover at a time off the UI thread and keeps a thumbnail up to 256 pixels per side. For a fallback, set `theme.mediaCover` to a local PNG with the same limits. Relative paths start at the configuration directory. Validate the file with `ses check-config`.

The title and artwork can reveal what you are listening to. IPC returns counts and flags such as `playing`, omitting titles, paths and images. SES tracks up to 32 MPRIS names, combines aliases on a single connection and responds to ownership, property and seek signals. While the player is visible and playback is advancing, SES estimates progress locally once a second without querying the player every second.
