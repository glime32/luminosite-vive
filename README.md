# luminosite-vive

Hold the brightness key and the screen follows at once. For laptops on Linux with KDE Plasma. [Version française](README.fr.md)

On my Lenovo Yoga, the firmware repeats the key every 230 ms and KDE moves 5 % each time: 5 seconds to go from full brightness to nothing.

- From the third quick press on, each press counts for three: 15 % at a time.
- One or two taps still move by 5 %.
- Under 5 %, each press moves by 1 %, and a held key stops at 5 % first instead of jumping to 0.

It takes the "Video Bus" input device, where these keys come from, and copies it to a virtual keyboard. If the program stops, the device is given back and the keys work as before. It sleeps until a key is pressed.

## Install

**Download:** [latest release](https://github.com/glime32/luminosite-vive/releases/latest), built for Linux x86-64.

```sh
git clone https://github.com/glime32/luminosite-vive
cd luminosite-vive
cargo build --release
pkexec sh $PWD/installer.sh             # --retirer to remove it
```

The installer checks that the service runs, and removes it if it does not. To change the size of the steps, edit the number at the end of `ExecStart` in `/etc/systemd/system/luminosite-vive.service` (3 by default).

It runs as root, because reading an input device needs it. If your brightness keys do not come from "Video Bus" (check with `libinput list-devices`), it will not help. Written in Rust, `cargo test` runs 5 tests.
