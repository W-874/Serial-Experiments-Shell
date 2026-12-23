# Media playback

[简体中文](media.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Volume](audio.md) · [Calendar and notifications](panels.md)

Click the clock to see the current track, artwork and playback controls. Use `ses open media` to open just the player. The track, artist, album and position come from applications that support MPRIS on your session bus.

![Playback controls above notification history beside the calendar](../../assets/screenshots/media.png)

## Choose a player

With several players running, click the title area to cycle through them. Hover to see details. SES prefers the player you choose for as long as it keeps track of that player. Closing the panel when there are no other listeners can reset the choice.

By default, playing takes priority over paused, then stopped. Recent activity breaks ties. A stopped player needs a track ID or title to appear. If there is no track, the hub can omit the player entirely. Open the media panel for a more specific message.

## Playback and seeking

Click previous, play/pause or next. To use the keyboard, move focus with Tab or Up and Down and press Enter or Space. Click or drag the progress bar to seek. With the progress bar focused, Left and Right move by 5% of the duration. Elsewhere in the hub the same keys can change the calendar month.

Bind `ses key previous`, `ses key play-pause` and `ses key next` in the [compositor](../integration/compositors.md) to control the selected player. Choosing a player and seeking are panel actions. Read-only mode still lets you choose a player to view.

A stream can play without a known duration or position. A missing time appears as `--:--`. To seek, a player must allow control and seeking, have a valid `mpris:trackid` and report a positive `mpris:length`. Other transport buttons depend on the capabilities the player advertises.

## A standalone player

Keep your existing bar, put `ses toggle media` on a shortcut and run SES with this configuration. `ses toggle hub` will also show only media. In a bar layout, use `clock` in `layout.center` to reach media. `media` itself is not a bar entry. Turning off `modules.media` disables the panel and its IPC controls.

```toml
layout.enable = false
modules.media.enable = true
modules.calendar.enable = false
modules.notifications.enable = false
```

## Cover art

The player card needs at least 320 logical pixels of width to show a cover. SES accepts local `file:` URIs to regular PNG or JPEG files up to 4 MiB and 2048 × 2048 pixels. It skips symlinks and remote URLs. To supply your own fallback, set `theme.mediaCover` to a local PNG within those limits. Relative paths start at the configuration file's directory.

Covers can arrive after the title. SES decodes one at a time in the background and keeps a thumbnail up to 256 pixels on each side. `hasArt` refers to decoded player artwork.

## MPRIS and scripts

Run the following in sh, Bash, zsh or fish. Ctrl+C ends the subscription.

```sh
ses get media --json
ses subscribe media --json
```

Look for `count`, `hasTrack`, `playing` and `canSeek`. These replies omit titles, paths and images. If no player appears, enable MPRIS in your player and check that it uses the same session bus as SES.

SES tracks up to 32 `org.mpris.MediaPlayer2.*` names, grouping aliases on a single connection. It uses `org.mpris.MediaPlayer2.Player` at `/org/mpris/MediaPlayer2` and follows ownership, property and seek signals. During playback, visible progress advances locally once a second without polling the player that often.
