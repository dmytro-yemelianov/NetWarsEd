# NetWarsEd on iPad

The Xcode project wraps the Rust game from `modern/`: its build step runs Cargo and
uses the result as the app's executable. You need Xcode, `rustup` and the iOS targets:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
open modern/ios/NetWarsEd.xcodeproj
```

**On your iPad:** connect it, select it at the top of the Xcode window, open
*NetWarsEd target > Signing & Capabilities*, choose your team and press Run. The iPad
asks you to turn on Developer Mode and to trust the certificate once. With a free Apple
account the app works for 7 days; press Run again to renew it. If the bundle identifier
is taken, change it there to one of your own.

## Controls

- **Left half:** put a thumb anywhere and drag to steer.
- **FIRE, MISSILE:** the missile button turns yellow when a target is locked.
- **FAST, SLOW:** hold to change speed. The speed stays when you let go.
- **II:** pause, with sound and restart. Leaving the app also pauses the mission.
- **Menus:** tap what you want. Initials have an on-screen letter pad.

*Controls > Reversed Mouse* in the title menu flips up and down.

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

- iPhone: the app runs there, but the text and buttons are not laid out for it yet.
- `build-rust.sh` marks the binary as built with the iOS 18 SDK. iOS stops apps built
  with the iOS 27 SDK at launch unless they use UIKit scenes, and winit 0.30 does not.
