# NetWarsEd on iPad and iPhone

The Xcode project wraps the Rust game from `modern/`: its build step runs Cargo and
uses the result as the app's executable. You need Xcode, `rustup` and the iOS targets:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
open modern/ios/NetWarsEd.xcodeproj
```

**On your device:** connect it, select it at the top of the Xcode window, open
*NetWarsEd target > Signing & Capabilities*, choose your team and press Run. The device
asks you to turn on Developer Mode and to trust the certificate once. With a free Apple
account the app works for 7 days; press Run again to renew it. If the bundle identifier
is taken, change it there to one of your own.

## Controls

The picture fills the screen. On an iPhone the controls are beside the instruments, clear
of the camera; on an iPad they are in the gaps between them.

- **Stick:** put a thumb anywhere on its half of the screen and drag to steer.
- **FIRE, MISSILE:** the missile button turns yellow when a target is locked.
- **Throttle lever:** drag it, or tap a position: S full speed, D half, N stop, R reverse. It
  stays where you leave it, and the ship speeds up or slows down as fast as with the keys.
  The bar in the slot is the real speed.
- **II:** pause, with sound, the control editor and restart. Leaving the app also pauses the mission.
- **Menus:** tap what you want. Initials have an on-screen letter pad.

*Controls > Reversed up/down* in the title menu flips the stick.

### Your own layout

Open **LAYOUT** in the title menu or **EDIT CONTROLS** in the pause menu.

- Drag a control to move it. **SMALLER** and **LARGER** resize the yellow one. A red edge
  means that two controls overlap.
- There are four profiles. Each starts as one of the presets: **STANDARD**, **LEFTY**
  (stick on the right), **BIG**, and **4 FINGERS** (index fingers on the lever and missiles).
  A preset button puts that preset into the current profile.
- **SAVE** keeps all profiles and uses the current one; **CANCEL** drops the changes.

Profiles are stored in `modern-controls.txt` next to the scores. To try the editor on a
computer, start the game with `--touch`: the mouse then acts as one finger.

## Simulator

```sh
xcodebuild -project modern/ios/NetWarsEd.xcodeproj -scheme NetWarsEd -configuration Release \
  -destination 'generic/platform=iOS Simulator' -derivedDataPath out/ios build
xcrun simctl install booted out/ios/Build/Products/Release-iphonesimulator/NetWarsEd.app
xcrun simctl launch booted io.github.dmytro-yemelianov.netwarsed
```

The project file is generated from `project.yml` with
[XcodeGen](https://github.com/yonaskolb/XcodeGen).

## Known limits

- `build-rust.sh` marks the binary as built with the iOS 18 SDK. iOS stops apps built
  with the iOS 27 SDK at launch unless they use UIKit scenes, and winit 0.30 does not.
