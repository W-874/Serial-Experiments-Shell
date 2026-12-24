// Semantic icon names; lookup values verified against Nerd Fonts v3.5.0 glyphnames.json.
// The short label also covers a user-supplied font without a requested codepoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Launcher,
    Bluetooth,
    BluetoothOff,
    Ethernet,
    Network,
    Offline,
    Wifi,
    WifiOff,
    Volume,
    Mute,
    Sun,
    Battery,
    Controls,
    Power,
    Down,
    Up,
    Left,
    Right,
    Check,
    Refresh,
    Lock,
    Headphones,
    Phone,
    Keyboard,
    Monitor,
    Mic,
    MicOff,
    Moon,
    Hibernate,
    Logout,
    Restart,
    Bolt,
    Prev,
    Next,
    Album,
    Play,
    Pause,
    Bell,
    BellOff,
    Delete,
    Terminal,
    Clipboard,
    Tray,
    Share,
    Close,
    Info,
    On,
    Off,
    Workspace,
    Active,
}

impl Icon {
    pub fn symbol(self) -> (char, &'static str) {
        match self {
            Self::Launcher => ('\u{f313}', "N"),       // linux-nixos
            Self::Bluetooth => ('\u{f00af}', "BT"),    // md-bluetooth
            Self::BluetoothOff => ('\u{f00b2}', "B-"), // md-bluetooth_off
            Self::Ethernet => ('\u{f0200}', "LAN"),    // md-ethernet
            Self::Network => ('\u{f0c9d}', "Net"),     // md-network_outline
            Self::Offline => ('\u{f0c9b}', "-"),       // md-network_off
            Self::Wifi => ('\u{f05a9}', "W"),          // md-wifi
            Self::WifiOff => ('\u{f05aa}', "W-"),      // md-wifi_off
            Self::Volume => ('\u{eb75}', "V"),         // cod-unmute
            Self::Mute => ('\u{f075f}', "M"),          // md-volume_mute
            Self::Sun => ('\u{f522}', "B"),            // oct-sun
            Self::Battery => ('\u{f240}', "%"),        // fa-battery_full
            Self::Controls => ('\u{eb52}', "="),       // cod-settings
            Self::Power => ('\u{f0425}', "P"),         // md-power
            Self::Down => ('\u{eab4}', "v"),           // cod-chevron_down
            Self::Up => ('\u{eab7}', "^"),             // cod-chevron_up
            Self::Left => ('\u{eab5}', "<"),           // cod-chevron_left
            Self::Right => ('\u{eab6}', ">"),          // cod-chevron_right
            Self::Check => ('\u{eab2}', "*"),          // cod-check
            Self::Refresh => ('\u{eb37}', "R"),        // cod-refresh
            Self::Lock => ('\u{f0341}', "L"),          // md-lock_outline
            Self::Headphones => ('\u{f02cb}', "HP"),   // md-headphones
            Self::Phone => ('\u{f42c}', "PH"),         // oct-device_mobile
            Self::Keyboard => ('\u{f097b}', "KB"),     // md-keyboard_outline
            Self::Monitor => ('\u{f0379}', "D"),       // md-monitor
            Self::Mic => ('\u{ec12}', "Mi"),           // cod-mic
            Self::MicOff => ('\u{f036d}', "M-"),       // md-microphone_off
            Self::Moon => ('\u{f4ee}', "Z"),           // oct-moon
            Self::Hibernate => ('\u{f0a0}', "HD"),     // fa-hard_drive
            Self::Logout => ('\u{f0343}', "->"),       // md-logout
            Self::Restart => ('\u{f0450}', "R"),       // md-refresh
            Self::Bolt => ('\u{f140c}', "!"),          // md-lightning_bolt_outline
            Self::Prev => ('\u{f0f28}', "|<"),         // md-skip_previous_outline
            Self::Next => ('\u{f0f27}', ">|"),         // md-skip_next_outline
            Self::Album => ('\u{f0025}', "CD"),        // md-album
            Self::Play => ('\u{f0f1b}', ">"),          // md-play_outline
            Self::Pause => ('\u{f03e4}', "||"),        // md-pause
            Self::Bell => ('\u{f009c}', "!"),          // md-bell_outline
            Self::BellOff => ('\u{f0a91}', "X"),       // md-bell_off_outline
            Self::Delete => ('\u{ea81}', "X"),         // cod-trash
            Self::Tray => ('\u{f00a}', "[]"),          // fa-th
            Self::Clipboard => ('\u{f0ea}', "CP"),     // fa-clipboard
            Self::Terminal => ('\u{f489}', ">_"),      // oct-terminal
            Self::Share => ('\u{f1514}', "S"),         // md-share_variant_outline
            Self::Close => ('\u{f0156}', "x"),         // md-close
            Self::Info => ('\u{f02fd}', "i"),          // md-information_outline
            Self::On => ('\u{f0a1a}', "+"),            // md-toggle_switch_outline
            Self::Off => ('\u{f0a19}', "-"),           // md-toggle_switch_off_outline
            Self::Workspace => ('\u{f043d}', "o"),     // md-radiobox_blank
            Self::Active => ('\u{f043e}', "*"),        // md-radiobox_marked
        }
    }
}
